use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    fight::versions::FightVersion,
    manager::ex_point::ExPointChange,
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTrigger},
        behavior::{BehaviorOpContext, command_origin, registry::BehaviorHandler},
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot, delegated_ultimate},
        rule::output::RuleOp,
        target::TargetResolver,
    },
};

pub(in crate::engine::skill::behavior) struct Handler;

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        cast(&context, behavior, context.target_uid)
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        if context.managers.fight_version() == FightVersion::V7
            && context.target.active_skill_mode == SkillExecutionMode::Active
            && context.target.active_card_index > 0
            && context.event.is_none()
            && delegated_ultimate::is_cast_slot(slot)
            && let Some(request) = catalog.delegated_ultimate_target(context.active_skill_id)
            && let Some(child) = context.determinism.take_delegated_caster(
                context.source_uid,
                context.active_skill_id,
                context.target.active_card_index,
            )
            && context
                .pool
                .entity(child.source_uid)
                .is_some_and(|entity| entity.ex_skill == child.skill_id)
            && TargetResolver::tied_highest_moxie(
                request,
                context.source_uid,
                context.target_uid,
                child.source_uid,
                context.pool,
                context.managers,
            )
        {
            return cast(&context, &slot.behavior, child.source_uid);
        }
        Self::emit_ops(context, &slot.behavior)
    }
}

fn cast(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    caster_uid: i64,
) -> Option<Vec<RuleOp>> {
    let caster = context.pool.entity(caster_uid)?;
    let skill_id = caster.ex_skill;
    if skill_id <= 0 {
        return None;
    }
    let refund_cap = crate::engine::skill::cost::moxie(context.managers, caster, skill_id);
    let consumed = context
        .managers
        .ex_point
        .get(caster_uid)
        .max(0)
        .min(refund_cap);
    let origin = command_origin(behavior)?;
    let action = SkillRequest {
        source_uid: caster_uid,
        skill_id,
    };
    let mut ops = Vec::with_capacity(2);
    if consumed > 0 {
        ops.push(RuleOp::PayDelegatedUltimate {
            action,
            cost: ExPointChange {
                origin,
                source_uid: caster_uid,
                target_uid: caster_uid,
                delta: -consumed,
                config_effect: 0,
                effect_type: EffectType::Expointchange as i32,
            },
            refund_cap,
        });
    }
    let mut invocation: SkillInvocation = action.into();
    invocation.mode = SkillExecutionMode::DirectBig;
    invocation.trigger = SkillTrigger::Explicit(context.active_skill_id);
    ops.push(RuleOp::Skill(invocation));
    Some(ops)
}

#[cfg(test)]
mod tests;
