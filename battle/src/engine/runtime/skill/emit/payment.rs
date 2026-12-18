use super::*;
use crate::engine::skill::{action::ActionPayment, rule::output::BattleCommand};

pub(super) fn settle(
    invocation: &SkillInvocation,
    execution: &mut SkillExecution,
    mut completed: SkillEmissionOp,
    prepared: Option<SkillEmissionOp>,
) -> Vec<SkillEmissionOp> {
    let Some(payment) = execution.take_payment() else {
        return std::iter::once(completed).chain(prepared).collect();
    };
    execution.record_payment(&payment);
    let ActionPayment {
        cost,
        composition: rewards,
    } = payment;
    if rewards.is_empty() {
        let payment_op = SkillEmissionOp {
            op: RuleOp::PaySkillAction {
                action: invocation.plan,
                cost,
            },
            owner: completed.owner,
            consequence: completed.consequence,
            frame_owner: completed.frame_owner.clone(),
            frame_group: None,
        };
        return std::iter::once(completed)
            .chain(prepared)
            .chain(std::iter::once(payment_op))
            .collect();
    }
    let mut ops: Vec<_> = prepared.into_iter().collect();
    ops.extend(
        std::iter::once(RuleOp::PaySkillAction {
            action: invocation.plan,
            cost,
        })
        .chain(rewards.into_iter().map(|change| {
            RuleOp::Command(BattleCommand::ExPoint(
                crate::engine::manager::ex_point::ExPointCommand::Change(change),
            ))
        }))
        .map(|op| SkillEmissionOp {
            op,
            owner: completed.owner,
            consequence: completed.consequence,
            frame_owner: completed.frame_owner.clone(),
            frame_group: None,
        }),
    );
    let RuleOp::SkillLifecycle(lifecycle) = completed.op else {
        unreachable!("a completed phase emits a skill lifecycle")
    };
    completed.op = RuleOp::PaidSkillStarted(lifecycle);
    ops.push(completed);
    ops
}
