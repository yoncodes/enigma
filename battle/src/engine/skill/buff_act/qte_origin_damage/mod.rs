use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffConsume, BuffMarkerResult, BuffSelector, DepletedBuff},
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        buff_act::registry::BuffActKind,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub fn rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::QteOriginDamage) {
        return None;
    }
    let BattleEvent::Hit(hit) = event else {
        return None;
    };
    if hit.damage_from != HurtDamageFromType::Skill
        || !managers.catalog().is_qte_skill(hit.skill_id)
        || pool.team_type(hit.source_uid) != Some(subscriber.team_type)
        || managers.hp.current(subscriber.owner_uid) <= 0
    {
        return Some(Vec::new());
    }
    let [rate] = subscriber.args.as_slice() else {
        return None;
    };
    if *rate <= 0 {
        return None;
    }
    let damage = ((i64::from(hit.resolved_damage) * i64::from(*rate)) / 1000) as i32;
    if damage <= 0 {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    Some(vec![
        RuleOp::BuffFeatureMarker(BuffMarkerResult::new(
            subscriber.owner_uid,
            EffectType::None as i32,
            subscriber.buff_id,
            subscriber.key.definition.opcode,
        )),
        RuleOp::Command(BattleCommand::Hp(HpCommand::OriginDamage(HpLoss {
            origin,
            source_uid: subscriber.owner_uid,
            target_uid: hit.target_uid,
            amount: damage,
            config_effect: 0,
            hurt: Some(HurtInfoData {
                from_uid: subscriber.owner_uid,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: hit.skill_id,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: subscriber.key.definition.opcode,
                buff_uid: subscriber.buff_uid,
                hurt_effect_type: EffectType::Origindamage as i32,
                display_amount: Some(damage),
            }),
        }))),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
            origin,
            target_uid: subscriber.owner_uid,
            selector: BuffSelector::Uid(subscriber.buff_uid),
            amount: 1,
            depleted: DepletedBuff::Remove,
        }))),
    ])
}
