use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    manager::{
        BattleManagers,
        entity::RosterLane,
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    skill::buff_act::registry::BuffActKind,
};

pub(crate) fn route(managers: &BattleManagers, command: &mut HpCommand) -> Option<HpCommand> {
    let (HpCommand::Damage(damage) | HpCommand::PreCappedMultiHitDamage(damage)) = command else {
        return None;
    };
    if damage.amount <= 0
        || managers.hp.current(damage.target_uid) <= 0
        || !matches!(
            damage.hurt.damage_from,
            HurtDamageFromType::Skill | HurtDamageFromType::Additional
        )
    {
        return None;
    }
    let team = managers.entity.team_type(damage.target_uid)?;
    let absorber = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid != damage.target_uid
                && feature.owner_alive
                && managers.entity.team_type(feature.owner_uid) == Some(team)
                && managers.entity.roster_lane(feature.owner_uid) == Some(RosterLane::Main)
                && super::is_kind(feature, BuffActKind::AbsorbHurt)
        })
        .find(|feature| {
            super::injury_bank::state(managers, feature.owner_uid)
                .is_some_and(|state| state.current < state.cap)
        })?;
    let [_, rate, ..] = absorber.values.as_slice() else {
        return None;
    };
    if !(1..=1000).contains(rate) {
        return None;
    }
    let absorbed = crate::engine::damage::scale_permille(damage.amount, *rate);
    if absorbed <= 0 {
        return None;
    }
    damage.amount -= absorbed;
    Some(HpCommand::Lose(HpLoss {
        origin: damage.origin,
        source_uid: damage.source_uid,
        target_uid: absorber.owner_uid,
        amount: absorbed,
        config_effect: damage.config_effect,
        hurt: Some(HurtInfoData {
            from_uid: damage.source_uid,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 0,
            skill_id: 0,
            damage_from: HurtDamageFromType::AbsorbHurt,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Damagefromabsorb as i32,
            display_amount: None,
        }),
    }))
}

#[cfg(test)]
mod tests;
