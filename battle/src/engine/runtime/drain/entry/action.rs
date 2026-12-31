use super::*;
use crate::engine::fight::{rules::Side, versions::FightVersion};
use crate::engine::runtime::determinism::ConduitAimSlot;

pub fn run(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    initial: impl IntoIterator<Item = RuleOp>,
) -> Result<DrainResult, DrainError> {
    let mut queue = initial
        .into_iter()
        .map(|op| QueuedOp {
            op,
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: None,
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        })
        .collect::<VecDeque<_>>();
    drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        Vec::new(),
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_skill(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    invocation: crate::engine::skill::action::SkillInvocation,
    modifiers: crate::engine::skill::action::SkillModifiers,
) -> Result<DrainResult, DrainError> {
    let publishes_card_state =
        invocation.mode == crate::engine::skill::action::SkillExecutionMode::Synchronization;
    let source_uid = invocation.plan.source_uid;
    managers.buff.clear_triggered_buff_additions();
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Skill(invocation),
        trigger: SkillOpTrigger::Active,
        skill_execution: Some(SkillExecution::with_modifiers(context, modifiers)),
        frame_path: None,
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);
    let mut result = drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        Vec::new(),
        DefenderCardCleanupOwner::DeathAction,
    )?;
    if publishes_card_state {
        let team_type = pool
            .team_type(source_uid)
            .ok_or(DrainError::MissingCardStateTeam(source_uid))?;
        result.frames.push(SemanticFrame {
            owner: FrameOwner::SynchronizationCardState { source_uid },
            trigger: FrameTrigger::Active,
            items: vec![crate::engine::runtime::record::FrameItem::Change(Box::new(
                crate::engine::runtime::change::BattleChange::CardStateSnapshot(
                    managers.card.state_snapshot(team_type),
                ),
            ))],
        });
    }
    Ok(result)
}

fn append_fight_task_update(result: &mut DrainResult, managers: &mut BattleManagers) {
    if let Some(change) = managers.fight_task.take_pending(1) {
        push_fight_task_update(result, change);
    }
}

fn push_fight_task_update(
    result: &mut DrainResult,
    change: crate::engine::manager::fight_task::FightTaskChange,
) {
    let path = push_root(
        &mut result.frames,
        FrameOwner::Command,
        FrameTrigger::Active,
    );
    push_change(
        &mut result.frames,
        &path,
        crate::engine::runtime::change::BattleChange::FightTask(change),
    );
}

pub(crate) fn settle_fight_tasks(
    result: &mut DrainResult,
    managers: &mut BattleManagers,
    round: i32,
) {
    if let Some(change) = managers.fight_task.record_victory(round, 1) {
        push_fight_task_update(result, change);
    }
}

#[cfg(test)]
pub fn run_action(
    battle: BattleAccess<'_>,
    prelude: impl IntoIterator<Item = RuleOp>,
    action_cost: Option<crate::engine::manager::ex_point::ExPointCommand>,
    invocation: crate::engine::skill::action::SkillInvocation,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    run_root_action(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        prelude,
        action_cost.map(
            |cost| crate::engine::skill::action::ActionPayment::ExPoint {
                cost,
                composition: Vec::new(),
            },
        ),
        invocation,
        RootAction::Standalone,
    )
}

