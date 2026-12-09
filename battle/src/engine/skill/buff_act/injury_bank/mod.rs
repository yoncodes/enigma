pub(crate) mod damage;

use crate::engine::{
    damage::{scale_permille, scale_permille_stacks},
    entity::attr::AttrId,
    event::payload::BattleEvent,
    fight::versions::FightVersion,
    manager::{
        BattleManagers,
        buff::{
            ActiveBuffFeature, BuffAccumulateActValue, BuffCommand, BuffRemove, BuffRemoveSelector,
            BuffSetState,
        },
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        buff_act::{self, BuffActRuleOp, registry::BuffActKind},
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InjuryBankState {
    pub current: i32,
    pub cap: i32,
}

pub(crate) fn initial_params(
    act_id: i32,
    args: &[i32],
    max_hp: i32,
    amount: i32,
) -> Option<String> {
    let [raw_attr_id, permille, ..] = args else {
        return None;
    };
    if AttrId::from_raw(*raw_attr_id) != Some(AttrId::Hp) {
        return None;
    }
    let capacity = scale_permille_stacks(max_hp, *permille, amount).max(0);
    Some(format!("{act_id}#0#{capacity}"))
}

#[cfg(test)]
pub fn rule_op(managers: &BattleManagers, subscriber: &BuffActSubscriber) -> Option<RuleOp> {
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::InjuryBank) {
        return None;
    }
    let params = initial_params(
        subscriber.key.definition.opcode,
        &subscriber.args,
        managers.hp.max(subscriber.owner_uid),
        subscriber.amount,
    )?;
    Some(RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(
        BuffSetState {
            ex_info: None,
            origin: buff_act::command_origin(subscriber)?,
            target_uid: subscriber.owner_uid,
            buff_uid: subscriber.buff_uid,
            params: Some(params),
            act_info: None,
        },
    ))))
}

pub fn grant_rule_op(managers: &BattleManagers, feature: &ActiveBuffFeature) -> Option<RuleOp> {
    if !buff_act::is_kind(feature, BuffActKind::InjuryBank) {
        return None;
    }
    let (&act_id, args) = feature.values.split_first()?;
    let params = initial_params(
        act_id,
        args,
        managers.hp.max(feature.owner_uid),
        feature.amount,
    )?;
    Some(RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(
        BuffSetState {
            ex_info: None,
            origin: buff_act::feature_command_origin(feature)?,
            target_uid: feature.owner_uid,
            buff_uid: feature.buff_uid,
            params: Some(params),
            act_info: None,
        },
    ))))
}

pub fn grant_transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    if managers.fight_version() == FightVersion::V7 {
        return Vec::new();
    }
    super::changed_features(managers, event, BuffActKind::InjuryBank)
        .into_iter()
        .filter_map(|(feature, _)| grant_rule_op(managers, &feature).map(|op| (feature, op)))
        .collect()
}

pub fn scoped_rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    let BattleEvent::BuffAdded(change) = event else {
        return Some(Vec::new());
    };
    if managers.fight_version() != FightVersion::V7
        || change.target_uid != subscriber.owner_uid
        || change.buff_uid != subscriber.buff_uid
    {
        return Some(Vec::new());
    }
    let params = managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)?
        .act_common_params?;
    let snapshot = BuffSetState {
        origin: buff_act::command_origin(subscriber)?,
        target_uid: subscriber.owner_uid,
        buff_uid: subscriber.buff_uid,
        ex_info: None,
        params: Some(params),
        act_info: None,
    };
    Some(vec![BuffActRuleOp::grouped_event(RuleOp::Command(
        BattleCommand::Buff(BuffCommand::SetStateSnapshot(snapshot)),
    ))])
}

