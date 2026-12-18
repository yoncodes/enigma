use crate::engine::{entity::attr::AttrId, manager::BattleManagers};

use super::{is_kind, registry::BuffActKind};

pub fn supports(args: &[i32]) -> bool {
    matches!(
        args,
        [raw_attr, permille]
            if AttrId::from_raw(*raw_attr) == Some(AttrId::CriticalRate) && *permille != 0
    )
}

pub fn critical_rate_delta(managers: &BattleManagers, owner_uid: i64) -> i32 {
    let Some(entity) = managers.entity.identity(owner_uid) else {
        return 0;
    };
    let equip_cri = entity
        .equips
        .iter()
        .chain(entity.trial_equip.iter())
        .filter(|equip| equip.equip_id.unwrap_or_default() > 0)
        .map(|equip| {
            crate::engine::entity::stats::equipment_crit_rate(
                managers.catalog().game_data(),
                equip.equip_id.unwrap_or_default(),
                equip.equip_lv.unwrap_or_default(),
                equip.break_lv.unwrap_or_default(),
            )
        })
        .fold(0, i32::saturating_add);
    if equip_cri == 0 {
        return 0;
    }
    managers
        .buff
        .active_features(&managers.hp)
        .iter()
        .filter(|feature| {
            feature.owner_uid == owner_uid && is_kind(feature, BuffActKind::EquipAttr)
        })
        .filter_map(|feature| {
            let [_, raw_attr, permille] = feature.values.as_slice() else {
                return None;
            };
            (AttrId::from_raw(*raw_attr) == Some(AttrId::CriticalRate))
                .then_some(((equip_cri as i64 * *permille as i64) / 1000) as i32)
        })
        .fold(0, i32::saturating_add)
}

#[cfg(test)]
mod tests;
