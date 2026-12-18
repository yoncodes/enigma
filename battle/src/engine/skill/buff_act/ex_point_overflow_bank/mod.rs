use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffBankExPointOverflow, BuffCommand, BuffSetState},
        ex_point::{ExPointChange, ExPointCommand},
    },
    skill::{
        buff_act::BuffActRuleOp,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    let kind = super::registry::BuffActKind::ExPointOverflowBank;
    if !super::subscriber_is_kind(subscriber, kind) {
        return Some(Vec::new());
    }
    let capacity = subscriber
        .args
        .first()?
        .saturating_mul(subscriber.amount.max(1));
    if managers
        .buff
        .buff_act_argument_by_instance(subscriber.owner_uid, kind, 0)
        .any(|(other_uid, other)| {
            other > capacity
                || (other == capacity && other_uid.is_some_and(|uid| uid < subscriber.buff_uid))
        })
    {
        return Some(Vec::new());
    }
    match event {
        BattleEvent::Kind(EventKind::PostActionRefill) => {
            replenishment_rule_ops(managers, subscriber)
        }
        BattleEvent::ExPointOverflow(change) => {
            store_rule_ops(managers, subscriber, change, capacity)
        }
        BattleEvent::ExPointChanged(change) => consume_rule_ops(managers, subscriber, change),
        _ => Some(Vec::new()),
    }
}

fn replenishment_rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
) -> Option<Vec<BuffActRuleOp>> {
    let stored = current(
        &managers
            .buff
            .snapshot(subscriber.owner_uid, subscriber.buff_uid)?,
    );
    if stored <= 0
        || !subscriber.owner_alive
        || managers.ex_point.is_full(subscriber.owner_uid)
        || managers.moxie_gain_blocked(subscriber.owner_uid)
        || managers.buff.has_buff_act_kind(
            subscriber.owner_uid,
            super::registry::BuffActKind::TransferAddExPoint,
        )
    {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    Some(vec![BuffActRuleOp::subscriber(RuleOp::Command(
        BattleCommand::ExPoint(ExPointCommand::Change(ExPointChange {
            origin,
            source_uid: subscriber.owner_uid,
            target_uid: subscriber.owner_uid,
            delta: stored,
            config_effect: 0,
            effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
        })),
    ))])
}

fn store_rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    change: &crate::engine::event::payload::ExPointChangeEvent,
    capacity: i32,
) -> Option<Vec<BuffActRuleOp>> {
    if change.overflow <= 0
        || change.origin == super::command_origin(subscriber)?
        || !change
            .kind
            .can_bank_overflow(change.kind, change.target_uid, subscriber.owner_uid)
    {
        return Some(Vec::new());
    }
    let buff = managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)?;
    if stored_overflow(change.overflow, capacity, current(&buff)) <= 0 {
        return Some(Vec::new());
    }
    Some(vec![BuffActRuleOp::grouped_event(RuleOp::Command(
        BattleCommand::Buff(BuffCommand::BankExPointOverflow(BuffBankExPointOverflow {
            origin: super::command_origin(subscriber)?,
            target_uid: subscriber.owner_uid,
            buff_uid: subscriber.buff_uid,
            overflow: change.overflow,
            capacity,
        })),
    ))])
}

fn consume_rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    change: &crate::engine::event::payload::ExPointChangeEvent,
) -> Option<Vec<BuffActRuleOp>> {
    if change.origin != super::command_origin(subscriber)?
        || change.source_uid != subscriber.owner_uid
        || change.target_uid != subscriber.owner_uid
        || change.applied_delta <= 0
    {
        return Some(Vec::new());
    }
    let buff = managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)?;
    let current = current(&buff);
    let restored = change.applied_delta.min(current);
    if restored <= 0 {
        return Some(Vec::new());
    }
    Some(vec![BuffActRuleOp::causing(RuleOp::Command(
        BattleCommand::Buff(BuffCommand::SetStateSnapshot(BuffSetState {
            ex_info: None,
            origin: super::command_origin(subscriber)?,
            target_uid: subscriber.owner_uid,
            buff_uid: subscriber.buff_uid,
            params: Some(format!(
                "{}#{}",
                subscriber.key.definition.opcode,
                current - restored
            )),
            act_info: None,
        })),
    ))])
}

fn current(buff: &sonettobuf::BuffInfo) -> i32 {
    buff.act_common_params
        .as_deref()
        .and_then(|raw| raw.rsplit('#').next())
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or_default()
}

fn stored_overflow(overflow: i32, capacity: i32, current: i32) -> i32 {
    overflow.min((capacity - current).max(0))
}

pub(crate) fn credit(
    buff: &sonettobuf::BuffInfo,
    act: i32,
    overflow: i32,
    capacity: i32,
) -> Option<String> {
    let current = current(buff);
    let stored = stored_overflow(overflow, capacity, current);
    (stored > 0).then(|| format!("{act}#{}", current + stored))
}

#[cfg(test)]
mod tests;
