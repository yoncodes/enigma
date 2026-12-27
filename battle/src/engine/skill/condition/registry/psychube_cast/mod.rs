use crate::engine::{
    entity::passive::PassiveSourceKind,
    event::subscription::ReactionTiming,
    skill::{
        behavior::classify::BehaviorKind,
        condition::{ParsedConditionKind, buff::BuffConditionMode},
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
    if matches!(
        tags.as_slice(),
        [tag] if *tag == SkillEffectTag::Buff as i32 || *tag == SkillEffectTag::Debuff as i32
    ) || grants_single_target_attack_buff(slot, tags)
    {
        ReactionTiming::AfterHitSkills
    } else if tags.as_slice() == [SkillEffectTag::Channel as i32] && grants_self_buff(slot) {
        ReactionTiming::Immediate
    } else {
        ReactionTiming::AfterSkill
    }
}

fn grants_single_target_attack_buff(slot: &SkillEffectSlot, tags: &[i32]) -> bool {
    const SINGLE_TARGET_SKILL_TYPE: i32 = 1;
    const CAST_SKILL_TYPE: DefinitionKey = DefinitionKey::new(500210, "SkillType");
    const CAST_BUFF_PRESENT: DefinitionKey = DefinitionKey::new(19210, "HasBuffId");
    tags == [
        SkillEffectTag::RealityDamage as i32,
        SkillEffectTag::MentalDamage as i32,
    ] && grants_self_buff(slot)
        && slot.conditions.iter().any(|condition| {
            CAST_SKILL_TYPE.matches(condition.opcode, &condition.type_name)
                && matches!(
                    condition.kind,
                    ParsedConditionKind::ActiveSkillType(SINGLE_TARGET_SKILL_TYPE)
                )
        })
        && slot.conditions.iter().any(|condition| {
            CAST_BUFF_PRESENT.matches(condition.opcode, &condition.type_name)
                && matches!(
                    condition.kind,
                    ParsedConditionKind::BuffId {
                        mode: BuffConditionMode::Present,
                        ..
                    }
                )
        })
}

fn grants_self_buff(slot: &SkillEffectSlot) -> bool {
    slot.behavior.spec.kind == BehaviorKind::AddBuff
        && slot.condition_target.code == SOURCE_TARGET_CODE
        && slot.target.code == SOURCE_TARGET_CODE
        && !slot.target_from_condition
}

#[cfg(test)]
mod tests;
