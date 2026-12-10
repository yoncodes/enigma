use crate::{
    catalog::BattleCatalog,
    engine::{
        event::kind::EventKind,
        skill::{
            action::SkillPhase,
            behavior::classify::BehaviorKind,
            condition::parse::{ConditionCompare, ParsedConditionKind},
            effect::SkillEffectCatalog,
        },
    },
};

pub fn previous_card_repeat_rule(
    catalog: &SkillEffectCatalog,
    skill_id: i32,
) -> Option<(i32, &[i32])> {
    let [slot] = catalog.get(skill_id)?.slots.as_slice() else {
        return None;
    };
    if slot.behavior.spec.kind != BehaviorKind::DirectUseSkillPrev
        || slot.limit != 0
        || slot.round_limit != 0
        || !catalog.issues(skill_id).is_empty()
    {
        return None;
    }
    let [first, second] = slot.conditions.as_slice() else {
        return None;
    };
    let (random, rank) = if matches!(first.kind, ParsedConditionKind::Random { .. }) {
        (first, second)
    } else {
        (second, first)
    };
    let ParsedConditionKind::ActiveSkillRank {
        compare: ConditionCompare::Equal,
        ranks,
    } = &rank.kind
    else {
        return None;
    };
    (matches!(random.kind, ParsedConditionKind::Random { .. })
        && slot.subscriptions().iter().any(|subscription| {
            subscription.definition.opcode == random.opcode
                && subscription.event == EventKind::SkillAction
                && subscription.phase == Some(SkillPhase::AfterHit)
        }))
    .then_some((random.opcode, ranks.as_slice()))
}

pub fn authored_skill_rank(skill_id: i32) -> i32 {
    BattleCatalog::global().skill_rank(skill_id)
}
