use super::{
    event::{queued_entity_entry_followups, route_skill_start_settlement},
    *,
};
use crate::engine::{
    event::{
        kind::EventKind,
        subscription::{PublicationPhase, ReactionTiming},
    },
    skill::buff_act::registry::RuntimeFrameScope,
};

/// One dispatch of an event's reactions: where they attach and which ones are selected.
#[derive(Clone, Copy)]
pub(in crate::engine::runtime::drain) struct ReactionDispatch<'a> {
    pub frame: ReactionFrame<'a>,
    pub entry_halo_scope: Option<&'a [usize]>,
    pub lane: Option<ReactionLane>,
    pub owner_uids: Option<&'a [i64]>,
    pub execute_unscoped_after_action: bool,
    pub publication_phase: Option<PublicationPhase>,
    pub hit_passives_pending: bool,
}

impl<'a> ReactionDispatch<'a> {
    /// An unscoped dispatch of every reaction to `event`.
    pub(in crate::engine::runtime::drain) fn for_event(event: &'a BattleEvent) -> Self {
        Self {
            frame: ReactionFrame::for_event(event),
            entry_halo_scope: None,
            lane: None,
            owner_uids: None,
            execute_unscoped_after_action: false,
            publication_phase: None,
            hit_passives_pending: false,
        }
    }
}

struct ReactionPlan<'a> {
    dispatch: ReactionDispatch<'a>,
    subscribers: crate::engine::skill::subscriber::EventSubscribers,
}

impl<'a> ReactionPlan<'a> {
    fn new(
        pool: &TargetPool,
        managers: &BattleManagers,
        catalog: &SkillEffectCatalog,
        dispatch: ReactionDispatch<'a>,
    ) -> Result<Self, DrainError> {
        let subscribers = dispatcher::discover_selected_event(
            pool,
            managers,
            catalog,
            dispatch.frame.event,
            dispatch.owner_uids,
        )?;
        Ok(Self {
            dispatch,
            subscribers,
        })
    }
}

