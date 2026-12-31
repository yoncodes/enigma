use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{DamageFormulaInput, calculate_genesis, modifiers},
    entity::attr::AttrId,
    event::payload::{BattleEvent, HitEvent},
    manager::{
        BattleManagers,
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub(super) fn accepts_defeating_hit(hit: &HitEvent) -> bool {
    hit.damage_from == HurtDamageFromType::Skill
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    let target_uid = if let BattleEvent::Hit(hit) = event {
        if !accepts_defeating_hit(hit) {
            return Some(Vec::new());
        }
        hit.target_uid
    } else if let BattleEvent::AttackAvoided { target_uid, .. } = event {
        *target_uid
    } else {
        return None;
    };
    let [mode, raw_attr, permille] = subscriber.args.as_slice() else {
        return None;
    };
    // "When being attacked": direct skill attacks (including dodged attacks) trigger DotNoLimit,
    // not Additional damage, SkillEffect Genesis damage, or Buff DoTs.
    if target_uid != subscriber.owner_uid {
        return Some(Vec::new());
    }
    let marker = super::BuffActRuleOp::subscriber_from_applier(RuleOp::BuffFeatureMarker(
        crate::engine::manager::buff::BuffMarkerResult::new(
            subscriber.owner_uid,
            EffectType::Dot as i32,
            subscriber.buff_id,
            subscriber.key.definition.opcode,
        ),
    ));
    let attr_uid = match mode {
        0 => subscriber.source_uid,
        1 => subscriber.owner_uid,
        _ => return None,
    };
    let attr_id = AttrId::from_raw(*raw_attr)?;
    if !subscriber.owner_alive {
        return Some(vec![marker]);
    }
    let attr_uid = if attr_uid == 0 {
        subscriber.owner_uid
    } else {
        attr_uid
    };
    let amount = calculate_genesis(DamageFormulaInput::genesis(
        managers.origin_attribute(attr_uid, attr_id),
        (*permille).max(0),
        modifiers::genesis_multiplier(
            managers,
            subscriber.source_uid,
            subscriber.owner_uid,
            modifiers::GenesisSource::Direct,
        ),
    ))
    .amount;
    if amount <= 0 {
        return Some(vec![marker]);
    }
    Some(vec![
        marker,
        super::BuffActRuleOp::subscriber_from_applier(RuleOp::Command(BattleCommand::Hp(
            HpCommand::Damage(HpDamage {
                origin: super::command_origin(subscriber)?,
                source_uid: subscriber.source_uid,
                target_uid: subscriber.owner_uid,
                amount,
                config_effect: 0,
                effect_kind: DamageEffectKind::Genesis,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: HurtInfoData {
                    from_uid: subscriber.source_uid,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 0,
                    damage_from: HurtDamageFromType::Buff,
                    buff_act_id: subscriber.key.definition.opcode,
                    buff_uid: subscriber.buff_uid,
                    hurt_effect_type: EffectType::Origindamage as i32,
                    display_amount: Some(amount),
                },
                leech: None,
            }),
        ))),
    ])
}

#[cfg(test)]
mod tests;
