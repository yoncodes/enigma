use crate::engine::{
    event::payload::BattleEvent,
    manager::buff::{BuffCommand, BuffGrant},
    skill::{
        buff_act::registry::{self, BuffActKind},
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [buff_id, rate] if *buff_id > 0 && *rate > 0)
}

pub fn rule_ops(
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::RadianceSettleCountAddBuff)
        || !supports(&subscriber.args)
    {
        return None;
    }
    let [buff_id, rate] = subscriber.args.as_slice() else {
        return None;
    };
    let BattleEvent::PostSettlement(changes) = event else {
        return Some(Vec::new());
    };
    let Some(catalog) = pool.try_catalog() else {
        return Some(Vec::new());
    };
    let settled = changes
        .iter()
        .filter(|change| {
            change.target_uid == subscriber.owner_uid
                && change.before_amount > change.after_amount
                && catalog
                    .buff_features(change.buff_id)
                    .into_iter()
                    .any(|row| {
                        row.values.first().copied().is_some_and(|act_id| {
                            registry::kind(act_id, &row.act_type) == Some(BuffActKind::Radiance)
                        })
                    })
        })
        .fold(0_i64, |total, change| {
            total + i64::from(change.before_amount - change.after_amount)
        });
    let amount = ((settled * i64::from(*rate)) / 1000) as i32;
    if amount <= 0 {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    Some(vec![RuleOp::Command(BattleCommand::Buff(
        BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: subscriber.source_uid,
            target_uid: subscriber.owner_uid,
            buff_id: *buff_id,
            amount: Some(amount),
            occurrences: 1,
            child_uid_reservations: 0,
        }),
    ))])
}

pub fn scoped_rule_ops(
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    Some(
        rule_ops(pool, subscriber, event)?
            .into_iter()
            .map(super::BuffActRuleOp::instance_from_applier)
            .collect(),
    )
}

#[cfg(test)]
mod tests;