pub fn run_round_action(
    battle: BattleAccess<'_>,
    prelude: impl IntoIterator<Item = RuleOp>,
    payment: Option<crate::engine::skill::action::ActionPayment>,
    invocation: crate::engine::skill::action::SkillInvocation,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    run_root_action(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        prelude,
        payment,
        invocation,
        RootAction::Round,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RootAction {
    Standalone,
    Round,
}

impl RootAction {
    fn defender_cleanup(self, immediate_defender_cleanup: bool) -> DefenderCardCleanupOwner {
        if immediate_defender_cleanup {
            DefenderCardCleanupOwner::DefenderAction
        } else if self == Self::Standalone {
            DefenderCardCleanupOwner::DeathAction
        } else {
            DefenderCardCleanupOwner::ScheduledRoundPhase
        }
    }
}

fn run_root_action(
    battle: BattleAccess<'_>,
    prelude: impl IntoIterator<Item = RuleOp>,
    payment: Option<crate::engine::skill::action::ActionPayment>,
    invocation: crate::engine::skill::action::SkillInvocation,
    root_action: RootAction,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let current_pool = pool.runtime_view(managers);
    if attack_has_no_target(
        &invocation,
        catalog,
        &current_pool,
        managers,
        determinism,
        context,
    ) {
        return Ok(DrainResult::default());
    }
    let source_uid = invocation.plan.source_uid;
    managers.buff.clear_triggered_buff_additions();
    let defender_card_action = root_action == RootAction::Round
        && invocation.card_index > 0
        && Side::Defender.is(current_pool.team_type(source_uid));
    let cleanup_owner = root_action
        .defender_cleanup(defender_card_action && managers.fight_version() == FightVersion::V7);
    if defender_card_action {
        managers
            .outgoing_loss_rate
            .begin(source_uid, &managers.buff, &managers.hp);
    }
    let mut frames = Vec::new();
    let root = push_root(
        &mut frames,
        FrameOwner::Skill {
            source_uid: invocation.plan.source_uid,
            skill_id: invocation.plan.skill_id,
            card_index: invocation.card_index,
            target_uid: invocation_frame_target(&invocation, &SkillOpTrigger::Active),
        },
        FrameTrigger::Active,
    );
    let mut queue = prelude
        .into_iter()
        .map(|op| QueuedOp {
            op,
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: Some(root.clone()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        })
        .collect::<VecDeque<_>>();
    let execution = SkillExecution::with_payment(context, payment);
    queue.push_back(QueuedOp {
        op: RuleOp::Skill(invocation),
        trigger: SkillOpTrigger::Active,
        skill_execution: Some(execution),
        frame_path: Some(root.clone()),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    });
    let mut result = drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        cleanup_owner,
    )?;
    append_fight_task_update(&mut result, managers);
    Ok(result)
}

pub(crate) struct ConduitSlot {
    pub(crate) device_index: i32,
    pub(crate) skill_position: i32,
}

pub fn run_conduit_action(
    battle: BattleAccess<'_>,
    source_uid: i64,
    selected_group: i32,
    slot: ConduitSlot,

    skill_id: i32,
    frame_target_uid: Option<i64>,
    cost_modifier: Option<(i32, RuleOp)>,
) -> Result<DrainResult, DrainError> {
    let ConduitSlot {
        device_index,
        skill_position,
    } = slot;
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    if managers.terminal_outcome().is_some_and(|outcome| {
        outcome.winning_team() != managers.entity.team_type(source_uid)
            || catalog.is_attack(skill_id)
    }) {
        return Ok(DrainResult::default());
    }
    if managers.hp.current(source_uid) <= 0 {
        return run_conduit_stop(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            source_uid,
            device_index,
            skill_position,
        );
    }
    let personal_resource_cost = if catalog.is_big_skill(skill_id)
        && crate::engine::manager::ex_point::ExPointKind::from_wire(
            managers.ex_point.kind(source_uid),
        ) == crate::engine::manager::ex_point::ExPointKind::DevicePower
    {
        let current = managers.ex_point.get(source_uid);
        let required = managers.ex_point.maximum(source_uid).ok_or({
            DrainError::Skill(
                crate::engine::runtime::skill::SkillOpError::MissingSourceEntity(source_uid),
            )
        })?;
        if current < required {
            return Err(DrainError::InsufficientUltimateResource {
                owner_uid: source_uid,
                skill_id,
                required,
                current,
            });
        }
        Some(crate::engine::manager::ex_point::ExPointCommand::Spend(
            crate::engine::manager::ex_point::ExPointChange {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                    key: crate::engine::skill::rule::DefinitionKey::new(0, "ConduitUltimateCost"),
                },
                source_uid,
                target_uid: source_uid,
                delta: -required,
                config_effect: 0,
                effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
            },
        ))
    } else {
        None
    };
    let mut frames = Vec::new();
    let root = push_root(
        &mut frames,
        FrameOwner::ConduitAction {
            source_uid,
            selected_group,
            device_index,
            skill_position,
            target_uid: frame_target_uid,
        },
        FrameTrigger::Active,
    );
    let cost_reduction = cost_modifier
        .as_ref()
        .map(|(reduction, _)| *reduction)
        .unwrap_or_default();
    let skill_frame = Rc::new(RefCell::new(None));
    let mut queue = VecDeque::from([
        QueuedOp {
            op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Conduit(
                crate::engine::manager::conduit::ConduitCommand::SetRunning {
                    source_uid,
                    running: true,
                },
            )),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: Some(root.clone()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        },
        QueuedOp {
            op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Conduit(
                crate::engine::manager::conduit::ConduitCommand::BeginSkill {
                    source_uid,
                    skill_id,
                    cost_reduction,
                },
            )),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: Some(root.clone()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        },
    ]);
    if let Some(cost) = personal_resource_cost {
        queue.push_back(QueuedOp {
            op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::ExPoint(
                cost,
            )),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: Some(root.clone()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        });
    }
    if let Some((_, consume)) = cost_modifier {
        queue.push_back(QueuedOp {
            op: consume,
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: Some(root.clone()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        });
    }
    let slot = ConduitAimSlot {
        source_uid,
        device_index,
        skill_position,
    };
    managers.buff.clear_triggered_buff_additions();
    let mut execution = SkillExecution::new(context);
    execution.conduit_aim = determinism.take_conduit_aim(slot, Some(skill_id));
    queue.extend([
        QueuedOp {
            op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Conduit(
                crate::engine::manager::conduit::ConduitCommand::CommitSkillCost {
                    source_uid,
                    skill_id,
                },
            )),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: Some(root.clone()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        },
        QueuedOp {
            op: RuleOp::Skill(crate::engine::skill::action::SkillInvocation {
                plan: crate::engine::skill::action::SkillRequest {
                    source_uid,
                    skill_id,
                },
                mode: crate::engine::skill::action::SkillExecutionMode::Device,
                ..crate::engine::skill::action::SkillInvocation::from(
                    crate::engine::skill::action::SkillRequest {
                        source_uid,
                        skill_id,
                    },
                )
            }),
            trigger: SkillOpTrigger::Active,
            skill_execution: Some(execution),
            frame_path: None,
            parent_path: Some(root.clone()),
            frame_group: Some(skill_frame.clone()),
            independent_parent_group: None,
            frame_owner: Some(FrameOwner::ConduitSkill {
                source_uid,
                skill_id,
                device_index,
                target_uid: frame_target_uid,
            }),
            subscriber: None,
            caster_frame: None,
        },
        QueuedOp {
            op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Conduit(
                crate::engine::manager::conduit::ConduitCommand::CompleteActivation {
                    source_uid,
                    skill_id,
                },
            )),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: None,
            parent_path: Some(root.clone()),
            frame_group: Some(skill_frame.clone()),
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        },
    ]);
    let mut result = drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::ScheduledRoundPhase,
    )?;
    let frame_path = skill_frame
        .borrow()
        .clone()
        .ok_or(DrainError::MissingActiveSkillContext)?;
    let mut completion = VecDeque::from([QueuedOp {
        op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Conduit(
            crate::engine::manager::conduit::ConduitCommand::FinishSkill {
                source_uid,
                skill_id,
            },
        )),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(frame_path),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);
    let mut completed = drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut completion,
        std::mem::take(&mut result.frames),
        DefenderCardCleanupOwner::ScheduledRoundPhase,
    )?;
    result.outcomes.append(&mut completed.outcomes);
    result.events.append(&mut completed.events);
    result.frames = completed.frames;
    let mut cycles = crate::engine::runtime::schedule::run_cycles(
        managers,
        pool,
        catalog,
        determinism,
        context,
    )?;
    for frame in cycles.frames.drain(..) {
        push_frame_child(&mut result.frames, &root, frame);
    }
    result.outcomes.append(&mut cycles.outcomes);
    result.events.append(&mut cycles.events);
    append_fight_task_update(&mut result, managers);
    Ok(result)
}

pub fn run_conduit_stop(
    battle: BattleAccess<'_>,
    source_uid: i64,
    device_index: i32,
    skill_position: i32,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let slot = ConduitAimSlot {
        source_uid,
        device_index,
        skill_position,
    };
    let _ = determinism.take_conduit_aim(slot, None);
    let mut frames = Vec::new();
    let root = push_root(
        &mut frames,
        FrameOwner::ConduitStopped {
            source_uid,
            device_index,
            skill_position,
        },
        FrameTrigger::Active,
    );
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Conduit(
            crate::engine::manager::conduit::ConduitCommand::SetRunning {
                source_uid,
                running: false,
            },
        )),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(root),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);
    drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
}
