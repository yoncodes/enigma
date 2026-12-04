use crate::engine::fight::rules::Side;
use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::card::{CardAddPrecast, CardCommand, selected_precast_card},
    skill::rule::output::{BattleCommand, RuleOp},
};

use super::{
    BuffActRuleOp, command_origin,
    registry::{BuffActKind, RuntimeContext},
    subscriber_is_kind,
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [skill, 1] if *skill > 0)
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !subscriber_is_kind(subscriber, BuffActKind::CreateTempCard)
        || !matches!(
            context.event,
            Some(BattleEvent::Kind(EventKind::RoundStartCard))
        )
    {
        return None;
    }
    let [skill_id, 1] = subscriber.args.as_slice() else {
        return None;
    };
    if !subscriber.owner_alive || !Side::Attacker.is(subscriber.team_type) {
        return Some(Vec::new());
    }
    let hero_id = context.managers.entity.model_id(subscriber.owner_uid)?;
    let origin = command_origin(subscriber)?;
    let card = selected_precast_card(subscriber.owner_uid, hero_id, *skill_id);
    Some(
        [
            CardCommand::AddSelectedPrecast(CardAddPrecast { origin, card }),
            CardCommand::ComposeAdjacent { origin },
        ]
        .into_iter()
        .map(|command| BuffActRuleOp::instance(RuleOp::Command(BattleCommand::Card(command))))
        .collect(),
    )
}

#[cfg(test)]
mod tests;
