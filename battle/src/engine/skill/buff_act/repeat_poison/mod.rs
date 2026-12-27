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
    .filter(|poison| {
        matches!(
            buff_act::subscriber_kind(poison),
            Some(BuffActKind::Poison | BuffActKind::PowerfulPoison)
        )
    })
    .collect::<Vec<_>>();

    let mut ops = Vec::new();
    for _ in 0..subscriber.amount {
        let mut merge_group = None;
        for poison in &poisons {
            let op = match buff_act::subscriber_kind(poison) {
                Some(BuffActKind::PowerfulPoison) => buff_act::powerful_poison::repeat_damage_op(
                    context.managers,
                    context.pool,
                    context.catalog,
                    context.determinism,
                    poison,
                ),
                _ => damage_rule_op(
                    context.managers,
                    context.pool,
                    context.catalog,
                    context.determinism,
                    poison,
                    false,
                ),
            };
            let Some(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(mut damage)))) = op else {
                continue;
            };
            let merge_group =
                *merge_group.get_or_insert_with(crate::engine::manager::hp::next_dot_merge_group);
            damage.origin = origin;
            damage.hurt.buff_act_id = origin.key.opcode;
            damage.hurt.buff_uid = subscriber.buff_uid;
            ops.push(BuffActRuleOp::subscriber_from_applier(RuleOp::Command(
                BattleCommand::Hp(HpCommand::MergedDotDamage {
                    damage,
                    merge_group,
                }),
            )));
        }
    }
    Some(ops)
}

#[cfg(test)]
mod tests;
