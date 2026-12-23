use super::{BehaviorHandler, BehaviorKind, BehaviorOpContext, ParsedBehavior, RuleOp, damage_op};
use crate::engine::{
    event::kind::EventKind,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffDurationAdvance},
        hp::{HpCommand, HpDamage, HpLoss},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{self, effect_time::ROUND_END_ENTITY_SETTLEMENT, registry::BuffActKind},
        effect::{SkillEffectCatalog, SkillEffectSlot},
        rule::{CommandOrigin, output::BattleCommand},
        subscriber::{BuffActSubscriber, active_buffs_for_owners},
        target::TargetPool,
    },
};
use sonettobuf::effect_type_enum::EffectType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScheduledDotKind {
    Poison,
    DeadlyPoison,
}

impl ScheduledDotKind {
    fn from_subscriber(dot: &BuffActSubscriber) -> Option<Self> {
        let kind = buff_act::subscriber_kind(dot)?;
        if kind == BuffActKind::Poison {
            Some(Self::Poison)
        } else if kind == BuffActKind::DeadlyPoison {
            Some(Self::DeadlyPoison)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledDotTick {
    origin: CommandOrigin,
    cast: i32,
    effect_id: i32,
    config_effect: i32,
    rate: i32,
    kind: ScheduledDotKind,
    dot: BuffActSubscriber,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScheduledDotOp {
    Settle(ScheduledDotTick),
    PostDamage {
        target_uid: i64,
        command: BuffCommand,
    },
}

impl ScheduledDotOp {
    pub(crate) fn target_uid(&self) -> i64 {
        match self {
            Self::Settle(tick) => tick.dot.owner_uid,
            Self::PostDamage { target_uid, .. } => *target_uid,
        }
    }
}

pub(in crate::engine::skill::behavior) struct ScheduledHandler;

pub(in crate::engine::skill::behavior) fn supports_scheduled(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 3 && matches!(behavior.args.as_slice(), [1, 0, 1000])
}

impl BehaviorHandler for ScheduledHandler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        emit_scheduled(context, behavior)
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        _catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        emit_scheduled(context, &slot.behavior)
    }
}

fn emit_scheduled(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    if behavior.spec.kind != BehaviorKind::SettleDotAndCostDotDuration
        || !supports_scheduled(behavior)
    {
        return None;
    }
    let rate = behavior.arg(2)?;
    let cast = context.active_skill_id;
    let target = context.target_uid;
    let origin = super::super::command_origin(behavior)?;
    let dots = active_buffs_for_owners(context.managers, EventKind::RoundEnd, &[target]);
    let ops = dots
        .into_iter()
        .filter_map(|dot| {
            let kind = ScheduledDotKind::from_subscriber(&dot)?;
            Some(RuleOp::ScheduledDot(Box::new(ScheduledDotOp::Settle(
                ScheduledDotTick {
                    origin,
                    cast,
                    effect_id: behavior.effect_id,
                    config_effect: behavior.config_effect,
                    rate,
                    kind,
                    dot,
                },
            ))))
        })
        .collect();
    Some(ops)
}

pub(in crate::engine) fn expand_scheduled_dot(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    step: ScheduledDotOp,
) -> Vec<RuleOp> {
    match step {
        ScheduledDotOp::Settle(tick) => {
            let mut ops = Vec::new();
            match tick.kind {
                ScheduledDotKind::Poison => {
                    let Some(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(mut damage)))) =
                        buff_act::damage_over_time::scheduled_damage_rule_op(
                            managers,
                            pool,
                            catalog,
                            determinism,
                            &tick.dot,
                            tick.cast,
                        )
                    else {
                        return Vec::new();
                    };
                    damage.amount = damage.amount.saturating_mul(tick.rate) / 1000;
                    if damage.amount <= 0 {
                        return Vec::new();
                    }
                    attribute_damage(
                        &mut damage,
                        tick.origin,
                        tick.cast,
                        tick.effect_id,
                        tick.config_effect,
                    );
                    ops.push(damage_op(damage));
                }
                ScheduledDotKind::DeadlyPoison => {
                    let Some(settlement) = buff_act::deadly_poison::scheduled_settlement(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        &tick.dot,
                        tick.cast,
                    ) else {
                        return Vec::new();
                    };
                    for op in settlement {
                        match op {
                            RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(mut loss))) => {
                                attribute_loss(
                                    &mut loss,
                                    tick.origin,
                                    tick.cast,
                                    tick.effect_id,
                                    tick.config_effect,
                                );
                                ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss))));
                            }
                            RuleOp::Command(BattleCommand::Buff(command)) => {
                                ops.push(RuleOp::ScheduledDot(Box::new(
                                    ScheduledDotOp::PostDamage {
                                        target_uid: tick.dot.owner_uid,
                                        command,
                                    },
                                )));
                            }
                            other => ops.push(other),
                        }
                    }
                }
            }
            if tick.dot.buff_uid != 0
                && let Some(advance) = BuffDurationAdvance::new(
                    ROUND_END_ENTITY_SETTLEMENT,
                    vec![tick.dot.owner_uid],
                    Some(vec![tick.dot.buff_uid]),
                )
            {
                ops.push(RuleOp::ScheduledDot(Box::new(ScheduledDotOp::PostDamage {
                    target_uid: tick.dot.owner_uid,
                    command: BuffCommand::AdvanceDuration(advance),
                })));
            }
            ops
        }
        ScheduledDotOp::PostDamage { command, .. } => {
            vec![RuleOp::Command(BattleCommand::Buff(command))]
        }
    }
}

fn attribute_damage(
    damage: &mut HpDamage,
    origin: CommandOrigin,
    cast: i32,
    effect_id: i32,
    config_effect: i32,
) {
    damage.origin = origin;
    damage.config_effect = config_effect;
    damage.hurt.credit_skill_effect(cast, effect_id);
    damage.hurt.hurt_effect_type = if damage.hurt.is_crit {
        EffectType::Origincrit
    } else {
        EffectType::Origindamage
    } as i32;
}

fn attribute_loss(
    loss: &mut HpLoss,
    origin: CommandOrigin,
    cast: i32,
    effect_id: i32,
    config_effect: i32,
) {
    loss.origin = origin;
    loss.config_effect = config_effect;
    if let Some(hurt) = &mut loss.hurt {
        hurt.credit_skill_effect(cast, effect_id);
        hurt.hurt_effect_type = if hurt.is_crit {
            EffectType::Origincrit
        } else {
            EffectType::Origindamage
        } as i32;
        hurt.display_amount = Some(loss.amount);
    }
}
