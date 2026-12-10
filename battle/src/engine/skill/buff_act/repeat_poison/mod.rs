use crate::engine::{
    event::kind::EventKind,
    manager::hp::HpCommand,
    skill::{
        buff_act::{
            self, BuffActRuleOp,
            damage_over_time::damage_rule_op,
            registry::{BuffActKind, RuntimeContext},
        },
        rule::output::{BattleCommand, RuleOp},
        subscriber::active_buffs_for_owners,
    },
};

pub(super) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let origin = buff_act::command_origin(subscriber)?;
    let poisons = active_buffs_for_owners(
        context.managers,
        EventKind::RoundEnd,
        &[subscriber.owner_uid],
    )
    .into_iter()
    .filter(|poison| buff_act::subscriber_kind(poison) == Some(BuffActKind::Poison))
    .collect::<Vec<_>>();

    let mut ops = Vec::new();
    for _ in 0..subscriber.amount {
        for poison in &poisons {
            let Some(RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(mut loss)))) =
                damage_rule_op(
                    context.managers,
                    context.pool,
                    context.determinism,
                    poison,
                    false,
                )
            else {
                continue;
            };
            let Some(hurt) = &mut loss.hurt else {
                continue;
            };
            loss.origin = origin;
            hurt.buff_act_id = origin.key.opcode;
            hurt.buff_uid = subscriber.buff_uid;
            ops.push(BuffActRuleOp::subscriber_from_applier(RuleOp::Command(
                BattleCommand::Hp(HpCommand::Lose(loss)),
            )));
        }
    }
    Some(ops)
}

#[cfg(test)]
mod tests;
