#[cfg(test)]
use model::MAX_DRAIN_DEPTH;

use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    rc::Rc,
};

use crate::engine::{
    event::{bus::EventBus, dispatcher, payload::BattleEvent},
    manager::{BattleManagers, buff::BuffCommand},
    runtime::{
        determinism::RoundDeterminism,
        executor::{RuleExecutionError, RuleOutcome, execute_rule_op},
        record::{
            FrameOwner, FramePath, FrameTrigger, RoundPhase, SemanticFrame, SetupSide,
            active_skill_id, active_skill_scope_path, active_skill_target_uid,
            entity_entry_halo_scope_path, event_scope_path, owner_at_path, push_change, push_child,
            push_frame_child, push_root, set_skill_target,
        },
        skill::{self, SkillExecution, SkillOpError, SkillOpTrigger},
    },
    skill::{
        action::{SkillPhase, SkillTarget},
        effect::SkillEffectCatalog,
        rule::{
            SetupStage,
            output::{BattleCommand, DeathEventGroup, RuleOp},
        },
        subscriber::SubscriberError,
        target::{TargetContext, TargetPool, TargetRequest, TargetResolver, targets_enemy},
    },
};

mod access;
mod assist_action;
mod buff_act_frame;
mod command_dispatch;
mod command_prepare;
mod convert_and_use;
mod defeat;
mod defeating_hit;
mod entry;
mod field_level;
mod fight_tasks;
mod model;
mod overflow_frame;
mod paid_ultimate;
mod reaction_scope;
mod reactions;
mod reactive_skill;
mod round_start_loss;
mod share_receipts;
mod shield_counter;
mod skill_dispatch;
mod state;
mod summon_entry;
mod team_exits;

pub(crate) use access::BattleAccess;
use command_dispatch::drain_command;
use defeat::settle_defeat;
pub use entry::*;
pub(super) use model::{DefenderCardCleanupOwner, attack_has_no_target};
use model::{
    DrainBudget, IndependentParent, QueuedOp, ReactionBatch, SubscriberContext,
    SubscriberDeathGroup, assign_subscriber_death_groups, queued_death_event_group_completion,
    queued_death_event_group_settlement, queued_death_settlement,
    queued_defeated_entity_halo_cleanup, queued_defeated_owner_card_cleanup,
    queued_terminal_settlement, required_buff_act_definition,
};
pub use model::{DrainError, DrainResult, OpeningRoundStartLane, ReactionLane, RoundStartBuffLane};
use reactions::{
    EventFrame, ReactionAccess, ReactionDispatch, ReactionFrame, ReactionSelection,
    dispatch_event_groups, dispatch_owner_reactions, dispatch_reactions,
};
#[cfg(test)]
use reactions::{
    dispatch_event_batch, ordered_hit_entities, queued_reactions, reaction_counterparty,
    reaction_skill_target,
};
pub use round_start_loss::SplitRoundStartLoss;
use skill_dispatch::drain_skill;
use state::DrainState;

struct DrainAccess<'a> {
    managers: &'a mut BattleManagers,
    pool: &'a TargetPool,
    catalog: &'a SkillEffectCatalog,
    determinism: &'a mut RoundDeterminism,
    result: &'a mut DrainResult,
    state: &'a mut DrainState,
}

#[derive(Default)]
struct DrainBuffers {
    bus: EventBus,
    pending_hits: HashMap<FramePath, Vec<Vec<BattleEvent>>>,
    reactive_reactions: reactive_skill::ReactiveSkillReactions,
}

fn drain_queue(
    battle: BattleAccess<'_>,
    queue: &mut VecDeque<QueuedOp>,
    frames: Vec<SemanticFrame>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut state = DrainState::new(context).with_defender_card_cleanup_owner(cleanup_owner);
    drain_state_queue(
        managers,
        pool,
        catalog,
        determinism,
        queue,
        frames,
        &mut state,
    )
}

fn grouped_hp_events(
    events: &[BattleEvent],
    batch_events: Vec<Vec<BattleEvent>>,
) -> Vec<Vec<BattleEvent>> {
    if batch_events.iter().flatten().eq(events.iter()) {
        batch_events
    } else {
        vec![events.to_vec()]
    }
}

