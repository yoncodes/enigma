use crate::engine::{
    manager::card::CardCommand,
    skill::{
        behavior::registry::BehaviorHandler,
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    fn collect_queue_preparation(
        card_index: i32,
        behavior: &ParsedBehavior,
    ) -> Option<Vec<RuleOp>> {
        let [count, levels] = behavior.args.as_slice() else {
            return None;
        };
        if card_index <= 0 || !supports(behavior) {
            return None;
        }
        Some(vec![RuleOp::Command(BattleCommand::Card(
            CardCommand::RankUpQueued {
                origin: super::command_origin(behavior)?,
                after_card_index: card_index,
                count: *count,
                levels: *levels,
            },
        ))])
    }
}

pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 2
        && matches!(behavior.args.as_slice(), [count, levels] if *count > 0 && *levels > 0)
}
