use crate::engine::{
    event::kind::EventKind,
    manager::hp::{HpCommand, HpLoss},
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        buff_act::{self, registry::BuffActKind},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
        subscriber,
    },
};

pub(super) struct Handler;

pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [rounds @ (1 | 2), 1, rate] if *rounds > 0 && *rate > 0
    ) && behavior.raw_args.len() <= 3
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if behavior.spec.kind != BehaviorKind::SettleDotAndCostDotDuration || !supports(behavior) {
            return None;
        }
        let [rounds, _, rate] = behavior.args.as_slice() else {
            return None;
        };
        Some(
            poison_losses(context, behavior, *rounds, *rate)?
                .into_iter()
                .map(loss_op)
                .collect(),
        )
    }
}

fn loss_op(loss: HpLoss) -> RuleOp {
    RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss)))
}

fn poison_losses(
    mut context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    rounds: i32,
    rate: i32,
) -> Option<Vec<HpLoss>> {
    let origin = super::command_origin(behavior)?;
    let mut losses = Vec::new();
    let dots = subscriber::active_buffs_for_owners(
        context.managers,
        EventKind::RoundEnd,
        &[context.target_uid],
    )
    .into_iter()
    .filter(|dot| buff_act::subscriber_kind(dot) == Some(BuffActKind::Poison))
    .collect::<Vec<_>>();
    for _ in 0..rounds {
        for dot in &dots {
            let Some(mut loss) = poison_loss(&mut context, dot, rate) else {
                continue;
            };
            loss.origin = origin;
            loss.config_effect = behavior.config_effect;
            losses.push(loss);
        }
    }
    Some(losses)
}

fn poison_loss(
    context: &mut BehaviorOpContext<'_>,
    dot: &subscriber::BuffActSubscriber,
    rate: i32,
) -> Option<HpLoss> {
    let RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(mut loss))) =
        buff_act::damage_over_time::damage_rule_op(
            context.managers,
            context.pool,
            context.determinism,
            dot,
            false,
        )?
    else {
        return None;
    };
    loss.amount = loss.amount.saturating_mul(rate) / 1000;
    if let Some(hurt) = &mut loss.hurt {
        hurt.display_amount = Some(loss.amount);
    }
    (loss.amount > 0).then_some(loss)
}

mod scheduled;

pub(in crate::engine::skill::behavior) use scheduled::{ScheduledHandler, supports_scheduled};

#[cfg(test)]
mod tests;