fn split_active_hit_event_groups(
    event_groups: Vec<Vec<BattleEvent>>,
    post_damage_expiry: &[BattleEvent],
) -> (Vec<Vec<BattleEvent>>, Vec<Vec<BattleEvent>>) {
    let mut immediate_groups = Vec::new();
    let mut toughness_groups = Vec::new();
    let mut deferred_groups = Vec::new();
    for events in event_groups {
        let defers_hp_loss = events.iter().any(|event| {
            matches!(
                event,
                BattleEvent::Hit(hit)
                    if matches!(
                        hit.damage_from,
                        crate::engine::manager::hp::HurtDamageFromType::Skill
                            | crate::engine::manager::hp::HurtDamageFromType::Additional
                    )
            )
        });
        let mut immediate = Vec::new();
        let mut toughness = Vec::new();
        let mut deferred = Vec::new();
        for event in events {
            let is_deferred = matches!(event, BattleEvent::Hit(_))
                || post_damage_expiry.contains(&event)
                || defers_hp_loss
                    && matches!(
                        event,
                        BattleEvent::HpLost { .. } | BattleEvent::DamageShared { .. }
                    );
            if is_deferred {
                deferred.push(event);
            } else if matches!(event, BattleEvent::ToughnessBroken { .. }) {
                toughness.push(event);
            } else {
                immediate.push(event);
            }
        }
        if !immediate.is_empty() {
            immediate_groups.push(immediate);
        }
        if !toughness.is_empty() {
            toughness_groups.push(toughness);
        }
        if !deferred.is_empty() {
            deferred_groups.push(deferred);
        }
    }
    immediate_groups.extend(toughness_groups);
    (immediate_groups, deferred_groups)
}

fn flatten_event_groups(event_groups: &[Vec<BattleEvent>]) -> Vec<BattleEvent> {
    event_groups
        .iter()
        .flat_map(|events| events.iter().cloned())
        .collect()
}

fn reaction_already_fired(
    state: &mut DrainState,
    invocation: &crate::engine::skill::action::SkillInvocation,
) -> bool {
    let Some(condition_key) = invocation.condition_key else {
        return false;
    };
    let reaction_multiplicity_key = invocation
        .reaction_multiplicity_key
        .unwrap_or(condition_key);
    let Some(definition) = crate::engine::skill::condition::registry::find_key(
        reaction_multiplicity_key.opcode,
        reaction_multiplicity_key.type_name,
    ) else {
        return false;
    };
    let key = (
        invocation.plan.source_uid,
        invocation.plan.skill_id,
        invocation.condition_slots.single(),
        condition_key,
    );
    match definition.reaction_multiplicity {
        crate::engine::skill::condition::registry::ReactionMultiplicity::PerEvent => false,
        crate::engine::skill::condition::registry::ReactionMultiplicity::OncePerEventBatch => {
            invocation
                .reaction_batch_id
                .is_some_and(|batch_id| state.event_batch_reactions(batch_id).contains(&key))
        }
        crate::engine::skill::condition::registry::ReactionMultiplicity::OncePerAction => {
            invocation
                .reaction_action_path
                .as_deref()
                .is_some_and(|path| state.action_reactions(path).contains(&key))
        }
    }
}

fn mark_reaction_fired(
    state: &mut DrainState,
    invocation: &crate::engine::skill::action::SkillInvocation,
    slot_index: usize,
    condition_key: crate::engine::skill::rule::DefinitionKey,
) {
    let Some(definition) = crate::engine::skill::condition::registry::find_key(
        invocation
            .reaction_multiplicity_key
            .unwrap_or(condition_key)
            .opcode,
        invocation
            .reaction_multiplicity_key
            .unwrap_or(condition_key)
            .type_name,
    ) else {
        return;
    };
    let key = (
        invocation.plan.source_uid,
        invocation.plan.skill_id,
        Some(slot_index),
        condition_key,
    );
    match definition.reaction_multiplicity {
        crate::engine::skill::condition::registry::ReactionMultiplicity::PerEvent => {}
        crate::engine::skill::condition::registry::ReactionMultiplicity::OncePerEventBatch => {
            if let Some(batch_id) = invocation.reaction_batch_id {
                state.event_batch_reactions(batch_id).insert(key);
            }
        }
        crate::engine::skill::condition::registry::ReactionMultiplicity::OncePerAction => {
            if let Some(path) = invocation.reaction_action_path.as_deref() {
                state.action_reactions(path).insert(key);
            }
        }
    }
}

