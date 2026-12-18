use std::collections::HashSet;

use crate::engine::manager::{BattleManagers, buff::ActiveBuffFeature};

use super::{feature_kind, registry::BuffActKind};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [amount] if *amount != 0)
}

pub(crate) fn team_bonus(managers: &BattleManagers, team_type: i32) -> i32 {
    let mut limited = HashSet::new();
    managers
        .buff
        .active_features(&managers.hp)
        .iter()
        .filter(|feature| feature.team_type == team_type)
        .filter_map(|feature| {
            let (kind, amount) = contribution(feature)?;
            if kind == BuffActKind::BuffAddActLimit {
                return limited.insert(amount).then_some(amount);
            }
            Some(amount)
        })
        .sum()
}

fn contribution(feature: &ActiveBuffFeature) -> Option<(BuffActKind, i32)> {
    let [_, amount] = feature.values.as_slice() else {
        return None;
    };
    match feature_kind(feature)? {
        kind @ (BuffActKind::BuffAddAct | BuffActKind::BuffAddActLimit) if feature.owner_alive => {
            Some((kind, amount * feature.amount))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
