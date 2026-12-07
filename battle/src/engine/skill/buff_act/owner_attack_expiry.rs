use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffRemove, BuffRemoveSelector},
    },
    skill::{
        action::SkillPhase,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

use super::{BuffActRuleOp, command_origin};

pub(super) fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    let (source_uid, is_attack) = match event {
        BattleEvent::AllyAction(action) => (action.source_uid, action.is_attack),
        BattleEvent::SkillAction(action)
            if action.phase == SkillPhase::AfterHit && !action.mode.publishes_completion() =>
        {
            (action.source_uid, action.is_attack)
        }
        _ => return Some(Vec::new()),
    };
    if source_uid != subscriber.owner_uid
        || !is_attack
        || !managers
            .catalog()
            .buff_expires_after_owner_attack(subscriber.buff_id)
    {
        return Some(Vec::new());
    }
    Some(vec![BuffActRuleOp::subscriber(expire(subscriber)?)])
}

pub(super) fn expire(subscriber: &BuffActSubscriber) -> Option<RuleOp> {
    Some(RuleOp::Command(BattleCommand::Buff(
        BuffCommand::ExpireAction(BuffRemove {
            origin: command_origin(subscriber)?,
            target_uid: subscriber.owner_uid,
            selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
        }),
    )))
}
