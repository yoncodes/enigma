use super::{
    BehaviorHandler, BehaviorOpContext, BuffChangeDuration, BuffCommand, BuffDurationSelector,
    BuffStatus, ParsedBehavior, RuleOp,
};
use crate::engine::skill::rule::output::BattleCommand;

pub(in crate::engine::skill::behavior) struct Handler;

fn arguments(behavior: &ParsedBehavior) -> Option<(BuffStatus, i32)> {
    let [status, delta] = behavior.args.as_slice() else {
        return None;
    };
    let status = BuffStatus::from_id(*status);
    (behavior.raw_arity == 2 && status != BuffStatus::Unknown && *delta != 0)
        .then_some((status, *delta))
}

fn supported_arguments(behavior: &ParsedBehavior) -> Option<(BuffStatus, i32)> {
    arguments(behavior)
        .filter(|&(status, delta)| status == BuffStatus::NegativeStatus && delta == 1)
}

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        supported_arguments(behavior).is_some()
    }

    fn unsupported_args(behavior: &ParsedBehavior) -> bool {
        arguments(behavior).is_some()
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let (status, delta) = supported_arguments(behavior)?;
        Some(vec![RuleOp::Command(BattleCommand::Buff(
            BuffCommand::ChangeDuration(BuffChangeDuration {
                origin: super::command_origin(behavior)?,
                target_uid: context.target_uid,
                selector: BuffDurationSelector::Status(status),
                delta,
            }),
        ))])
    }
}

#[cfg(test)]
mod tests;
