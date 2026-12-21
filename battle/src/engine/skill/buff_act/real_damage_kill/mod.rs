use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    entity::attr::AttrId,
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        buff_act::BuffActRuleOp,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub const EVENT: EventKind = EventKind::TargetAttacked;
const KILL_DAMAGE: i32 = 99_999;

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [_, raw_attr_id, _] if AttrId::from_raw(*raw_attr_id).is_some())
}

pub fn initial_source_attack_threshold(
    source_attack: i32,
    target_max_hp: i32,
    args: &[i32],
) -> Option<i64> {
    let [threshold_permille, raw_attr_id, attr_rate_permille] = args else {
        return None;
    };
    if AttrId::from_raw(*raw_attr_id) != Some(AttrId::Attack) {
        return None;
    }
    let source_cap = scaled_source_threshold(source_attack, *attr_rate_permille);
    if target_max_hp > 0 {
        let hp_threshold = i64::from(target_max_hp) * i64::from(*threshold_permille) / 1000;
        Some(source_cap.min(hp_threshold))
    } else {
        Some(source_cap)
    }
}

pub fn scoped_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    if !super::subscriber_is_kind(subscriber, super::registry::BuffActKind::RealDamageKill)
        || !supports(&subscriber.args)
    {
        return None;
    }
    let BattleEvent::Hit(hit) = event else {
        return None;
    };
    if hit.target_uid != subscriber.owner_uid {
        return Some(Vec::new());
    }
    let Some(amount) = kill_amount(managers, pool, subscriber) else {
        return Some(Vec::new());
    };
    Some(vec![
        BuffActRuleOp::subscriber_from_applier(RuleOp::Command(BattleCommand::Hp(
            HpCommand::Lose(HpLoss {
                origin: super::command_origin(subscriber)?,
                source_uid: subscriber.source_uid,
                target_uid: subscriber.owner_uid,
                amount,
                config_effect: 0,
                hurt: Some(hurt(subscriber, amount)),
            }),
        ))),
        BuffActRuleOp::causing(RuleOp::BuffFeatureMarker(
            crate::engine::manager::buff::BuffMarkerResult::new(
                subscriber.owner_uid,
                EffectType::Realdamagekill as i32,
                KILL_DAMAGE,
                0,
            ),
        )),
    ])
}

fn kill_amount(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
) -> Option<i32> {
    let [threshold_permille, raw_attr_id, attr_rate_permille] = subscriber.args.as_slice() else {
        return None;
    };
    let target = managers.hp.get(subscriber.owner_uid);
    if target.current <= 0 {
        return None;
    }
    let attr_id = AttrId::from_raw(*raw_attr_id)?;
    let source = pool.entity(subscriber.source_uid)?;
    let source_attr = match attr_id {
        AttrId::Attack => {
            let rate = 1000
                + managers.attribute.get(source.uid, AttrId::Attack)
                + managers.buff.attribute_delta(source.uid, AttrId::Attack);
            managers.attribute.base(source.uid, AttrId::Attack) * rate / 1000
        }
        _ => managers.attribute.get(source.uid, attr_id),
    };
    let source_threshold = scaled_source_threshold(source_attr, *attr_rate_permille);
    let below_hp_threshold = target.max > 0
        && (target.current as i64 * 1000) <= target.max as i64 * *threshold_permille as i64;
    (below_hp_threshold && i64::from(target.current) <= source_threshold)
        .then_some(KILL_DAMAGE.max(target.current))
}

fn scaled_source_threshold(source_attr: i32, attr_rate_permille: i32) -> i64 {
    i64::from(source_attr) * i64::from(attr_rate_permille) / 1000
}

fn hurt(subscriber: &BuffActSubscriber, display_amount: i32) -> HurtInfoData {
    HurtInfoData {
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
        display_amount: Some(display_amount),
    }
}

#[cfg(test)]
mod tests;