pub(in crate::engine::runtime::drain) fn dispatch_reactions(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    dispatch: ReactionDispatch<'_>,
    mut multiplicity: Option<&mut crate::engine::event::dispatcher::DispatchMultiplicity<'_>>,
) -> Result<ReactionBatch, DrainError> {
    let ReactionDispatch {
        frame:
            ReactionFrame {
                event,
                parent_path,
                reuse_path,
                action_path,
                ..
            },
        entry_halo_scope,
        lane,
        owner_uids,
        execute_unscoped_after_action,
        publication_phase,
        ..
    } = dispatch;
    let mut reactions = ReactionBatch::default();
    let lifecycle_pool = matches!(
        event,
        BattleEvent::EntityEntered { .. } | BattleEvent::EntityTransformed { .. }
    )
    .then(|| pool.runtime_view(managers));
    let pool = lifecycle_pool.as_ref().unwrap_or(pool);
    let lifecycle_owner = match event {
        BattleEvent::EntityEntered { target_uid, .. }
        | BattleEvent::EntityTransformed { target_uid, .. } => Some([*target_uid]),
        _ => None,
    };
    let requested_owner_uids =
        owner_uids.or_else(|| lifecycle_owner.as_ref().map(|owners| owners.as_slice()));
    let scoped_owner_uids = terminal_owner_scope(pool, managers, requested_owner_uids);
    let owner_uids = scoped_owner_uids.as_deref();
    if let BattleEvent::SkillEffectsPrepared(action) = event
        && !managers.buff.observes(EventKind::SkillEffectsPrepared)
    {
        if publication_phase.is_none_or(|phase| phase == PublicationPhase::AfterPublish)
            && matches!(lane, None | Some(ReactionLane::Skills))
            && owner_uids.is_none_or(|owners| owners.contains(&action.source_uid))
        {
            let owner = [action.source_uid];
            let plan = ReactionPlan::new(
                pool,
                managers,
                catalog,
                ReactionDispatch {
                    lane: Some(ReactionLane::Skills),
                    owner_uids: Some(&owner),
                    ..dispatch
                },
            )?;
            reactions.after_publish = queued_selected_timing(
                pool,
                managers,
                catalog,
                determinism,
                &plan,
                (PublicationPhase::AfterPublish, ReactionTiming::Immediate),
                multiplicity,
            )?;
        }
        return Ok(reactions);
    }
    let transaction_ops = if !matches!(lane, Some(ReactionLane::Skills)) {
        crate::engine::skill::buff_act::transaction_rule_ops_for(managers, event, |definition| {
            reaction_lane_accepts_buff_act(
                lane,
                definition.key.opcode,
                definition.key.type_name,
                None,
            )
        })
    } else {
        Vec::new()
    }
    .into_iter()
    .filter(|(feature, _)| owner_uids.is_none_or(|uids| uids.contains(&feature.owner_uid)))
    .collect::<Vec<_>>();
    let mut transaction_frame_groups = std::collections::HashMap::new();
    for (feature, op) in transaction_ops {
        let definition = required_buff_act_definition(feature.act_id(), &feature.act_type)?;
        if !reaction_lane_accepts_buff_act(
            lane,
            definition.key.opcode,
            definition.key.type_name,
            Some(feature.effect_time),
        ) {
            continue;
        }
        let timing = definition.runtime.schedule.timing_for(
            managers.catalog(),
            feature.buff_id,
            feature.values.get(1..).unwrap_or_default(),
            event.kind(),
        );
        let publication =
            crate::engine::skill::buff_act::transaction_publication(&feature, &op, event, managers)
                .ok_or_else(|| DrainError::MissingBuffActDefinition {
                    opcode: feature.act_id(),
                    type_name: feature.act_type.clone(),
                })?;
        let selected_for_pass = publication_phase.is_none_or(|phase| {
            if timing == ReactionTiming::AfterAction {
                phase == PublicationPhase::AfterPublish
            } else {
                publication == phase
            }
        });
        if !selected_for_pass {
            continue;
        }
        if timing == ReactionTiming::AfterAction
            && action_path.is_none()
            && !execute_unscoped_after_action
        {
            continue;
        }
        let frame_scope = definition.runtime.frame.frame_scope;
        let causing_path = reuse_path.or(parent_path);
        let (frame_path, parent_path) = match frame_scope {
            RuntimeFrameScope::CausingFrame => (causing_path.map(|path| path.to_vec()), None),
            RuntimeFrameScope::SubscriberFrame | RuntimeFrameScope::SubscriberFramePublishAfter => {
                let parent = if timing == ReactionTiming::AfterAction {
                    action_path.or(causing_path)
                } else {
                    causing_path
                };
                (None, parent.map(|path| path.to_vec()))
            }
            RuntimeFrameScope::IndependentEvent => (None, None),
        };

        let frame_group = matches!(
            frame_scope,
            RuntimeFrameScope::CausingFrame
                | RuntimeFrameScope::SubscriberFrame
                | RuntimeFrameScope::SubscriberFramePublishAfter
        )
        .then(|| {
            transaction_frame_groups
                .entry((feature.owner_uid, feature.buff_uid, feature.act_id()))
                .or_insert_with(|| std::rc::Rc::new(std::cell::RefCell::new(None)))
                .clone()
        });
        let queued = QueuedOp {
            op,
            trigger: SkillOpTrigger::Event(event.clone()),
            skill_execution: None,
            frame_path,
            parent_path,
            frame_group,
            independent_parent_group: None,
            frame_owner: Some(FrameOwner::BuffAct {
                owner_uid: feature.owner_uid,
                source_uid: feature.source_uid,
                buff_uid: feature.buff_uid,
                buff_id: feature.buff_id,
                key: definition.key,
            }),
            subscriber: Some(SubscriberContext::new(feature.owner_uid)),
            caster_frame: None,
        };
        let destination = match timing {
            ReactionTiming::AfterAction => &mut reactions.after_action,
            ReactionTiming::AttackedSkills if action_path.is_some() => {
                &mut reactions.attacked_skills
            }
            ReactionTiming::HpThresholds => &mut reactions.hp_thresholds,
            ReactionTiming::BeforeAfterHitObservers => &mut reactions.before_after_hit_observers,
            ReactionTiming::AfterHitObservers if action_path.is_some() => {
                &mut reactions.after_hit_skills
            }
            ReactionTiming::AfterHitShell => &mut reactions.after_hit_shell,
            ReactionTiming::AfterSettlement => &mut reactions.after_settlement,
            _ if publication == PublicationPhase::BeforePublish => &mut reactions.before_publish,
            _ => &mut reactions.after_publish,
        };
        destination.push(queued);
    }
    let plan = ReactionPlan::new(
        pool,
        managers,
        catalog,
        ReactionDispatch {
            owner_uids,
            ..dispatch
        },
    )?;
    let runs_before =
        publication_phase.is_none_or(|phase| phase == PublicationPhase::BeforePublish);
    let runs_per_hit =
        publication_phase.is_none_or(|phase| phase == PublicationPhase::AfterEachHit);
    let runs_after = publication_phase.is_none_or(|phase| phase == PublicationPhase::AfterPublish);
    if runs_before {
        reactions.before_publish.extend(queued_selected_timing(
            pool,
            managers,
            catalog,
            determinism,
            &plan,
            (PublicationPhase::BeforePublish, ReactionTiming::Immediate),
            multiplicity.as_deref_mut(),
        )?);
    }
    if runs_per_hit {
        reactions.after_publish.extend(queued_selected_timing(
            pool,
            managers,
            catalog,
            determinism,
            &plan,
            (PublicationPhase::AfterEachHit, ReactionTiming::Immediate),
            multiplicity.as_deref_mut(),
        )?);
    }
    let mut after_hit_settlements = Vec::new();
    if lane.is_none()
        && let BattleEvent::SkillAction(action) = event
    {
        let owner_cast_slot = managers
            .conduit
            .incantation_cast_slot(action)
            .unwrap_or(action.skill_slot);
        for settlement in managers
            .buff
            .plan_action_settlements(action, owner_cast_slot)
        {
            let in_action = settlement.in_action;
            let queue = if settlement.after_hit_reactions {
                &mut after_hit_settlements
            } else {
                &mut reactions.after_publish
            };
            queue.push(QueuedOp {
                op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Buff(
                    settlement.command,
                )),
                trigger: SkillOpTrigger::Event(event.clone()),
                skill_execution: None,
                frame_path: in_action
                    .then(|| parent_path.map(|path| path.to_vec()))
                    .flatten(),
                parent_path: parent_path.map(|path| path.to_vec()),
                frame_group: None,
                independent_parent_group: None,
                frame_owner: (!in_action).then_some(FrameOwner::BuffAct {
                    owner_uid: settlement.owner_uid,
                    source_uid: settlement.source_uid,
                    buff_uid: settlement.buff_uid,
                    buff_id: settlement.buff_id,
                    key: settlement.trigger.key(),
                }),
                subscriber: None,
                caster_frame: None,
            });
        }
        if runs_after {
            for settlement in
                crate::engine::skill::buff_act::bullet::counted_attack_charge_settlements(
                    managers, action,
                )
            {
                reactions.after_publish.push(QueuedOp {
                    op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Buff(
                        settlement.command,
                    )),
                    trigger: SkillOpTrigger::Event(event.clone()),
                    skill_execution: None,
                    frame_path: None,
                    parent_path: parent_path.map(|path| path.to_vec()),
                    frame_group: None,
                    independent_parent_group: None,
                    frame_owner: Some(FrameOwner::BuffAct {
                        owner_uid: settlement.owner_uid,
                        source_uid: settlement.source_uid,
                        buff_uid: settlement.buff_uid,
                        buff_id: settlement.buff_id,
                        key: settlement.key,
                    }),
                    subscriber: None,
                    caster_frame: None,
                });
            }
        }
    }
    if runs_after {
        let (mut selected, after_settlement) = queued_selected_timing_and_after_settlement(
            pool,
            managers,
            catalog,
            determinism,
            &plan,
            (PublicationPhase::AfterPublish, ReactionTiming::Immediate),
            multiplicity.as_deref_mut(),
        )?;
        let settlement = if lane.is_none() {
            route_skill_start_settlement(event, reuse_path, &mut selected)
        } else {
            None
        };
        reactions.after_publish.extend(selected);
        reactions.after_settlement.extend(after_settlement);
        if lane.is_none()
            && let BattleEvent::SkillAction(action) = event
            && action.phase == crate::engine::skill::action::SkillPhase::HitPassives
        {
            order_owner_action_charge_settlements(&mut reactions.after_publish, action.source_uid);
        }
        if let Some(settlement) = settlement {
            reactions.after_publish.push(settlement);
        }
    }
    reactions.after_publish.extend(after_hit_settlements);
    for timing in [
        ReactionTiming::LateAllyAction,
        ReactionTiming::AfterSettlement,
        ReactionTiming::AfterSkill,
        ReactionTiming::AfterHitSkills,
        ReactionTiming::AttackedSkills,
        ReactionTiming::HpThresholds,
        ReactionTiming::BeforeAfterHitObservers,
        ReactionTiming::AfterHitObservers,
        ReactionTiming::AfterHitShell,
        ReactionTiming::AfterSharedHit,
        ReactionTiming::AfterAction,
    ] {
        let destination = match timing {
            ReactionTiming::AfterSettlement => &mut reactions.after_settlement,
            ReactionTiming::AfterSkill => &mut reactions.after_skill,
            ReactionTiming::AfterHitSkills => &mut reactions.after_hit,
            ReactionTiming::AttackedSkills if action_path.is_some() => {
                &mut reactions.attacked_skills
            }
            ReactionTiming::HpThresholds => &mut reactions.hp_thresholds,
            ReactionTiming::BeforeAfterHitObservers => &mut reactions.before_after_hit_observers,
            ReactionTiming::AfterHitObservers if action_path.is_some() => {
                &mut reactions.after_hit_skills
            }
            ReactionTiming::AfterHitShell => &mut reactions.after_hit_shell,
            ReactionTiming::AfterSharedHit => &mut reactions.shared_hit_skills,
            ReactionTiming::AfterAction => &mut reactions.after_action,
            ReactionTiming::Immediate
            | ReactionTiming::LateAllyAction
            | ReactionTiming::AfterHitPassives
            | ReactionTiming::ReleasedTargetHit
            | ReactionTiming::AttackedSkills
            | ReactionTiming::AfterHitObservers => &mut reactions.after_publish,
        };
        for publication in [
            PublicationPhase::BeforePublish,
            PublicationPhase::AfterEachHit,
            PublicationPhase::AfterPublish,
        ] {
            if (publication == PublicationPhase::BeforePublish && !runs_before)
                || (publication == PublicationPhase::AfterEachHit && !runs_per_hit)
                || (publication == PublicationPhase::AfterPublish && !runs_after)
            {
                continue;
            }
            destination.extend(queued_selected_timing(
                pool,
                managers,
                catalog,
                determinism,
                &plan,
                (publication, timing),
                multiplicity.as_deref_mut(),
            )?);
        }
    }
    if lane.is_none() {
        let duration_advances = crate::engine::manager::buff::BuffDurationAdvance::for_event(event);
        reactions
            .after_publish
            .extend(duration_advances.into_iter().map(|advance| QueuedOp {
                op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Buff(
                    crate::engine::manager::buff::BuffCommand::AdvanceDuration(advance),
                )),
                trigger: SkillOpTrigger::Event(event.clone()),
                skill_execution: None,
                frame_path: reuse_path.map(|path| path.to_vec()),
                parent_path: None,
                frame_group: None,
                independent_parent_group: None,
                frame_owner: Some(FrameOwner::EventRule),
                subscriber: None,
                caster_frame: None,
            }));
        if publication_phase.is_none_or(|phase| phase == PublicationPhase::AfterPublish) {
            reactions
                .after_publish
                .extend(queued_entity_entry_followups(
                    managers,
                    pool,
                    event,
                    entry_halo_scope,
                    parent_path,
                )?);
        }
    }
    Ok(reactions)
}