/// Drains queued operations and registered reactions into semantic frames using declared phase and lane order.
/// It follows declared phases; it does not repair ordering or packet shape.
fn drain_state_queue(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    queue: &mut VecDeque<QueuedOp>,
    frames: Vec<SemanticFrame>,
    state: &mut DrainState,
) -> Result<DrainResult, DrainError> {
    let context = state.context();
    let mut buffers = DrainBuffers::default();
    let mut result = DrainResult {
        outcomes: Vec::new(),
        events: Vec::new(),
        frames,
    };
    let base_pool = pool;
    let mut terminal_receipt_groups = std::collections::HashSet::new();

    // Eligible skills expand into queued operations. Non-skill operations reach
    // manager commit only after observers at the preceding boundary are released.
    while let Some(QueuedOp {
        op,
        trigger,
        skill_execution,
        frame_path,
        parent_path,
        frame_group,
        independent_parent_group,
        frame_owner,
        subscriber,
        caster_frame,
    }) = queue.pop_front()
    {
        // Root and nested drains share this budget, so reaction cycles fail the
        // battle instead of overflowing the server stack or running forever.
        let depth = state.depth();
        if let Err(error) = state.consume_budget() {
            tracing::error!(
                ?error,
                ?op,
                ?frame_owner,
                depth,
                "battle drain budget exhausted"
            );
            if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Drain) {
                eprintln!(
                    "battle drain budget exhausted: error={error:?} op={op:?} frame_owner={frame_owner:?} depth={depth}"
                );
            }
            return Err(error);
        }
        if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Drain) {
            let summary = format!("{op:?}").chars().take(240).collect::<String>();
            let owner_uid = subscriber.as_ref().map(|subscriber| subscriber.owner_uid);
            eprintln!("drain depth={depth} owner={owner_uid:?} frame={frame_owner:?} op={summary}");
        }

        // Previous operations may have changed HP, buffs, entities, or resources.
        // Target resolution must see those committed manager values.
        let continuing_source = match (&op, &trigger, frame_path.as_ref()) {
            (RuleOp::Skill(invocation), SkillOpTrigger::Event(_), _)
            | (RuleOp::Skill(invocation), SkillOpTrigger::Active, Some(_)) => {
                Some(invocation.plan.source_uid)
            }
            (
                RuleOp::SkillLifecycle(
                    crate::engine::skill::action::SkillLifecycle::PhaseCompleted(event),
                ),
                _,
                _,
            ) if event.phase == crate::engine::skill::action::SkillPhase::AfterHit => {
                Some(event.source_uid)
            }
            _ => None,
        };
        let current_pool = base_pool.runtime_view_including(managers, continuing_source);
        let pool = &current_pool;

        // Frame groups keep independent reactions under one semantic owner while
        // ordinary children inherit the parent selected by their emitter.
        let frame_path = frame_path.or_else(|| {
            frame_group
                .as_ref()
                .and_then(|group| group.borrow().clone())
        });
        let frame_group_key = frame_group.as_ref().map(|group| Rc::as_ptr(group) as usize);
        let frame_group_started = frame_group
            .as_ref()
            .is_some_and(|group| group.borrow().is_some());
        let started_before_terminal = frame_group_started
            && !frame_group_key.is_some_and(|key| terminal_receipt_groups.contains(&key));
        if !matches!(op, RuleOp::SubscriberGroupComplete)
            && matches!(trigger, SkillOpTrigger::Event(_))
            && !started_before_terminal
            && managers
                .terminal_outcome()
                .and_then(|outcome| outcome.winning_team())
                .is_some_and(|winning_team| {
                    subscriber
                        .as_ref()
                        .and_then(|subscriber| base_pool.team_type(subscriber.owner_uid))
                        .is_some_and(|team| team != winning_team)
                })
        {
            if !defeating_hit::completes_receipt(managers, &trigger, &op, frame_owner.as_ref()) {
                continue;
            }
            if let Some(key) = frame_group_key {
                terminal_receipt_groups.insert(key);
            }
        }
        let parent_path = if let Some(IndependentParent::SharedRoot { root, wrapper }) =
            &independent_parent_group
        {
            let existing = wrapper.borrow().clone();
            let path = existing.unwrap_or_else(|| {
                let existing_root = root.borrow().clone();
                let root_path = existing_root.unwrap_or_else(|| {
                    let path = push_root(
                        &mut result.frames,
                        FrameOwner::Command,
                        frame_trigger(&trigger),
                    );
                    *root.borrow_mut() = Some(path.clone());
                    path
                });
                let path = push_child(
                    &mut result.frames,
                    &root_path,
                    FrameOwner::EventRule,
                    frame_trigger(&trigger),
                );
                *wrapper.borrow_mut() = Some(path.clone());
                path
            });
            Some(path)
        } else if let Some(IndependentParent::PerSkill(group)) = &independent_parent_group {
            let existing = group.borrow().clone();
            let path = existing.unwrap_or_else(|| {
                let root = push_root(
                    &mut result.frames,
                    if matches!(frame_owner, Some(FrameOwner::Skill { .. })) {
                        FrameOwner::Command
                    } else {
                        FrameOwner::EventRule
                    },
                    frame_trigger(&trigger),
                );
                let path = if matches!(frame_owner, Some(FrameOwner::Skill { .. })) {
                    push_child(
                        &mut result.frames,
                        &root,
                        FrameOwner::EventRule,
                        frame_trigger(&trigger),
                    )
                } else {
                    root
                };
                *group.borrow_mut() = Some(path.clone());
                path
            });
            Some(path)
        } else {
            parent_path
        };
        match op {
            RuleOp::ImmediateReservePromotion => {
                let parent_path = frame_path
                    .as_deref()
                    .or(parent_path.as_deref())
                    .expect("action-boundary promotion keeps its action frame");
                let promotions = managers.promote_immediate_reserves();
                let (mut promoted, attach_path) = if !promotions.is_empty() {
                    (
                        crate::engine::runtime::schedule::run_promotions(
                            base_pool,
                            managers,
                            catalog,
                            determinism,
                            context,
                            &promotions,
                        )?,
                        parent_path,
                    )
                } else if managers.fight_version()
                    == crate::engine::fight::versions::FightVersion::V7
                    && !state.has_open_ancestor_action(parent_path)
                    && !queue.iter().any(|queued| {
                        matches!(queued.op, RuleOp::ImmediateReservePromotion)
                            && queued.frame_path.as_deref().is_some_and(|queued_path| {
                                queued_path.len() < parent_path.len()
                                    && parent_path.starts_with(queued_path)
                            })
                    })
                    && result.frames.get(parent_path[0]).is_some_and(|root| {
                        !matches!(
                            root.owner,
                            FrameOwner::Skill { .. } | FrameOwner::ConduitAction { .. }
                        )
                    })
                {
                    let cycle_parent = if parent_path.len() > 1 {
                        &parent_path[..parent_path.len() - 1]
                    } else {
                        parent_path
                    };
                    (
                        crate::engine::runtime::schedule::run_cycles(
                            managers,
                            base_pool,
                            catalog,
                            determinism,
                            context,
                        )?,
                        cycle_parent,
                    )
                } else {
                    continue;
                };
                if promoted.frames.is_empty() {
                    continue;
                }
                for frame in promoted.frames.drain(..) {
                    push_frame_child(&mut result.frames, attach_path, frame);
                }
                result.outcomes.append(&mut promoted.outcomes);
                result.events.append(&mut promoted.events);
            }
            RuleOp::CompleteCombatantSummons(entrants) => {
                let cast = frame_path.expect("summon completion keeps its cast frame");
                summon_entry::release(queue, &cast, entrants, pool, managers, state);
            }
            RuleOp::DeathEventGroupComplete(group) => {
                let parent_path = parent_path
                    .as_deref()
                    .or(frame_path.as_deref())
                    .expect("death event group completion keeps its parent frame");
                defeat::complete_group(
                    DrainAccess {
                        managers,
                        pool,
                        catalog,
                        determinism,
                        result: &mut result,
                        state,
                    },
                    group,
                    parent_path,
                    queue,
                )?;
            }
            RuleOp::SubscriberGroupComplete => {
                let group = subscriber
                    .as_ref()
                    .and_then(|subscriber| subscriber.group.as_ref())
                    .expect("subscriber group completion keeps its group identity");
                let deaths = state
                    .take_subscriber_deaths(group)
                    .into_iter()
                    .filter(|(death, _)| managers.hp.is_current_death(*death))
                    .collect::<Vec<_>>();
                let mut settlements = Vec::new();
                for (death, parent_path) in &deaths {
                    if let Some(cleanup) = queued_defeated_entity_halo_cleanup(
                        managers,
                        death.transition(),
                        parent_path,
                    ) {
                        settlements.push(cleanup);
                    }
                    settlements.push(queued_death_settlement(*death, parent_path));
                }
                if let Some((death, parent_path)) = deaths.first() {
                    let death = death.transition();
                    settlements.push(queued_terminal_settlement(
                        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
                            source_uid: death.source_uid,
                            target_uid: death.target_uid,
                        }),
                        parent_path,
                    ));
                }
                prepend(queue, settlements);
            }
            RuleOp::TerminalSettlement => {
                commit_terminal(managers, base_pool, context, state, &mut result.events);
            }
            RuleOp::ScheduledDot(step) => {
                if managers.hp.current(step.target_uid()) <= 0 {
                    continue;
                }
                let expanded = crate::engine::skill::behavior::periodic::expand_scheduled_dot(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    *step,
                );
                if !expanded.is_empty() {
                    prepend(
                        queue,
                        expanded.into_iter().map(|op| QueuedOp {
                            op,
                            trigger: trigger.clone(),
                            skill_execution: None,
                            frame_path: frame_path.clone(),
                            parent_path: parent_path.clone(),
                            frame_group: frame_group.clone(),
                            independent_parent_group: independent_parent_group.clone(),
                            frame_owner: frame_owner.clone(),
                            subscriber: subscriber.clone(),
                            caster_frame: caster_frame.clone(),
                        }),
                    );
                }
            }
            RuleOp::RepeatPoison(step) => {
                if managers.hp.current(step.owner_uid()) <= 0 {
                    managers
                        .hp
                        .reserve_hurt_merge_flags(step.unallocated_merge_flags(managers));
                    continue;
                }
                let expanded = crate::engine::skill::buff_act::repeat_poison::expand_step(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    *step,
                );
                if !expanded.is_empty() {
                    prepend(
                        queue,
                        expanded.into_iter().map(|op| QueuedOp {
                            op,
                            trigger: trigger.clone(),
                            skill_execution: None,
                            frame_path: frame_path.clone(),
                            parent_path: parent_path.clone(),
                            frame_group: frame_group.clone(),
                            independent_parent_group: independent_parent_group.clone(),
                            frame_owner: frame_owner.clone(),
                            subscriber: subscriber.clone(),
                            caster_frame: caster_frame.clone(),
                        }),
                    );
                }
            }
            RuleOp::HeatScaleUseSkill(mut buff_act) => {
                buff_act.owner_alive = managers.hp.current(buff_act.owner_uid) > 0;
                if let Some(cast) = crate::engine::mechanic::lingering_glow::ready_cast_rule_ops(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    &buff_act,
                ) {
                    let expanded = cast.outputs.into_iter().map(|op| QueuedOp {
                        op,
                        trigger: trigger.clone(),
                        skill_execution: None,
                        frame_path: frame_path.clone(),
                        parent_path: parent_path.clone(),
                        frame_group: frame_group.clone(),
                        independent_parent_group: independent_parent_group.clone(),
                        frame_owner: frame_owner.clone(),
                        subscriber: subscriber.clone(),
                        caster_frame: caster_frame.clone(),
                    });
                    prepend(queue, expanded);
                }
            }
            RuleOp::ConvertAndUse { owner_uid } => {
                let parent = frame_path
                    .as_deref()
                    .or(parent_path.as_deref())
                    .and_then(|path| active_skill_scope_path(&result.frames, path))
                    .ok_or(DrainError::MissingActiveSkillContext)?;
                convert_and_use::run(
                    DrainAccess {
                        managers,
                        pool: base_pool,
                        catalog,
                        determinism,
                        result: &mut result,
                        state,
                    },
                    context,
                    &parent,
                    owner_uid,
                )?;
            }
            RuleOp::Skill(invocation) => drain_skill(
                DrainAccess {
                    managers,
                    pool,
                    catalog,
                    determinism,
                    result: &mut result,
                    state,
                },
                base_pool,
                context,
                queue,
                QueuedOp {
                    op: invocation,
                    trigger,
                    skill_execution,
                    frame_path,
                    parent_path,
                    frame_group,
                    independent_parent_group: None,
                    frame_owner,
                    subscriber,
                    caster_frame,
                },
            )?,
            RuleOp::FreezeActiveSkillRates => {
                let frame_path = frame_path.ok_or(DrainError::MissingActiveSkillContext)?;
                let execution = queue
                    .iter_mut()
                    .find_map(|queued| {
                        (matches!(queued.trigger, SkillOpTrigger::Active)
                            && queued.frame_path.as_ref() == Some(&frame_path)
                            && matches!(queued.op, RuleOp::Skill(_)))
                        .then_some(queued.skill_execution.as_mut())
                        .flatten()
                    })
                    .ok_or(DrainError::MissingActiveSkillContext)?;
                execution.freeze_rate_amounts(&managers.gauge);
            }
            RuleOp::ApplyOpeningMight {
                action,
                attribute,
                delta,
            } => {
                let frame = frame_path.ok_or(DrainError::MissingActiveSkillContext)?;
                skill_dispatch::apply_opening_might(
                    &result.frames,
                    queue,
                    &frame,
                    action,
                    (attribute, delta),
                )?;
            }
            RuleOp::ApplyActionStartAttackAttribute {
                owner_skill_id,
                args,
                action,
                attribute,
                delta,
            } => {
                let frame = frame_path.ok_or(DrainError::MissingActiveSkillContext)?;
                skill_dispatch::apply_action_start_attack_attribute(
                    &result.frames,
                    queue,
                    &frame,
                    owner_skill_id,
                    args,
                    action,
                    (attribute, delta),
                )?;
            }
            RuleOp::ExpandActiveSkillTargets {
                additional_count,
                consume,
            } => {
                let frame_path = frame_path.ok_or(DrainError::MissingActiveSkillContext)?;
                let action_path = active_skill_scope_path(&result.frames, &frame_path)
                    .ok_or(DrainError::MissingActiveSkillContext)?;
                let expanded = queue
                    .iter_mut()
                    .find_map(|queued| {
                        (matches!(queued.trigger, SkillOpTrigger::Active)
                            && queued.frame_path.as_ref() == Some(&action_path)
                            && matches!(queued.op, RuleOp::Skill(_)))
                        .then_some(queued.skill_execution.as_mut())
                        .flatten()
                    })
                    .ok_or(DrainError::MissingActiveSkillContext)?
                    .expand_skill_targets(managers, pool, additional_count);
                if expanded && let Some(consume) = consume {
                    drain_command(
                        DrainAccess {
                            managers,
                            pool,
                            catalog,
                            determinism,
                            result: &mut result,
                            state,
                        },
                        base_pool,
                        context,
                        queue,
                        &mut buffers,
                        QueuedOp {
                            op: RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(consume))),
                            trigger,
                            skill_execution,
                            frame_path: Some(frame_path),
                            parent_path,
                            frame_group,
                            frame_owner,
                            subscriber,
                            caster_frame,
                            independent_parent_group,
                        },
                    )?;
                }
            }
            RuleOp::Command(BattleCommand::Buff(
                crate::engine::manager::buff::BuffCommand::RemoveConsumedRiposte(ref remove),
            )) if !crate::engine::skill::buff_act::riposte::admits_consumed_riposte(
                managers,
                match &trigger {
                    SkillOpTrigger::Event(event) => Some(event),
                    _ => None,
                },
                remove,
            ) =>
            {
                continue;
            }
            command @ (RuleOp::Command(_)
            | RuleOp::Publish(_)
            | RuleOp::SkillLifecycle(_)
            | RuleOp::ActionHandSettlement { .. }
            | RuleOp::DeathSettlement(_)
            | RuleOp::BeginSkillAction { .. }
            | RuleOp::PaySkillAction { .. }
            | RuleOp::DebitUltimate { .. }
            | RuleOp::PayDelegatedUltimate { .. }
            | RuleOp::PaidSkillStarted(_)
            | RuleOp::BuffFeatureMarker(_)
            | RuleOp::EffectMarker(_)
            | RuleOp::CopyPreview { .. }
            | RuleOp::SceneChange { .. }
            | RuleOp::BuffActTrigger(_)
            | RuleOp::BuffActInfoMarker(_)
            | RuleOp::MarkBuffActFired { .. }
            | RuleOp::ModifyActiveSkillTargets { .. }
            | RuleOp::NuoDiKaHit(_)) => drain_command(
                DrainAccess {
                    managers,
                    pool,
                    catalog,
                    determinism,
                    result: &mut result,
                    state,
                },
                base_pool,
                context,
                queue,
                &mut buffers,
                QueuedOp {
                    op: command,
                    trigger,
                    skill_execution,
                    frame_path,
                    parent_path,
                    frame_group,
                    frame_owner,
                    subscriber,
                    caster_frame,
                    independent_parent_group,
                },
            )?,
        }
        buffers.reactive_reactions.flush_ready(queue);
    }

    Ok(result)
}

