use crate::engine::{
    entity::passive::PassiveSourceKind,
    event::subscription::ReactionTiming,
    skill::{
        behavior::classify::BehaviorKind,
        condition::ParsedConditionKind,
        effect::{SkillEffectSlot, catalog::SkillEffectTag},
        rule::DefinitionKey,
        target::request::SOURCE_TARGET_CODE,
    },
};

pub(super) fn resolve(
    source: PassiveSourceKind,
    slot: Option<&SkillEffectSlot>,
    key: DefinitionKey,
) -> ReactionTiming {
    let Some(slot) = slot.filter(|_| source == PassiveSourceKind::Psychube) else {
        return ReactionTiming::AfterSkill;
    };
    let mut conditions = slot
        .conditions
        .iter()
        .filter(|condition| condition.opcode == key.opcode && condition.type_name == key.type_name);
    let Some(ParsedConditionKind::ActiveSkillEffectTag(tags)) =
        conditions.next().map(|condition| &condition.kind)
    else {
        return ReactionTiming::AfterSkill;
    };
    if conditions.next().is_some() {
        return ReactionTiming::AfterSkill;
    }
    if tags.as_slice() == [SkillEffectTag::Buff as i32] {
        ReactionTiming::AfterHitSkills
    } else if tags.as_slice() == [SkillEffectTag::Channel as i32] && grants_self_buff(slot) {
        ReactionTiming::Immediate
    } else {
        ReactionTiming::AfterSkill
    }
}

fn grants_self_buff(slot: &SkillEffectSlot) -> bool {
    slot.behavior.spec.kind == BehaviorKind::AddBuff
        && slot.condition_target.code == SOURCE_TARGET_CODE
        && slot.target.code == SOURCE_TARGET_CODE
        && !slot.target_from_condition
}

#[cfg(test)]
mod tests;
