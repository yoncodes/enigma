use crate::engine::{
    manager::fight_progress::{
        FightProgressCommand, FightProgressValueCommand, FightProgressValueOp,
    },
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct InitializeHandler;

impl BehaviorHandler for InitializeHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        matches!(
            behavior.args.as_slice(),
            [initial, max, show_id, progress_id]
                if *max > 0
                    && (0..=*max).contains(initial)
                    && *show_id > 0
                    && *progress_id > 0
        )
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::FightProgress(
                FightProgressCommand {
                    origin: super::command_origin(behavior).expect("registered behavior"),
                    initial: behavior.args[0],
                    max: behavior.args[1],
                    show_id: behavior.args[2],
                    progress_id: behavior.args[3],
                    skill_id: context.active_skill_id,
                },
            ))]
        })
    }
}

pub(super) struct ChangeHandler;

fn value_op(behavior: &ParsedBehavior) -> Option<(FightProgressValueOp, i32)> {
    let [mode, amount, progress_id] = *behavior.args.as_slice() else {
        return None;
    };
    if progress_id <= 0 {
        return None;
    }
    if mode == 0 && amount >= 0 {
        Some((FightProgressValueOp::Set(amount), progress_id))
    } else if mode == 1 && amount != 0 {
        Some((FightProgressValueOp::Add(amount), progress_id))
    } else {
        None
    }
}

impl BehaviorHandler for ChangeHandler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        value_op(behavior).is_some()
    }

    fn emit_ops(_: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let (op, progress_id) = value_op(behavior)?;
        Some(vec![RuleOp::Command(BattleCommand::FightProgressValue(
            FightProgressValueCommand {
                origin: super::command_origin(behavior).expect("registered behavior"),
                op,
                progress_id,
            },
        ))])
    }
}
