use crate::engine::manager::{BattleManagers, buff::ActiveBuffFeature};

use super::{
    is_kind,
    registry::{self, BuffActKind},
};

pub(crate) fn for_skill(managers: &BattleManagers, source_uid: i64, skill_id: i32) -> Option<i32> {
    if !managers.catalog().skill_is_big(skill_id) {
        return None;
    }
    let features = managers
        .buff
        .active_features_where(&managers.hp, |opcode, type_name, _| {
            opcode.and_then(|opcode| registry::kind(opcode, type_name))
                == Some(BuffActKind::UseBigSkillLike3Rank)
        });
    from_features(&features, source_uid)
}

pub(super) fn from_features(features: &[ActiveBuffFeature], source_uid: i64) -> Option<i32> {
    features
        .iter()
        .any(|feature| {
            feature.owner_uid == source_uid && is_kind(feature, BuffActKind::UseBigSkillLike3Rank)
        })
        .then_some(3)
}