fn reaction_lane_accepts_buff_act(
    lane: Option<ReactionLane>,
    act_id: i32,
    act_type: &str,
    effect_time: Option<i32>,
) -> bool {
    lane.is_none_or(|lane| {
        let timing = crate::engine::skill::buff_act::registry::reaction_timing(act_id, act_type);
        lane.accepts_buff_act(act_id, act_type, effect_time, timing)
    })
}

fn queued_selected_timing(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    plan: &ReactionPlan<'_>,
    (publication, timing): (PublicationPhase, ReactionTiming),
    multiplicity: Option<&mut crate::engine::event::dispatcher::DispatchMultiplicity<'_>>,
) -> Result<Vec<QueuedOp>, DrainError> {
    let (mut primary, after_settlement) = queued_selected_timing_and_after_settlement(
        pool,
        managers,
        catalog,
        determinism,
        plan,
        (publication, timing),
        multiplicity,
    )?;
    primary.extend(after_settlement);
    Ok(primary)
}

fn split_after_settlement_buff_acts(
    dispatched: &mut dispatcher::DispatchBatch,
) -> dispatcher::DispatchBatch {
    let mut deferred = dispatcher::DispatchBatch::default();
    for (subscriber, ops) in &mut dispatched.buff_acts {
        let Ok(Some(list)) = ops else {
            continue;
        };
        if !list
            .iter()
            .any(|op| op.timing == Some(ReactionTiming::AfterSettlement))
        {
            continue;
        }
        let mut primary = Vec::with_capacity(list.len());
        let mut delayed = Vec::new();
        for op in list.drain(..) {
            if op.timing == Some(ReactionTiming::AfterSettlement) {
                delayed.push(op);
            } else {
                primary.push(op);
            }
        }
        *list = primary;
        deferred
            .buff_acts
            .push((subscriber.clone(), Ok(Some(delayed))));
    }
    for next in &mut dispatched.following {
        let next_deferred = split_after_settlement_buff_acts(next);
        if !next_deferred.buff_acts.is_empty() || !next_deferred.following.is_empty() {
            deferred.following.push(next_deferred);
        }
    }
    deferred
}