fn release_invocation_progress(
    managers: &mut BattleManagers,
    invocation: &crate::engine::skill::action::SkillInvocation,
) {
    if invocation.phase.is_none()
        && let Some(key) = invocation.release_progress
    {
        managers.release_held_rule_progress(invocation.plan.source_uid, key);
    }
}

fn cancel_invocation_progress(
    managers: &mut BattleManagers,
    state: &mut DrainState,
    action_path: Option<&FramePath>,
    invocation: &crate::engine::skill::action::SkillInvocation,
) {
    release_invocation_progress(managers, invocation);
    let Some(action_path) = action_path else {
        return;
    };
    for queued in state.cancel_action(action_path) {
        if let RuleOp::Skill(invocation) = queued.op {
            release_invocation_progress(managers, &invocation);
        }
    }
}

fn drain_nested_queue(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    mut queue: VecDeque<QueuedOp>,
    result: &mut DrainResult,
    state: &mut DrainState,
) -> Result<(), DrainError> {
    state.enter_nested();
    let nested = drain_state_queue(
        managers,
        pool,
        catalog,
        determinism,
        &mut queue,
        std::mem::take(&mut result.frames),
        state,
    );
    state.leave_nested();
    let nested = nested?;
    result.outcomes.extend(nested.outcomes);
    result.events.extend(nested.events);
    result.frames = nested.frames;
    Ok(())
}

