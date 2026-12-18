use crate::engine::{
    entity::attr::AttrId,
    event::payload::BattleEvent,
    skill::{
        action::{SkillPhase, SkillRequest},
        behavior::BehaviorOpContext,
        condition::{ParsedConditionKind, none::NoneMode, registry::SOURCE_OPENING_KEY},
        effect::SkillEffectSlot,
        rule::output::RuleOp,
        target::request::SOURCE_TARGET_CODE,
    },
};

pub(super) fn operation(context: &BehaviorOpContext<'_>, slot: &SkillEffectSlot) -> Option<RuleOp> {
    let Some(BattleEvent::SkillAction(event)) = context.event else {
        return None;
    };
    if event.phase != SkillPhase::SourceOpening
        || event.source_uid != context.source_uid
        || event.source_uid != context.target_uid
        || !is_self_opening(slot)
    {
        return None;
    }
    let [raw_attribute, delta] = slot.behavior.args.as_slice() else {
        return None;
    };
    let attribute = AttrId::from_raw(*raw_attribute)?;
    if *delta == 0
        || !matches!(
            attribute,
            AttrId::Attack
                | AttrId::UltimateMight
                | AttrId::IncantationMight
                | AttrId::IncantationSkillUltMightMultiplier
                | AttrId::UltimateIncantationMightMultiplier
        )
    {
        return None;
    }
    Some(RuleOp::ApplyOpeningMight {
        action: SkillRequest {
            source_uid: event.source_uid,
            skill_id: event.skill_id,
        },
        attribute,
        delta: *delta,
    })
}

fn is_self_opening(slot: &SkillEffectSlot) -> bool {
    let [condition] = slot.conditions.as_slice() else {
        return false;
    };
    SOURCE_OPENING_KEY.matches(condition.opcode, &condition.type_name)
        && matches!(
            condition.kind,
            ParsedConditionKind::None(NoneMode::SkillActionStart)
        )
        && condition.raw_args.is_empty()
        && !slot.target_from_condition
        && slot.condition_target.code == SOURCE_TARGET_CODE
        && slot.condition_target.raw.is_empty()
        && slot.target.code == SOURCE_TARGET_CODE
        && slot.target.raw.is_empty()
}

#[cfg(test)]
mod tests;
