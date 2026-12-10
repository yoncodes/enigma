use crate::engine::fight::rules::Side;
use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::card::{CardAddMissingPrecast, CardCommand},
    skill::rule::output::{BattleCommand, RuleOp},
};

use super::{
    BuffActRuleOp, command_origin,
    registry::{BuffActKind, RuntimeContext},
    subscriber_is_kind,
};

fn skill_group(args: &[i32]) -> Option<[i32; 3]> {
    let &[skill, 1, rank_one, rank_two, rank_three] = args else {
        return None;
    };
    let group = [rank_one, rank_two, rank_three];
    (skill == rank_one && group.iter().all(|rank| *rank > 0)).then_some(group)
}

pub fn supports(args: &[i32]) -> bool {
    skill_group(args).is_some()
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !subscriber_is_kind(subscriber, BuffActKind::AddCardByNoCard)
        || !matches!(
            context.event,
            Some(BattleEvent::Kind(EventKind::RoundStartCard))
        )
    {
        return None;
    }
    let skill_group = skill_group(&subscriber.args)?;
    if !subscriber.owner_alive || !Side::Attacker.is(subscriber.team_type) {
        return Some(Vec::new());
    }
    let add = CardAddMissingPrecast {
        origin: command_origin(subscriber)?,
        owner_uid: subscriber.owner_uid,
        hero_id: context.managers.entity.model_id(subscriber.owner_uid)?,
        skill_group,
    };
    Some(vec![BuffActRuleOp::instance(RuleOp::Command(
        BattleCommand::Card(CardCommand::AddMissingPrecast(add)),
    ))])
}