fn queued_selected_timing_and_after_settlement(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    plan: &ReactionPlan<'_>,
    (publication, timing): (PublicationPhase, ReactionTiming),
    multiplicity: Option<&mut crate::engine::event::dispatcher::DispatchMultiplicity<'_>>,
) -> Result<(Vec<QueuedOp>, Vec<QueuedOp>), DrainError> {
    let frame = plan.dispatch.frame;
    let ReactionFrame {
        event,
        reentry_skill,
        ..
    } = frame;
    let lane = plan.dispatch.lane;
    let reaction_scope = multiplicity.as_ref().map(|multiplicity| {
        (
            multiplicity.event_batch_id,
            multiplicity.action_path.map(|path| path.to_vec()),
        )
    });
    let selected_completion = match (event, reentry_skill) {
        (BattleEvent::AllyAction(action), Some((owner_uid, skill_id, _)))
            if (owner_uid, skill_id) == (action.source_uid, action.skill_id)
                && action.mode.completes_action() =>
        {
            Some((owner_uid, skill_id))
        }
        _ => None,
    };
    let mut dispatched = dispatcher::dispatch_selected_event(
        pool,
        managers,
        catalog,
        determinism,
        event,
        dispatcher::DispatchSelection {
            subscribers: &plan.subscribers,
            publication: Some(publication),
            completing_skill: selected_completion,
            lane,
            timing,
            hit_passives_pending: plan.dispatch.hit_passives_pending,
        },
        multiplicity,
    )?;
    if matches!(event, BattleEvent::AllyAction(_)) {
        dispatched.skills.retain(|(subscriber, _)| {
            !frame
                .ancestor_reactive_skills
                .contains(&(subscriber.owner_uid, subscriber.skill_id))
        });
    }
    if matches!(lane, None | Some(ReactionLane::Skills))
        && event.kind() == crate::engine::event::kind::EventKind::BuffRejected
        && let Some((owner_uid, skill_id, _)) = reentry_skill
    {
        let current = dispatcher::dispatch_selected_skill_event(
            pool,
            managers,
            catalog,
            determinism,
            event,
            dispatcher::DispatchSkillSelection {
                owner_skill: (owner_uid, skill_id),
                publication,
                timing,
            },
        )?;
        for skill in current.skills {
            if !dispatched.skills.contains(&skill) {
                dispatched.skills.push(skill);
            }
        }
    }
    let deferred_batch = split_after_settlement_buff_acts(&mut dispatched);
    let reaction_frame = ReactionFrame {
        reentry_skill: reentry_skill.filter(|_| !matches!(event, BattleEvent::AllyAction(_))),
        ..frame
    };
    let mut queued = queued_reactions(
        pool,
        catalog,
        dispatched,
        reaction_frame,
        reaction_scope.clone(),
    )?;
    let deferred = if deferred_batch.buff_acts.is_empty() && deferred_batch.following.is_empty() {
        Vec::new()
    } else {
        queued_reactions(
            pool,
            catalog,
            deferred_batch,
            reaction_frame,
            reaction_scope.clone(),
        )?
    };
    if matches!(lane, None | Some(ReactionLane::Skills))
        && publication == PublicationPhase::BeforePublish
        && timing == ReactionTiming::Immediate
        && let Some(owner_skill) = selected_completion
    {
        let selected = dispatcher::dispatch_selected_skill_event(
            pool,
            managers,
            catalog,
            determinism,
            event,
            dispatcher::DispatchSkillSelection {
                owner_skill,
                publication,
                timing,
            },
        )?;
        queued.extend(queued_reactions(pool, catalog, selected, frame, None)?);
    }
    Ok((queued, deferred))
}

