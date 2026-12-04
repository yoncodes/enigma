use super::{BuffActFrameOwner, BuffActFrameScope, BuffActRuleOp, registry::RuntimeContext};
use crate::engine::{
    event::payload::BattleEvent,
    fight::versions::FightVersion,
    manager::{
        buff::{BuffCommand, BuffGrant},
        eureka::EUREKA_RESOURCE_ID,
    },
    skill::{
        behavior::registry::CHANGE_POWER_OPCODE,
        rule::{
            RuleDomain,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(super) fn supports(args: &[i32]) -> bool {
    matches!(args, [buff_id, 1] if *buff_id > 0)
}

pub(super) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let BattleEvent::EurekaChanged(change) = context.event? else {
        return Some(Vec::new());
    };
    let subscriber = context.subscriber;
    if !subscriber.owner_alive
        || change.target_uid != subscriber.owner_uid
        || change.power_id != EUREKA_RESOURCE_ID
        || change.overflow <= 0
    {
        return Some(Vec::new());
    }
    let [buff_id, 1] = subscriber.args.as_slice() else {
        return None;
    };
    let origin = super::command_origin(subscriber)?;
    let scope = if context.managers.fight_version() == FightVersion::V7
        && change.applied_delta == 0
        && change.source_uid == subscriber.owner_uid
        && change.origin.domain == RuleDomain::Behavior
        && change
            .origin
            .key
            .matches(CHANGE_POWER_OPCODE, "ChangePower")
    {
        BuffActFrameScope::ActionOrSubscriberFrame
    } else {
        BuffActFrameScope::SubscriberFrame
    };
    let op = RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
        origin,
        source_uid: subscriber.owner_uid,
        target_uid: subscriber.owner_uid,
        buff_id: *buff_id,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    })));
    Some(
        (0..change.overflow)
            .map(|_| BuffActRuleOp {
                scope,
                frame_owner: BuffActFrameOwner::Reward { buff_id: *buff_id },
                ..BuffActRuleOp::subscriber_from_owner(op.clone())
            })
            .collect(),
    )
}