pub fn logback_rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::InjuryLogback) {
        return None;
    }
    let [settle_permille] = subscriber.args.as_slice() else {
        return None;
    };
    if *settle_permille <= 0 {
        return None;
    }
    let origin = buff_act::command_origin(subscriber)?;
    match event {
        BattleEvent::HpLost {
            target_uid,
            amount,
            buff_uid,
            ..
        } if *target_uid == subscriber.owner_uid
            && *amount > 0
            && *buff_uid != Some(subscriber.buff_uid) =>
        {
            Some(vec![RuleOp::Command(BattleCommand::Buff(
                BuffCommand::AccumulateActValue(BuffAccumulateActValue {
                    origin,
                    target_uid: subscriber.owner_uid,
                    buff_uid: subscriber.buff_uid,
                    act_id: subscriber.key.definition.opcode,
                    delta: *amount,
                }),
            ))])
        }
        BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundEndFinalSettlement) => {
            let recorded = managers
                .buff
                .act_value(subscriber.buff_uid, subscriber.key.definition.opcode);
            let amount = scale_permille(recorded, *settle_permille);
            let mut ops = Vec::with_capacity(2);
            if amount > 0 {
                ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
                    HpLoss {
                        origin,
                        source_uid: subscriber.source_uid,
                        target_uid: subscriber.owner_uid,
                        amount,
                        config_effect: 0,
                        hurt: Some(HurtInfoData {
                            from_uid: subscriber.source_uid,
                            is_crit: false,
                            career_restraint: false,
                            reduce_hp: 0,
                            effect_id: 0,
                            skill_id: 0,
                            damage_from: HurtDamageFromType::Buff,
                            buff_act_id: subscriber.key.definition.opcode,
                            buff_uid: subscriber.buff_uid,
                            hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Origindamage
                                as i32,
                            display_amount: None,
                        }),
                    },
                ))));
            }
            ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(
                BuffRemove {
                    origin,
                    target_uid: subscriber.owner_uid,
                    selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
                },
            ))));
            Some(ops)
        }
        _ => Some(Vec::new()),
    }
}

pub fn state(managers: &BattleManagers, owner_uid: i64) -> Option<InjuryBankState> {
    feature_state(managers, owner_uid).map(|(_, state)| state)
}

pub fn feature_state(
    managers: &BattleManagers,
    owner_uid: i64,
) -> Option<(ActiveBuffFeature, InjuryBankState)> {
    let feature = feature(managers, owner_uid)?;
    let state = read_state(managers, &feature)?;
    Some((feature, state))
}

fn feature(managers: &BattleManagers, uid: i64) -> Option<ActiveBuffFeature> {
    managers
        .buff
        .active_features_where(&managers.hp, |act, name, _| {
            act.and_then(|act| buff_act::registry::kind(act, name)) == Some(BuffActKind::InjuryBank)
        })
        .into_iter()
        .find(|feature| feature.owner_uid == uid)
}

fn read_state(managers: &BattleManagers, feature: &ActiveBuffFeature) -> Option<InjuryBankState> {
    let buff = managers
        .buff
        .snapshot(feature.owner_uid, feature.buff_uid)?;
    parse_state(buff.act_common_params.as_deref())
}

pub fn snapshotted_attribute_delta(
    feature: &ActiveBuffFeature,
    attr_id: AttrId,
    buffs: &crate::engine::manager::buff::BuffManager,
) -> i32 {
    if !buff_act::is_kind(feature, BuffActKind::AttrFixFromInjuryBank) {
        return 0;
    }
    let [act_id, raw_attr_id, ..] = feature.values.as_slice() else {
        return 0;
    };
    if AttrId::from_raw(*raw_attr_id) != Some(attr_id) {
        return 0;
    }
    let Some(raw) = buffs
        .snapshot(feature.owner_uid, feature.buff_uid)
        .and_then(|buff| buff.act_common_params)
    else {
        return 0;
    };
    let mut parts = raw.split('#');
    if parts.next().and_then(|part| part.parse::<i32>().ok()) != Some(*act_id) {
        return 0;
    }
    parts
        .next()
        .and_then(|part| part.parse::<i32>().ok())
        .unwrap_or_default()
}

fn parse_state(raw: Option<&str>) -> Option<InjuryBankState> {
    let mut parts = raw?.split('#');
    (parts.next()?.parse::<i32>().ok()? == 770).then_some(())?;
    let current = parts.next()?.parse().ok()?;
    let cap = parts.next()?.parse().ok()?;
    Some(InjuryBankState { current, cap })
}

#[cfg(test)]
mod tests;