fn drain_death_settlement_queue(
    access: DrainAccess<'_>,

    queue: VecDeque<QueuedOp>,

    deaths: &[crate::engine::manager::hp::PendingDeath],
) -> Result<Vec<crate::engine::manager::hp::PendingDeath>, DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    state.defeats.enter(deaths);
    let nested = drain_nested_queue(managers, pool, catalog, determinism, queue, result, state);
    let redefeated = state.defeats.leave();
    nested.map(|()| redefeated)
}

fn drain_defeated_entity_halo_cleanup(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    cleanup: Option<QueuedOp>,
    result: &mut DrainResult,
    state: &mut DrainState,
) -> Result<(), DrainError> {
    let Some(cleanup) = cleanup else {
        return Ok(());
    };
    drain_nested_queue(
        managers,
        pool,
        catalog,
        determinism,
        VecDeque::from([cleanup]),
        result,
        state,
    )
}

fn commit_terminal(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    context: TargetContext,
    state: &DrainState,
    events: &mut Vec<BattleEvent>,
) {
    if !state.defeats.in_progress()
        && managers.terminal_outcome().is_none()
        && context.battle_id > 0
        && let Some(outcome) = crate::engine::round::outcome::terminal_outcome_for_battle_id(
            context.battle_id,
            pool,
            managers,
        )
        && let Some(winning_team) = outcome.winning_team()
        && managers.commit_terminal(outcome)
    {
        events.push(BattleEvent::BattleTerminalCommitted {
            outcome,
            winning_team,
        });
    }
}

