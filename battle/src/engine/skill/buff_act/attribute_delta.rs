use super::*;

pub fn attack_attribute_delta(
    feature: &ActiveBuffFeature,
    attr_id: AttrId,
    buffs: &crate::engine::manager::buff::BuffManager,
    hp: &crate::engine::manager::hp::HpManager,
) -> i32 {
    attack_attribute_delta_for_skill(feature, attr_id, buffs, hp, false, false)
}

pub fn attack_attribute_delta_for_skill(
    feature: &ActiveBuffFeature,
    attr_id: AttrId,
    buffs: &crate::engine::manager::buff::BuffManager,
    hp: &crate::engine::manager::hp::HpManager,
    is_big_skill: bool,
    extra_action: bool,
) -> i32 {
    match feature_kind(feature) {
        Some(registry::BuffActKind::AttrOnlyCalDamageAttack) => {
            attr_only_cal_damage_attack::attribute_delta(feature, attr_id)
        }
        Some(registry::BuffActKind::AttrOnlyCalDamageAttackBigSkill) if is_big_skill => {
            attr_only_cal_damage_attack::attribute_delta(feature, attr_id)
        }
        Some(registry::BuffActKind::AttrOnlyCalDamageInExtra) if extra_action => {
            attr_only_cal_damage_attack::attribute_delta(feature, attr_id)
        }
        Some(registry::BuffActKind::FixTempAttrByBuffLayer) if extra_action => {
            fix_temp_attr_by_buff_layer::attribute_delta(feature, attr_id, buffs)
        }
        Some(registry::BuffActKind::AttrByShield | registry::BuffActKind::AttrWhenHaveShield) => {
            attr_by_shield::attribute_delta(feature, attr_id, hp)
        }
        _ => 0,
    }
}

pub fn incoming_target_attack_attribute_delta(
    managers: &BattleManagers,
    target_uid: i64,
    damage_type: crate::engine::skill::target::EntityDamageType,
    is_big_skill: bool,
    attr_id: AttrId,
) -> i32 {
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| feature.owner_uid == target_uid)
        .map(|feature| {
            attr_only_cal_damage_attack::incoming_attribute_delta(&feature, damage_type, attr_id)
                + attr_only_cal_damage_attack::basic_attacked_attribute_delta(
                    &feature,
                    attr_id,
                    is_big_skill,
                )
        })
        .sum()
}

pub fn incoming_target_attack_attributes(
    managers: &BattleManagers,
    target_uid: i64,
    damage_type: crate::engine::skill::target::EntityDamageType,
    is_big_skill: bool,
) -> Vec<(AttrId, i32)> {
    [AttrId::CriticalResistRate, AttrId::DmgTakenReduction]
        .into_iter()
        .filter_map(|attr_id| {
            let delta = incoming_target_attack_attribute_delta(
                managers,
                target_uid,
                damage_type,
                is_big_skill,
                attr_id,
            );
            (delta != 0).then_some((attr_id, delta))
        })
        .collect()
}

pub fn extra_action_performer_attribute_delta(
    feature: &ActiveBuffFeature,
    attr_id: AttrId,
    attributes: &crate::engine::manager::attribute::AttributeManager,
    buffs: &crate::engine::manager::buff::BuffManager,
    hp: &crate::engine::manager::hp::HpManager,
) -> i32 {
    match feature_kind(feature) {
        Some(registry::BuffActKind::MustCritAndFixTempAttr) => {
            must_crit_and_fix_temp_attr::attribute_delta(feature, attr_id, attributes, buffs, hp)
        }
        Some(registry::BuffActKind::FixTempAttrByBuffLayer) => {
            fix_temp_attr_by_buff_layer::attribute_delta(feature, attr_id, buffs)
        }
        _ => 0,
    }
}

