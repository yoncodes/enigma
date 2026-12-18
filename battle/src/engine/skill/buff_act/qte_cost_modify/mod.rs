use crate::engine::{
    manager::{BattleManagers, buff::CommandOrigin},
    skill::buff_act::registry::BuffActKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeCastBuff {
    pub buff_uid: i64,
    pub buff_id: i32,
    pub origin: CommandOrigin,
}

pub fn free_cast_buff(managers: &BattleManagers, owner_uid: i64) -> Option<FreeCastBuff> {
    for feature in managers.buff.active_features(&managers.hp) {
        if feature.owner_uid != owner_uid
            || !feature.owner_alive
            || !super::is_kind(&feature, BuffActKind::QteCostModify)
        {
            continue;
        }
        if feature.values.get(1).copied() != Some(0) {
            continue;
        }
        let Some(origin) = super::feature_command_origin(&feature) else {
            continue;
        };
        return Some(FreeCastBuff {
            buff_uid: feature.buff_uid,
            buff_id: feature.buff_id,
            origin,
        });
    }
    None
}