fn invocation_frame_target(
    invocation: &crate::engine::skill::action::SkillInvocation,
    trigger: &SkillOpTrigger,
) -> Option<i64> {
    invocation.frame_target.or_else(|| match invocation.target {
        crate::engine::skill::action::SkillTarget::Explicit(uid) => Some(uid),
        crate::engine::skill::action::SkillTarget::Inherited => match trigger {
            SkillOpTrigger::Event(event) => event.target_uid(),
            SkillOpTrigger::Active | SkillOpTrigger::Setup { .. } => None,
        },
        crate::engine::skill::action::SkillTarget::Configured
        | crate::engine::skill::action::SkillTarget::LogicRule(_) => None,
    })
}

fn attach_buff_grant_relation(
    op: RuleOp,
    consequence: crate::engine::skill::condition::registry::ConsequencePolicy,
) -> RuleOp {
    use crate::engine::skill::rule::output::BattleCommand;

    match op {
        RuleOp::Command(BattleCommand::Buff(crate::engine::manager::buff::BuffCommand::Grant(
            grant,
        ))) if consequence
            == crate::engine::skill::condition::registry::ConsequencePolicy::LatestHolderGrant =>
        {
            RuleOp::Command(BattleCommand::BuffMoveToHolder(grant))
        }
        RuleOp::Command(BattleCommand::Buff(command)) => {
            RuleOp::Command(BattleCommand::Buff(attach_relation(command, consequence)))
        }
        RuleOp::Command(BattleCommand::BloodtitheSpend(mut command)) => {
            command.buff = attach_relation(command.buff, consequence);
            RuleOp::Command(BattleCommand::BloodtitheSpend(command))
        }
        other => other,
    }
}

