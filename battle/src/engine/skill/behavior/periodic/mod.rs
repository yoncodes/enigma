use crate::engine::{
    event::kind::EventKind,
    manager::hp::{HpCommand, HpDamage},
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        buff_act::{self, registry::BuffActKind},
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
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
        emit_with_catalog(context, behavior, &SkillEffectCatalog::default())
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        emit_with_catalog(context, &slot.behavior, catalog)
    }
}

fn emit_with_catalog(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    catalog: &SkillEffectCatalog,
) -> Option<Vec<RuleOp>> {
    if behavior.spec.kind != BehaviorKind::SettleDotAndCostDotDuration || !supports(behavior) {
        return None;
    }
    let [rounds, _, rate] = behavior.args.as_slice() else {
        return None;
    };
    Some(
        poison_damages(context, catalog, behavior, *rounds, *rate)?
            .into_iter()
            .map(damage_op)
            .collect(),
    )
}

fn damage_op(damage: HpDamage) -> RuleOp {
    RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage)))
}

fn poison_damages(
    mut context: BehaviorOpContext<'_>,
    catalog: &SkillEffectCatalog,
    behavior: &ParsedBehavior,
    rounds: i32,
    rate: i32,
) -> Option<Vec<HpDamage>> {
    let origin = super::command_origin(behavior)?;
    let mut damages = Vec::new();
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
            let Some(mut damage) = poison_damage(&mut context, catalog, dot, rate) else {
                continue;
            };
            damage.origin = origin;
            damage.config_effect = behavior.config_effect;
            damages.push(damage);
        }
    }
    Some(damages)
}

fn poison_damage(
    context: &mut BehaviorOpContext<'_>,
    catalog: &SkillEffectCatalog,
    dot: &subscriber::BuffActSubscriber,
    rate: i32,
) -> Option<HpDamage> {
    let RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(mut damage))) =
        buff_act::damage_over_time::damage_rule_op(
            context.managers,
            context.pool,
            catalog,
            context.determinism,
            dot,
            false,
        )?
    else {
        return None;
    };
    damage.amount = damage.amount.saturating_mul(rate) / 1000;
    (damage.amount > 0).then_some(damage)
}

mod scheduled;

pub use scheduled::ScheduledDotOp;
pub(in crate::engine) use scheduled::expand_scheduled_dot;
pub(in crate::engine::skill::behavior) use scheduled::{ScheduledHandler, supports_scheduled};

#[cfg(test)]
mod tests;
