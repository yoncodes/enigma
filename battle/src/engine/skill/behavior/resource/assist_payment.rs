use crate::engine::{
    manager::eureka::PowerType,
    skill::{
        behavior::registry::{self, CHANGE_POWER_KEY},
        condition::{
            ParsedConditionKind,
            none::NoneMode,
            registry::{AFTER_HIT_KEY, SOURCE_OPENING_KEY},
        },
        effect::{SkillEffectCatalog, SkillEffectSlot},
        target::TargetResolver,
    },
};

pub(crate) fn spends_all(catalog: &SkillEffectCatalog, skill_id: i32, capacity: i32) -> bool {
    capacity > 0
        && catalog.get(skill_id).is_some_and(|effect| {
            effect
                .slots
                .iter()
                .any(|slot| is_opening_debit(slot, capacity))
        })
}

fn is_opening_debit(slot: &SkillEffectSlot, capacity: i32) -> bool {
    let [condition] = slot.conditions.as_slice() else {
        return false;
    };
    registry::find(&slot.behavior).is_some_and(|definition| definition.key == CHANGE_POWER_KEY)
        && super::power_args(&slot.behavior.args).is_some_and(|(power, amount)| {
            power == PowerType::AssistBoss.id() && amount <= -capacity
        })
        && slot.compiled_route.is_ok()
        && in_cast_timing(condition)
        && condition.raw_args.is_empty()
        && slot.condition_target == slot.target
        && !slot.target_from_condition
        && TargetResolver::is_assist_boss(&slot.target)
        && slot.limit == 0
        && slot.round_limit == 0
}

// The authored debit lands at its own in-cast timing: opening, or after the hit.
fn in_cast_timing(condition: &crate::engine::skill::condition::ParsedCondition) -> bool {
    (SOURCE_OPENING_KEY.matches(condition.opcode, &condition.type_name)
        && condition.kind == ParsedConditionKind::None(NoneMode::SkillActionStart))
        || (AFTER_HIT_KEY.matches(condition.opcode, &condition.type_name)
            && condition.kind == ParsedConditionKind::None(NoneMode::SkillActionAfterHit))
}
