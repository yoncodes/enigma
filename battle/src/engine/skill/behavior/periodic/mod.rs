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
    let damages = poison_damages(context, catalog, behavior, *rounds, *rate)?;
    if damages.is_empty() {
        return Some(Vec::new());
    }
    let merge_group = crate::engine::manager::hp::next_dot_merge_group();
    Some(
        damages
            .into_iter()
            .map(|damage| merged_damage_op(damage, merge_group))
            .collect(),
    )
}

fn merged_damage_op(damage: HpDamage, merge_group: u64) -> RuleOp {
    RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
        damage,
        merge_group,
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PoisonDotKind {
    Poison,
    PowerfulPoison,
}

impl PoisonDotKind {
    fn from_subscriber(dot: &subscriber::BuffActSubscriber) -> Option<Self> {
        let kind = buff_act::subscriber_kind(dot)?;
        if kind == BuffActKind::Poison {
            Some(Self::Poison)
        } else if kind == BuffActKind::PowerfulPoison {
            Some(Self::PowerfulPoison)
        } else {
            None
        }
    }
}

fn poison_damages(
    mut context: BehaviorOpContext<'_>,
    catalog: &SkillEffectCatalog,
    behavior: &ParsedBehavior,
    rounds: i32,
    rate: i32,
) -> Option<Vec<HpDamage>> {
    let origin = super::command_origin(behavior)?;
    let cast = context.active_skill_id;
    let effect_id = behavior.effect_id;
    let mut damages = Vec::new();
    let mut crit_latched = false;
    let dots = subscriber::active_buffs_for_owners(
        context.managers,
        EventKind::RoundEnd,
        &[context.target_uid],
    )
    .into_iter()
    .filter_map(|dot| PoisonDotKind::from_subscriber(&dot).map(|kind| (kind, dot)))
    .collect::<Vec<_>>();
    for _ in 0..rounds {
        for (kind, dot) in &dots {
            let damage = match kind {
                PoisonDotKind::Poison => poison_damage(&mut context, catalog, dot, rate),
                PoisonDotKind::PowerfulPoison => {
                    powerful_poison_damage(&mut context, catalog, dot, rate)
                }
            };
            let Some(mut damage) = damage else {
                continue;
            };
            crit_latched |= damage.hurt.is_crit;
            scheduled::attribute_damage(
                &mut damage,
                origin,
                cast,
                effect_id,
                behavior.config_effect,
                crit_latched,
            );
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
        buff_act::damage_over_time::scheduled_damage_rule_op(
            context.managers,
            context.pool,
            catalog,
            context.determinism,
            dot,
            context.active_skill_id,
        )?
    else {
        return None;
    };
    damage.amount = damage.amount.saturating_mul(rate) / 1000;
    (damage.amount > 0).then_some(damage)
}

fn powerful_poison_damage(
    context: &mut BehaviorOpContext<'_>,
    catalog: &SkillEffectCatalog,
    dot: &subscriber::BuffActSubscriber,
    rate: i32,
) -> Option<HpDamage> {
    let RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(mut damage))) =
        buff_act::powerful_poison::scheduled_repeat_damage_op(
            context.managers,
            context.pool,
            catalog,
            context.determinism,
            dot,
            context.active_skill_id,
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
