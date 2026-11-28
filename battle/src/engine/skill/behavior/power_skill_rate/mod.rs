use crate::engine::{
    event::kind::EventKind,
    manager::eureka::{EUREKA_RESOURCE_ID, EurekaChange, EurekaCommand},
    skill::{
        action::{SkillPhase, SkillRateModifier},
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        condition::ParsedConditionKind,
        effect::{ParsedBehavior, SkillEffectSlot},
        rule::output::{BattleCommand, RuleOp},
        target::request::SOURCE_TARGET_CODE,
    },
};
use sonettobuf::effect_type_enum::EffectType;

const AT_LEAST: i32 = 1;
const FULL_CRIT_CONVERSION: i32 = 1_000;

pub(super) struct Handler;

fn cost_and_rate(behavior: &ParsedBehavior) -> Option<(i32, i32)> {
    if behavior.raw_arity != 2 {
        return None;
    }
    let (cost, rate) = (behavior.arg(0)?, behavior.arg(1)?);
    (cost > 0 && rate > 0).then_some((cost, rate))
}

pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    cost_and_rate(behavior).is_some()
}

impl BehaviorHandler for Handler {
    fn supports_slot(slot: &SkillEffectSlot) -> bool {
        let Some((cost, _)) = cost_and_rate(&slot.behavior) else {
            return false;
        };
        let [condition] = slot.conditions.as_slice() else {
            return false;
        };

        [&slot.target, &slot.condition_target]
            .into_iter()
            .all(|target| target.code == SOURCE_TARGET_CODE && target.raw.is_empty())
            && !slot.target_from_condition
            && matches!(
                condition.kind,
                ParsedConditionKind::PowerCompare {
                    compare_code: AT_LEAST,
                    power_id: EUREKA_RESOURCE_ID,
                    threshold,
                } if threshold == cost
            )
            && slot.compiled_subscriptions().is_ok_and(|subscriptions| {
                matches!(subscriptions.as_slice(), [key]
                    if key.event == EventKind::SkillEffectStarted
                        && key.phase == Some(SkillPhase::Immediate)
                )
            })
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let (cost, rate) = cost_and_rate(behavior)?;
        let source_uid = context.source_uid;
        if context
            .managers
            .eureka
            .get(source_uid, EUREKA_RESOURCE_ID)
            .current
            < cost
        {
            return Some(Vec::new());
        }

        let origin = super::command_origin(behavior)?;
        context
            .modifiers
            .rates
            .push(SkillRateModifier::fixed(0, origin.key.opcode, rate, true));
        context.modifiers.excess_crit_conversion_rate = context
            .modifiers
            .excess_crit_conversion_rate
            .saturating_add(FULL_CRIT_CONVERSION);
        Some(vec![RuleOp::Command(BattleCommand::Eureka(
            EurekaCommand::Change(EurekaChange {
                origin,
                source_uid,
                target_uid: source_uid,
                power_id: EUREKA_RESOURCE_ID,
                delta: -cost,
                effect_type: EffectType::Powerchange as i32,
            }),
        ))])
    }
}

#[cfg(test)]
mod tests;