pub(in crate::engine::runtime::drain) fn dispatch_owner_reactions(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    event: &BattleEvent,
    owner_uids: &[i64],
) -> Result<Vec<QueuedOp>, DrainError> {
    let scoped_owner_uids = terminal_owner_scope(pool, managers, Some(owner_uids))
        .expect("an explicit owner scope remains explicit");
    let dispatched = dispatcher::dispatch_owner_event(
        pool,
        managers,
        catalog,
        determinism,
        event,
        &scoped_owner_uids,
    )?;
    let mut reactions = queued_reactions(
        pool,
        catalog,
        dispatched,
        ReactionFrame::for_event(event),
        None,
    )?;
    let lifecycle_pool =
        matches!(event, BattleEvent::EntityEntered { .. }).then(|| pool.runtime_view(managers));
    let entry_pool = lifecycle_pool.as_ref().unwrap_or(pool);
    reactions.extend(queued_entity_entry_followups(
        managers, entry_pool, event, None, None,
    )?);
    assign_subscriber_death_groups(&mut [&mut reactions]);
    Ok(reactions)
}

pub(in crate::engine::runtime::drain) fn terminal_owner_scope(
    pool: &TargetPool,
    managers: &BattleManagers,
    requested: Option<&[i64]>,
) -> Option<Vec<i64>> {
    let winners = managers
        .terminal_outcome()
        .and_then(|outcome| outcome.winning_team())
        .map(|team| pool.team_uids(team));
    match (requested, winners) {
        (Some(requested), Some(winners)) => Some(
            requested
                .iter()
                .copied()
                .filter(|owner_uid| winners.contains(owner_uid))
                .collect(),
        ),
        (None, Some(winners)) => Some(winners),
        (Some(requested), None) => Some(requested.to_vec()),
        (None, None) => None,
    }
}

