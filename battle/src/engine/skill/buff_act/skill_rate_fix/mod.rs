use crate::engine::manager::buff::ActiveBuffFeature;

use super::registry::BuffActKind;

const ALL_ATTACKS_MODE: i32 = 1;
const EXTRA_ACTION_MODE: i32 = 3;

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [ALL_ATTACKS_MODE | EXTRA_ACTION_MODE, _])
}

pub fn target_rate_bonus(
    features: &[ActiveBuffFeature],
    target_uid: i64,
    performs_extra_action: bool,
) -> i32 {
    features
        .iter()
        .filter(|feature| {
            feature.owner_uid == target_uid && super::is_kind(feature, BuffActKind::SkillRateFix)
        })
        .filter_map(|feature| {
            let [_, mode, delta] = feature.values.as_slice() else {
                return None;
            };
            let matches_mode = match *mode {
                ALL_ATTACKS_MODE => true,
                EXTRA_ACTION_MODE => performs_extra_action,
                _ => false,
            };
            matches_mode.then(|| delta.saturating_mul(feature.amount.max(1)))
        })
        .fold(0_i32, i32::saturating_add)
}

#[cfg(test)]
mod tests;
