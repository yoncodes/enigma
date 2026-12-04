use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    skill::{
        action::SkillTrigger,
        behavior::classify::BehaviorKind,
        condition::ParsedConditionKind,
        effect::{SkillEffectCatalog, SkillEffectSlot},
        rule::DefinitionKey,
        target::request::SOURCE_TARGET_CODE,
    },
};

use super::{
    BehaviorHandler, BehaviorOpContext, ParsedBehavior, RuleOp, RuleReferences,
    direct_no_action_skill,
};

pub(in crate::engine::skill::behavior) struct Handler;

impl BehaviorHandler for Handler {
    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        super::references(behavior)
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        direct_no_action_skill(context, behavior)
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        let assassination_reward = matches!(context.event, Some(BattleEvent::AllyAction(action)) if action.assassinate)
            && context.target_uid == context.source_uid
            && !slot.target_from_condition
            && slot.target.code == SOURCE_TARGET_CODE
            && slot.target.raw.is_empty()
            && matches!(
                slot.conditions.as_slice(),
                [condition] if condition.kind == ParsedConditionKind::Assassinate
                    && condition.raw_args.is_empty()
                    && slot.compiled_subscriptions().is_ok_and(|subscriptions|
                        subscriptions.iter().any(|route|
                            route.event == EventKind::AllyAction
                                && route.definition.matches(condition.opcode, &condition.type_name)))
            );
        let round_end_heal = matches!(
            context.event,
            Some(BattleEvent::Kind(EventKind::RoundEndAfterSettlement))
        ) && context.target_uid == context.source_uid
            && round_end_heal_route(slot);
        let mut ops = Self::emit_ops(context, &slot.behavior)?;
        if let [RuleOp::Skill(child)] = ops.as_mut_slice() {
            if assassination_reward {
                child.trigger = SkillTrigger::AssassinationReward;
            } else if round_end_heal && is_settlement_heal(catalog, child.plan.skill_id) {
                child.trigger = SkillTrigger::RoundEndHeal;
            }
        }
        Some(ops)
    }
}

fn round_end_heal_route(slot: &SkillEffectSlot) -> bool {
    const NO_ACTION: DefinitionKey = DefinitionKey::new(46304, "NoActRound");
    const HAS_BUFF: DefinitionKey = DefinitionKey::new(19304, "HasBuffId");
    matches!(
        slot.conditions.as_slice(),
        [condition] if [NO_ACTION, HAS_BUFF].iter().any(
            |key| key.matches(condition.opcode, &condition.type_name)
        )
    )
}

fn is_settlement_heal(catalog: &SkillEffectCatalog, skill_id: i32) -> bool {
    catalog.damage_rate(skill_id) == 0
        && catalog.get(skill_id).is_some_and(|effect| {
            matches!(
                effect.slots.as_slice(),
                [slot] if slot.behavior.spec.kind == BehaviorKind::HealCantCrit
            )
        })
}
