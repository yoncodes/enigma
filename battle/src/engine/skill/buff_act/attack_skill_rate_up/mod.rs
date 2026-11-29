use crate::engine::{
    manager::BattleManagers,
    skill::action::{SkillExecutionMode, SkillInvocation, SkillRateModifier},
};

use super::registry::BuffActKind;

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [rank_one, rank_two, rank_three, ..]
        if [rank_one, rank_two, rank_three].iter().all(|rate| **rate >= 0))
}

pub fn rate_modifiers(
    managers: &BattleManagers,
    invocation: &SkillInvocation,
    is_big_skill: bool,
    main_target_uid: i64,
    judged_rank: Option<i32>,
) -> Vec<SkillRateModifier> {
    let eligible_cast = invocation.converted_incantation
        || matches!(
            invocation.mode,
            SkillExecutionMode::Active | SkillExecutionMode::DirectBig
        );
    if main_target_uid == 0 || !eligible_cast {
        return Vec::new();
    }
    let source_uid = invocation.plan.source_uid;
    let skill_id = invocation.plan.skill_id;
    let features = managers.buff.active_features(&managers.hp);
    let owned = |kind| {
        features
            .iter()
            .filter(move |feature| feature.owner_uid == source_uid && super::is_kind(feature, kind))
    };
    let rank = match judged_rank {
        Some(rank @ 1..=3) => rank,
        _ if is_big_skill => match super::ultimate_rank::from_features(&features, source_uid) {
            Some(rank) => rank,
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    owned(BuffActKind::AttackSkillRateUp)
        .filter(|feature| {
            !feature
                .values
                .get(4..)
                .is_some_and(|excluded| excluded.contains(&skill_id))
        })
        .filter_map(|feature| {
            let rate = *feature.values.get(rank as usize)?;
            if rate <= 0 {
                return None;
            }
            Some(SkillRateModifier::fixed(
                main_target_uid,
                feature.act_id()?,
                rate,
                true,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
