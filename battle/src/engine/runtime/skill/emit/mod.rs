use std::num::NonZeroI32;

use crate::engine::{
    manager::BattleManagers,
    runtime::record::FrameOwner,
    skill::{
        action::{
            AttackAfflatus, SkillActionEvent, SkillExecutionMode, SkillInvocation, SkillLifecycle,
            SkillPhase, SkillTarget,
        },
        behavior::registry::OutputOwner,
        condition::registry::ConsequencePolicy,
        effect::SkillEffectCatalog,
        rule::output::RuleOp,
        target::TargetPool,
    },
};

use super::SkillExecution;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::engine::runtime) struct FiredRule {
    pub(in crate::engine::runtime) slot_index: usize,
    pub(in crate::engine::runtime) condition_key: crate::engine::skill::rule::DefinitionKey,
    pub(in crate::engine::runtime) count: i32,
}

pub(in crate::engine::runtime) struct SkillEmission {
    pub(in crate::engine::runtime) ops: Vec<SkillEmissionOp>,
    pub(in crate::engine::runtime) fired_rules: Vec<FiredRule>,
    pub(in crate::engine::runtime) continuation: Option<SkillInvocation>,
    pub(in crate::engine::runtime) target_uid: Option<i64>,
}

pub(in crate::engine::runtime) type SharedFrameGroup =
    std::rc::Rc<std::cell::RefCell<Option<crate::engine::runtime::record::FramePath>>>;

pub(in crate::engine::runtime) struct SkillEmissionOp {
    pub(in crate::engine::runtime) op: RuleOp,
    pub(in crate::engine::runtime) owner: OutputOwner,
    pub(in crate::engine::runtime) consequence: ConsequencePolicy,
    pub(in crate::engine::runtime) frame_owner: Option<FrameOwner>,
    pub(in crate::engine::runtime) frame_group: Option<SharedFrameGroup>,
}

pub(super) fn phase_completed(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    pool: &TargetPool,
    execution: &SkillExecution,
    phase: SkillPhase,
) -> SkillEmissionOp {
    SkillEmissionOp {
        op: RuleOp::SkillLifecycle(SkillLifecycle::PhaseCompleted(action_event(
            invocation, managers, catalog, pool, execution, phase,
        ))),
        owner: OutputOwner::Skill,
        consequence: ConsequencePolicy::Default,
        frame_owner: None,
        frame_group: None,
    }
}

pub(super) fn effect_started(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    pool: &TargetPool,
    execution: &SkillExecution,
    hand_settlement: Option<crate::engine::skill::rule::CommandOrigin>,
) -> SkillEmissionOp {
    SkillEmissionOp {
        op: RuleOp::Publish(
            crate::engine::event::payload::BattleEvent::SkillEffectStarted(
                crate::engine::event::payload::SkillEffectStartedEvent {
                    action: Box::new(action_event(
                        invocation,
                        managers,
                        catalog,
                        pool,
                        execution,
                        SkillPhase::Immediate,
                    )),
                    hand_settlement,
                },
            ),
        ),
        owner: OutputOwner::Skill,
        consequence: ConsequencePolicy::Default,
        frame_owner: None,
        frame_group: None,
    }
}

pub(super) fn effects_prepared(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    pool: &TargetPool,
    execution: &SkillExecution,
) -> SkillEmissionOp {
    SkillEmissionOp {
        op: RuleOp::Publish(
            crate::engine::event::payload::BattleEvent::SkillEffectsPrepared(Box::new(
                action_event(
                    invocation,
                    managers,
                    catalog,
                    pool,
                    execution,
                    SkillPhase::Immediate,
                ),
            )),
        ),
        owner: OutputOwner::Skill,
        consequence: ConsequencePolicy::Default,
        frame_owner: None,
        frame_group: None,
    }
}