fn attach_relation(
    command: crate::engine::manager::buff::BuffCommand,
    consequence: crate::engine::skill::condition::registry::ConsequencePolicy,
) -> crate::engine::manager::buff::BuffCommand {
    use crate::engine::manager::buff::{BuffCommand, BuffGrantRelation, RelatedBuffGrant};
    use crate::engine::skill::condition::registry::ConsequencePolicy;

    let relation = match consequence {
        ConsequencePolicy::NormalBuffGrant => BuffGrantRelation::Normal,
        ConsequencePolicy::AllyActionBuffGrant => BuffGrantRelation::AllyAction,
        _ => return command,
    };
    match command {
        BuffCommand::Grant(grant) => {
            BuffCommand::GrantRelated(RelatedBuffGrant { grant, relation })
        }
        BuffCommand::GrantSourceRelative(mut stateful) => {
            stateful.relation = Some(relation);
            BuffCommand::GrantSourceRelative(stateful)
        }
        BuffCommand::GrantSharedAttribute(mut shared) => {
            shared.relation = Some(relation);
            BuffCommand::GrantSharedAttribute(shared)
        }
        other => other,
    }
}

fn output_frame_path(
    owner: crate::engine::skill::behavior::registry::OutputOwner,
    current: &[usize],
) -> Vec<usize> {
    use crate::engine::skill::behavior::registry::OutputOwner;
    match owner {
        OutputOwner::Skill => return current.to_vec(),
        OutputOwner::Parent => {}
        OutputOwner::CausingEvent
        | OutputOwner::TriggerParent
        | OutputOwner::ActionSkillReaction
        | OutputOwner::NestedLifecycleMechanic
        | OutputOwner::InitialSovereignBoost
        | OutputOwner::SetupParent
        | OutputOwner::SetupOrFinalSettlementParent => {
            unreachable!("conditional output ownership must be resolved before draining")
        }
    }
    let mut parent = current.to_vec();
    parent.pop();
    if parent.is_empty() {
        current.to_vec()
    } else {
        parent
    }
}

