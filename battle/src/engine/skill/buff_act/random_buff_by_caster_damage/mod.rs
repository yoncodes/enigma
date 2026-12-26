use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant, BuffMarkerResult},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{
            command_origin,
            registry::{BuffActKind, ParsedBuffAct},
            subscriber_is_kind,
        },
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
    },
};

pub fn parse(raw_args: &[String]) -> Option<Vec<i32>> {
    let [buff_ids_raw, amounts_raw] = raw_args else {
        return None;
    };
    let buff_ids = buff_ids_raw
        .split(',')
        .map(|entry| entry.trim().parse::<i32>().ok().filter(|value| *value > 0))
        .collect::<Option<Vec<_>>>()?;
    let amounts = amounts_raw
        .split(',')
        .map(|entry| entry.trim().parse::<i32>().ok().filter(|value| *value > 0))
        .collect::<Option<Vec<_>>>()?;
    if buff_ids.is_empty() || buff_ids.len() != amounts.len() {
        return None;
    }
    let mut parsed = Vec::with_capacity(buff_ids.len() * 2);
    for (buff_id, amount) in buff_ids.into_iter().zip(amounts) {
        parsed.push(buff_id);
        parsed.push(amount);
    }
    Some(parsed)
}

pub fn supports(args: &[i32]) -> bool {
    !args.is_empty()
        && args.len().is_multiple_of(2)
        && args.chunks_exact(2).all(|pair| pair[0] > 0 && pair[1] > 0)
}

pub fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    if feature.is_malformed() || !supports(&feature.args) {
        return RuleReferences::default();
    }
    let mut refs = RuleReferences::default();
    for pair in feature.args.chunks_exact(2) {
        refs.buffs.push(pair[0]);
    }
    refs
}

pub fn rule_ops(
    managers: &BattleManagers,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !subscriber_is_kind(subscriber, BuffActKind::RandomBuffByCasterDamage) {
        return None;
    }
    let BattleEvent::Hit(hit) = event else {
        return None;
    };
    if !supports(&subscriber.args) {
        return None;
    }
    if hit.target_uid != subscriber.owner_uid
        || hit.source_uid != subscriber.source_uid
        || managers.hp.current(subscriber.owner_uid) <= 0
    {
        return Some(Vec::new());
    }
    trigger_once(determinism, subscriber)
}

pub(crate) fn trigger_once(
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Option<Vec<RuleOp>> {
    if !subscriber_is_kind(subscriber, BuffActKind::RandomBuffByCasterDamage)
        || !supports(&subscriber.args)
    {
        return None;
    }
    let candidate_ids: Vec<i32> = subscriber
        .args
        .chunks_exact(2)
        .map(|pair| pair[0])
        .collect();
    let index = determinism
        .take_random_buff(&candidate_ids)
        .and_then(|picked| candidate_ids.iter().position(|id| *id == picked))
        .or_else(|| determinism.lua_random_index(candidate_ids.len()))?;
    let buff_id = subscriber.args[index * 2];
    let amount = subscriber.args[index * 2 + 1];
    let origin = command_origin(subscriber)?;
    Some(vec![
        RuleOp::BuffFeatureMarker(BuffMarkerResult::new(
            subscriber.owner_uid,
            EffectType::None as i32,
            subscriber.buff_id,
            subscriber.key.definition.opcode,
        )),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: subscriber.source_uid,
            target_uid: subscriber.owner_uid,
            buff_id,
            amount: Some(amount),
            occurrences: 1,
            child_uid_reservations: 0,
        }))),
    ])
}

#[cfg(test)]
mod tests;