fn conduit_group_slot(
    managers: &BattleManagers,
    source_uid: i64,
    skill_id: i32,
    mode: SkillExecutionMode,
) -> Option<i32> {
    use crate::engine::manager::conduit::ConduitSkillGroup;

    if mode != SkillExecutionMode::Device {
        return None;
    }
    Some(
        match managers
            .conduit
            .configured_skill_group(source_uid, skill_id)?
        {
            ConduitSkillGroup::Primary => 1,
            ConduitSkillGroup::Secondary => 2,
            ConduitSkillGroup::Unique => 3,
        },
    )
}

fn conduit_action_slot(invocation: &SkillInvocation, managers: &BattleManagers) -> Option<i32> {
    conduit_group_slot(
        managers,
        invocation.plan.source_uid,
        invocation.plan.skill_id,
        invocation.mode,
    )
}

pub(crate) fn active_skill_slot(
    managers: &BattleManagers,
    pool: &TargetPool,
    source_uid: i64,
    skill_id: i32,
    mode: SkillExecutionMode,
) -> i32 {
    conduit_group_slot(managers, source_uid, skill_id, mode)
        .unwrap_or_else(|| pool.skill_slot(managers, source_uid, skill_id))
}

fn action_slot(invocation: &SkillInvocation, managers: &BattleManagers, pool: &TargetPool) -> i32 {
    active_skill_slot(
        managers,
        pool,
        invocation.plan.source_uid,
        invocation.plan.skill_id,
        invocation.mode,
    )
}

fn action_event(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    pool: &TargetPool,
    execution: &SkillExecution,
    phase: SkillPhase,
) -> SkillActionEvent {
    SkillActionEvent {
        attack_afflatus: AttackAfflatus {
            primary: execution.modifiers.attack_career.and_then(NonZeroI32::new),
            additional: execution
                .modifiers
                .additional_attack_career
                .and_then(NonZeroI32::new),
        },
        trigger: invocation.trigger,
        source_uid: invocation.plan.source_uid,
        card_index: invocation.card_index,
        skill_id: invocation.plan.skill_id,
        target_uid: match invocation.target {
            SkillTarget::Explicit(selected)
                if invocation.frame_target == Some(selected)
                    || !execution.configured_target_replaces(
                        invocation.target,
                        invocation.plan.source_uid,
                        pool,
                    ) =>
            {
                selected
            }
            _ => execution
                .primary_target_uid
                .or_else(|| execution.configured_targets.as_ref()?.first().copied())
                .unwrap_or(execution.context.runtime_target_uid),
        },
        target_uids: execution.affected_targets.clone(),
        attacked_target_uids: execution.attacked_targets.clone(),
        phase,
        skill_slot: action_slot(invocation, managers, pool),
        is_attack: catalog.is_attack(invocation.plan.skill_id),
        rank: managers.catalog().skill_rank(invocation.plan.skill_id),
        skill_type: execution.context.damage_target_count_kind,
        effect_tag: catalog.effect_tag(invocation.plan.skill_id),
        assassinate: execution.context.active_skill_assassinate,
        ignore_riposte: execution.modifiers.ignore_riposte,
        damage_amount: execution.context.action_damage_amount,
        kill_count: execution.context.action_kill_count,
        crit_count: execution.context.action_crit_count,
        guard_break_count: execution.context.action_guard_break_count,
        additional_moxie: execution.context.additional_moxie,
        extra_skill_kind: execution.context.extra_skill_kind,
        mode: invocation.mode,
        teammate_injury_count: execution.teammate_injury_count,
        teammate_injury_count_not_reset: execution.teammate_injury_count,
        team_injury_count_round: execution.team_injury_count_round,
        card_enchants: invocation.card_enchants.clone(),
        buff_additions: execution.buff_additions.as_slice().into(),
    }
}

mod dispatch;
mod payment;
mod trace;

#[cfg(test)]
pub(super) use dispatch::action_mode;
pub(in crate::engine::runtime) use dispatch::emit_ops;
