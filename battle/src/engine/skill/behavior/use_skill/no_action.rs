use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::ex_point::{ExPointChange, ExPointCommand},
    skill::{
        action::{ActionPayment, SkillExecutionMode, SkillTrigger},
        behavior::{classify::BehaviorKind, registry::DIRECT_USE_SKILL_NO_ACT_KEY},
        cost,
        effect::{SkillEffectCatalog, SkillEffectSlot},
        rule::{CommandOrigin, RuleDomain},
    },
};

use super::{
    BehaviorHandler, BehaviorOpContext, ParsedBehavior, RuleOp, RuleReferences,
    direct_no_action_skill,
};

const DIRECT_USE_SKILL_NO_ACT_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Behavior,
    key: DIRECT_USE_SKILL_NO_ACT_KEY,
};

pub(in crate::engine::skill::behavior) struct Handler;

impl BehaviorHandler for Handler {
    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        super::references(behavior)
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let mut ops = direct_no_action_skill(context, behavior)?;
        if let [RuleOp::Skill(child)] = ops.as_mut_slice() {
            child.mode = SkillExecutionMode::NoAct;
        }
        Some(ops)
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        let round_end_heal = matches!(
            context.event,
            Some(BattleEvent::Kind(EventKind::RoundEndAfterSettlement))
        ) && context.target_uid == context.source_uid
            && round_end_heal_route(slot);
        let payment = ultimate_payment(&context, catalog, slot.behavior.arg(0)?);
        let mut ops = Self::emit_ops(context, &slot.behavior)?;
        if let [RuleOp::Skill(child)] = ops.as_mut_slice() {
            if round_end_heal && is_settlement_heal(catalog, child.plan.skill_id) {
                child.trigger = SkillTrigger::RoundEndHeal;
            }
            child.action_payment = payment;
        }
        Some(ops)
    }
}

fn ultimate_payment(
    context: &BehaviorOpContext<'_>,
    catalog: &SkillEffectCatalog,
    skill_id: i32,
) -> Option<ActionPayment> {
    if !catalog.is_big_skill(skill_id) {
        return None;
    }
    let caster = context.pool.entity(context.source_uid)?;
    let required = cost::moxie(context.managers, caster, skill_id);
    let spent = context
        .managers
        .ex_point
        .get(context.source_uid)
        .max(0)
        .min(required);
    (spent > 0).then(|| ActionPayment::ExPoint {
        cost: ExPointCommand::Spend(ExPointChange {
            origin: DIRECT_USE_SKILL_NO_ACT_ORIGIN,
            source_uid: context.source_uid,
            target_uid: context.source_uid,
            delta: -spent,
            config_effect: 0,
            effect_type: EffectType::Expointchange as i32,
        }),
        composition: Vec::new(),
    })
}

fn round_end_heal_route(slot: &SkillEffectSlot) -> bool {
    use crate::engine::skill::condition::registry::{NO_ACTION_ROUND_KEY, ROUND_END_HAS_BUFF_KEY};
    matches!(
        slot.conditions.as_slice(),
        [condition] if [NO_ACTION_ROUND_KEY, ROUND_END_HAS_BUFF_KEY].iter().any(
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
