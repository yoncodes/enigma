use crate::engine::{
    entity::attr::AttrId,
    manager::{
        buff::{ActiveBuffFeature, BuffManager},
        hp::HpManager,
    },
};

use super::registry::BuffActKind;

pub(super) fn supports(args: &[i32]) -> bool {
    matches!(args, [attr, value]
        if AttrId::from_raw(*attr) == Some(AttrId::ExtraDmg) && *value > 0)
}

pub(crate) fn team_delta(
    buffs: &BuffManager,
    hp: &HpManager,
    features: &[ActiveBuffFeature],
    uid: i64,
    attr: AttrId,
) -> i32 {
    if attr != AttrId::ExtraDmg || hp.current(uid) <= 0 {
        return 0;
    }
    let Some(team) = buffs.team_type(uid) else {
        return 0;
    };
    features
        .iter()
        .filter(|feature| {
            feature.owner_alive
                && feature.team_type == team
                && super::is_kind(feature, BuffActKind::AttrAsHalo)
        })
        .filter_map(|feature| {
            let [_, _, value] = feature.values.as_slice() else {
                return None;
            };
            Some(value.saturating_mul(feature.amount))
        })
        .fold(0, i32::saturating_add)
}
