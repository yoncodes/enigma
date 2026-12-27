use crate::engine::{
    event::kind::EventKind,
    manager::{BattleManagers, hp::HpCommand},
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{
            self, BuffActRuleOp,
            damage_over_time::damage_rule_op,
            registry::{BuffActKind, RuntimeContext},
        },
        effect::SkillEffectCatalog,
        rule::output::{BattleCommand, RuleOp},
        subscriber::{BuffActSubscriber, active_buffs_for_owners},
        target::TargetPool,
    },
};

pub(super) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let _ = buff_act::command_origin(subscriber)?;
    if !subscriber.owner_alive
        || context.managers.hp.current(subscriber.owner_uid) <= 0
        || subscriber.amount <= 0
    {
        return Some(Vec::new());
    }
    Some(vec![BuffActRuleOp::subscriber_from_applier(
        RuleOp::RepeatPoison(Box::new(subscriber.clone())),
    )])
}

pub(crate) fn expand_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Vec<RuleOp> {
    let Some(origin) = buff_act::command_origin(subscriber) else {
        return Vec::new();
    };
    if !subscriber.owner_alive
        || managers.hp.current(subscriber.owner_uid) <= 0
        || subscriber.amount <= 0
    {
        return Vec::new();
    }
    let poisons = active_buffs_for_owners(managers, EventKind::RoundEnd, &[subscriber.owner_uid])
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
                    managers,
                    pool,
                    catalog,
                    determinism,
                    poison,
                ),
                _ => damage_rule_op(managers, pool, catalog, determinism, poison, false),
            };
            let Some(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(mut damage)))) = op else {
                continue;
            };
            let merge_group =
                *merge_group.get_or_insert_with(crate::engine::manager::hp::next_dot_merge_group);
            damage.origin = origin;
            damage.hurt.buff_act_id = origin.key.opcode;
            damage.hurt.buff_uid = subscriber.buff_uid;
            ops.push(RuleOp::Command(BattleCommand::Hp(
                HpCommand::MergedDotDamage {
                    damage,
                    merge_group,
                },
            )));
        }
    }
    ops
}

#[cfg(test)]
mod tests;