fn ensure_frame(
    frames: &mut Vec<SemanticFrame>,
    current: Option<FramePath>,
    parent: Option<&[usize]>,
    owner: FrameOwner,
    trigger: &SkillOpTrigger,
) -> FramePath {
    current.unwrap_or_else(|| {
        let trigger = frame_trigger(trigger);
        match parent {
            Some(parent) => push_child(frames, parent, owner, trigger),
            None => push_root(frames, owner, trigger),
        }
    })
}

fn frame_trigger(trigger: &SkillOpTrigger) -> FrameTrigger {
    match trigger {
        SkillOpTrigger::Active => FrameTrigger::Active,
        SkillOpTrigger::Event(event) => FrameTrigger::Event(event.clone()),
        SkillOpTrigger::Setup { stage, priority } => FrameTrigger::Setup {
            stage: *stage,
            priority: *priority,
        },
    }
}

fn prepend(queue: &mut VecDeque<QueuedOp>, items: impl IntoIterator<Item = QueuedOp>) {
    let items = items.into_iter().collect::<Vec<_>>();
    for item in items.into_iter().rev() {
        queue.push_front(item);
    }
}

// The reaction step inside an action that cast a held skill; the action's own casts have none.
fn casting_reaction(
    frames: &[SemanticFrame],
    action_path: &[usize],
    frame_path: &[usize],
) -> Option<FrameOwner> {
    (action_path.len() + 1..=frame_path.len())
        .rev()
        .find_map(|len| match owner_at_path(frames, &frame_path[..len]) {
            owner @ FrameOwner::Skill { .. } => Some(owner.clone()),
            _ => None,
        })
}

fn insert_after_frame(
    queue: &mut VecDeque<QueuedOp>,
    frame_path: &[usize],
    items: impl IntoIterator<Item = QueuedOp>,
) {
    let index = queue
        .iter()
        .rposition(|queued| queued_belongs_to_frame_subtree(queued, frame_path))
        .map_or(0, |index| index + 1);
    for (offset, item) in items.into_iter().enumerate() {
        queue.insert(index + offset, item);
    }
}

fn queued_belongs_to_frame_subtree(queued: &QueuedOp, frame_path: &[usize]) -> bool {
    queued
        .frame_path
        .as_deref()
        .is_some_and(|path| path.starts_with(frame_path))
        || queued
            .parent_path
            .as_deref()
            .is_some_and(|path| path.starts_with(frame_path))
        || queued.frame_group.as_ref().is_some_and(|group| {
            group
                .borrow()
                .as_deref()
                .is_some_and(|path| path.starts_with(frame_path))
        })
}

#[cfg(test)]
mod tests;
