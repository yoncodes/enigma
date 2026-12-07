use crate::engine::{
    event::payload::BattleEvent,
    fight::versions::FightVersion,
    skill::{
        action::SkillStart,
        behavior::BehaviorOpContext,
        condition::registry::OWNER_DEATH_EVENT_KEY,
        effect::SkillEffectSlot,
        rule::output::RuleOp,
        target::{request::SOURCE_TARGET_CODE, targets_enemy},
    },
};

use super::direct;

pub(super) fn cast(
    context: &BehaviorOpContext<'_>,
    slot: &SkillEffectSlot,
    skill_id: i32,
    target: i64,
) -> Option<RuleOp> {
    let [condition] = slot.conditions.as_slice() else {
        return None;
    };
    if context.managers.fight_version() != FightVersion::V7
        || !OWNER_DEATH_EVENT_KEY.matches(condition.opcode, &condition.type_name)
        || !matches!(context.event, Some(BattleEvent::EntityDied(event)) if event.target_uid == context.source_uid)
        || slot.target_from_condition
        || slot.condition_target.code != SOURCE_TARGET_CODE
        || !slot.condition_target.raw.is_empty()
        || targets_enemy(slot.target.code) != Some(true)
    {
        return None;
    }
    let mut counter = direct::invocation(context, skill_id, target);
    counter.start = SkillStart::Immediate;
    Some(RuleOp::Skill(counter))
}