pub fn calculated_attack_attribute_delta_for_skill(
    feature: &ActiveBuffFeature,
    attr_id: AttrId,
    attributes: &crate::engine::manager::attribute::AttributeManager,
    buffs: &crate::engine::manager::buff::BuffManager,
    hp: &crate::engine::manager::hp::HpManager,
    scope: AttackAttributeScope,
) -> i32 {
    let AttackAttributeScope {
        is_big_skill,
        extra_action,
        performs_extra_action,
        source_performs_extra_action,
    } = scope;
    // Gust Force Field bonuses share the field's own "performs an extra action" clause.
    match feature_kind(feature) {
        Some(
            registry::BuffActKind::MustCritAndFixTempAttr
            | registry::BuffActKind::FixTempAttrByBuffLayer,
        ) if performs_extra_action => {
            return extra_action_performer_attribute_delta(feature, attr_id, attributes, buffs, hp);
        }
        Some(registry::BuffActKind::AttrOnlyCalDamageInExtra) => {
            return if source_performs_extra_action {
                attack_attribute_delta_for_skill(feature, attr_id, buffs, hp, is_big_skill, true)
            } else {
                0
            };
        }
        _ => {}
    }
    attack_attribute_delta_for_skill(feature, attr_id, buffs, hp, is_big_skill, extra_action)
}

pub fn dynamic_attribute_delta(
    feature: &ActiveBuffFeature,
    attr_id: AttrId,
    buffs: &crate::engine::manager::buff::BuffManager,
    hp: &crate::engine::manager::hp::HpManager,
    include_trigger_history: bool,
) -> i32 {
    match feature_kind(feature) {
        Some(registry::BuffActKind::AddAttrBySpecialCount) => {
            add_attr_by_special_count::attribute_delta(feature, attr_id, buffs)
        }
        Some(registry::BuffActKind::AttrByHeatScale) => {
            attr_by_heat_scale::attribute_delta(feature, attr_id, buffs)
        }
        Some(registry::BuffActKind::AttrByLostHp) => {
            attr_by_lost_hp::attribute_delta(feature, attr_id, hp)
        }
        Some(registry::BuffActKind::AttrFromEntityNoLayer) => {
            attr_from_entity_no_layer::attribute_delta(feature, attr_id, buffs)
        }
        Some(registry::BuffActKind::FixAttrByTeammateInjuryCountNotReset) => {
            fix_attr_by_teammate_injury_count::attribute_delta(
                feature,
                attr_id,
                buffs,
                include_trigger_history,
            )
        }
        Some(registry::BuffActKind::ModifyAttrByBuffLayer) => {
            modify_attr_by_buff_layer::attribute_delta(feature, attr_id, buffs)
        }
        _ => 0,
    }
}

pub fn target_attack_attribute_delta(
    managers: &BattleManagers,
    target_uid: i64,
    extra_action: bool,
    attr_id: AttrId,
) -> i32 {
    if !extra_action {
        return 0;
    }
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| feature.owner_uid == target_uid)
        .map(|feature| shell::extra_action_attribute_delta(&feature, attr_id))
        .sum()
}

pub fn hp_loss_state_updates(
    managers: &BattleManagers,
    target_uid: i64,
    amount: i32,
    mut resolved: Option<HpLossStateUpdate>,
) -> Option<Vec<HpLossStateUpdate>> {
    if amount <= 0 {
        return Some(resolved.into_iter().collect());
    }
    let mut features = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| feature.owner_uid == target_uid)
        .filter_map(|feature| {
            let handler = registry::find(feature.act_id()?, &feature.act_type)?
                .state
                .hooks
                .hp_loss?;
            Some((feature, handler))
        })
        .collect::<Vec<_>>();
    features.sort_by_key(|(feature, _)| feature.buff_uid);
    let mut updates = Vec::new();
    for (feature, handler) in features {
        if resolved.as_ref().is_some_and(|update| {
            update.marker.buff_uid == feature.buff_uid
                && Some(update.marker.act_id) == feature.act_id()
        }) {
            updates.extend(resolved.take());
        } else {
            updates.extend(handler(managers, &feature, amount)?);
        }
    }
    resolved.is_none().then_some(updates)
}
