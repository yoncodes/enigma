use super::{BehaviorHandler, BehaviorKind, BehaviorOpContext, ParsedBehavior, RuleOp};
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
use std::collections::VecDeque;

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
pub struct ScheduledDotBatch {
    ticks: VecDeque<ScheduledDotTick>,
    merge_flag: Option<i32>,
    crit_latched: bool,
}

impl ScheduledDotBatch {
    fn new(ticks: VecDeque<ScheduledDotTick>) -> Self {
        Self {
            ticks,
            merge_flag: None,
            crit_latched: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScheduledDotOp {
    SettleBatch(ScheduledDotBatch),
    PostDamage {
        target_uid: i64,
        command: BuffCommand,
    },
}

impl ScheduledDotOp {
    pub(crate) fn target_uid(&self) -> i64 {
        match self {
            Self::SettleBatch(batch) => batch.ticks.front().map_or(0, |tick| tick.dot.owner_uid),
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
    let ticks: VecDeque<ScheduledDotTick> = dots
        .into_iter()
        .filter_map(|dot| {
            let kind = ScheduledDotKind::from_subscriber(&dot)?;
            Some(ScheduledDotTick {
                origin,
                cast,
                effect_id: behavior.effect_id,
                config_effect: behavior.config_effect,
                rate,
                kind,
                dot,
            })
        })
        .collect();
    if ticks.is_empty() {
        return Some(Vec::new());
    }
    Some(vec![RuleOp::ScheduledDot(Box::new(
        ScheduledDotOp::SettleBatch(ScheduledDotBatch::new(ticks)),
    ))])
}

pub(in crate::engine) fn expand_scheduled_dot(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    step: ScheduledDotOp,
) -> Vec<RuleOp> {
    match step {
        ScheduledDotOp::SettleBatch(mut batch) => {
            let Some(tick) = batch.ticks.pop_front() else {
                return Vec::new();
            };
            let mut ops = Vec::new();
            let mut emitted_hurt = false;
            match tick.kind {
                ScheduledDotKind::Poison => {
                    if let Some(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(mut damage)))) =
                        buff_act::damage_over_time::scheduled_damage_rule_op(
                            managers,
                            pool,
                            catalog,
                            determinism,
                            &tick.dot,
                            tick.cast,
                        )
                    {
                        damage.amount = damage.amount.saturating_mul(tick.rate) / 1000;
                        if damage.amount > 0 {
                            let hurt_merge_flag = *batch
                                .merge_flag
                                .get_or_insert_with(|| managers.hp.allocate_hurt_merge_flag());
                            batch.crit_latched |= damage.hurt.is_crit;
                            attribute_damage(
                                &mut damage,
                                tick.origin,
                                tick.cast,
                                tick.effect_id,
                                tick.config_effect,
                                batch.crit_latched,
                            );
                            ops.push(RuleOp::Command(BattleCommand::Hp(
                                HpCommand::MergedDotDamage {
                                    damage,
                                    hurt_merge_flag,
                                },
                            )));
                            emitted_hurt = true;
                        }
                    }
                }
                ScheduledDotKind::DeadlyPoison => {
                    if let Some(settlement) = buff_act::deadly_poison::scheduled_settlement(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        &tick.dot,
                        tick.cast,
                    ) {
                        for op in settlement {
                            match op {
                                RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(mut loss))) => {
                                    let hurt_merge_flag =
                                        *batch.merge_flag.get_or_insert_with(|| {
                                            managers.hp.allocate_hurt_merge_flag()
                                        });
                                    batch.crit_latched |=
                                        loss.hurt.is_some_and(|hurt| hurt.is_crit);
                                    attribute_loss(
                                        &mut loss,
                                        tick.origin,
                                        tick.cast,
                                        tick.effect_id,
                                        tick.config_effect,
                                        batch.crit_latched,
                                    );
                                    ops.push(RuleOp::Command(BattleCommand::Hp(
                                        HpCommand::MergedDotLoss {
                                            loss,
                                            hurt_merge_flag,
                                        },
                                    )));
                                    emitted_hurt = true;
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
            }
            if emitted_hurt
                && tick.dot.buff_uid != 0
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
            if !batch.ticks.is_empty() {
                ops.push(RuleOp::ScheduledDot(Box::new(ScheduledDotOp::SettleBatch(
                    batch,
                ))));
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
    crit_latched: bool,
) {
    damage.origin = origin;
    damage.config_effect = config_effect;
    damage.hurt.credit_skill_effect(cast, effect_id);
    damage.hurt.hurt_effect_type = if crit_latched {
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
    crit_latched: bool,
) {
    loss.origin = origin;
    loss.config_effect = config_effect;
    if let Some(hurt) = &mut loss.hurt {
        hurt.credit_skill_effect(cast, effect_id);
        hurt.hurt_effect_type = if crit_latched {
            EffectType::Origincrit
        } else {
            EffectType::Origindamage
        } as i32;
        hurt.display_amount = Some(loss.amount);
    }
}