fn order_owner_action_charge_settlements(ops: &mut Vec<QueuedOp>, source_uid: i64) {
    use crate::engine::{
        manager::buff::BuffCommand,
        skill::rule::output::{BattleCommand, RuleOp},
    };

    let mut slots = Vec::new();
    for (index, queued) in ops.iter().enumerate() {
        let Some(FrameOwner::BuffAct {
            owner_uid,
            buff_uid,
            ..
        }) = queued.frame_owner
        else {
            continue;
        };
        if owner_uid == source_uid
            && matches!(
                queued.op,
                RuleOp::Command(BattleCommand::Buff(
                    BuffCommand::ConsumeCount(_)
                        | BuffCommand::ConsumeAttackCharge(_)
                        | BuffCommand::ExpireAction(_)
                ))
            )
        {
            slots.push((index, buff_uid));
        }
    }
    if slots.len() <= 1 {
        return;
    }
    let mut staged = std::mem::take(ops)
        .into_iter()
        .map(Some)
        .collect::<Vec<_>>();
    let mut ordered = slots
        .iter()
        .map(|&(index, buff_uid)| {
            (
                buff_uid,
                staged[index].take().expect("matched slot index is unique"),
            )
        })
        .collect::<Vec<_>>();
    ordered.sort_by_key(|(buff_uid, _)| *buff_uid);
    for ((index, _), (_, queued)) in slots.into_iter().zip(ordered) {
        staged[index] = Some(queued);
    }
    *ops = staged.into_iter().flatten().collect();
}
