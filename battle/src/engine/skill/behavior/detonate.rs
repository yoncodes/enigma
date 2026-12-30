use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    event::kind::EventKind,
    fight::versions::FightVersion,
    manager::{
        buff::{BuffCommand, BuffRemove, BuffRemoveSelector},
        hp::HpCommand,
    },
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        buff_act::{self, registry::BuffActKind},
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    if behavior.arg(4).is_some() || behavior.raw_args.get(4).is_some() {
        return false;
    }
    let Some(selectors) = behavior.arg_list(0) else {
        return false;
    };
    !selectors.is_empty()
        && selectors.iter().all(|id| *id >= 0)
        && matches!(behavior.arg(1), Some(0 | 1))
        && matches!(behavior.arg(2), Some(0 | 1))
        && behavior.arg(3).is_some_and(|rate| rate >= 0)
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
    let selectors = behavior.arg_list(0)?;
    let include_poison = behavior.arg(1)? != 0;
    let consume = behavior.arg(2)? != 0;
    let version = context.managers.fight_version();
    let consuming_poison = include_poison && consume;
    let rate = behavior.arg(3)?;
    if rate <= 0 {
        return Some(Vec::new());
    }

    let origin = super::command_origin(behavior)?;
    let features = context.managers.buff.detonation_features(
        &context.managers.hp,
        context.target_uid,
        &selectors,
        include_poison,
    );
    let mut effects = Vec::new();
    let mut consumed = Vec::new();
    let mut merge_group: Option<u64> = None;
    let mut crit_latched = false;
    for feature in features {
        let Some(kind) = buff_act::feature_kind(&feature) else {
            continue;
        };
        if matches!(
            kind,
            BuffActKind::DeadlyPoison | BuffActKind::PowerfulPoison
        ) {
            if !consuming_poison {
                tracing::warn!(
                    skill_id = context.active_skill_id,
                    opcode = origin.key.opcode,
                    buff_id = feature.buff_id,
                    ?version,
                    include_poison,
                    consume,
                    ?kind,
                    "unsupported Poison-family detonation route"
                );
                continue;
            }
        } else if !matches!(
            kind,
            BuffActKind::Cure | BuffActKind::AdvancedCure | BuffActKind::Poison
        ) {
            continue;
        }
        let buff_uid = feature.buff_uid;
        let Some(subscriber) = buff_act::subscriber_from_feature(feature, EventKind::RoundEnd)
        else {
            continue;
        };
        let command = match kind {
            BuffActKind::DeadlyPoison => buff_act::deadly_poison::scheduled_settlement(
                context.managers,
                context.pool,
                catalog,
                context.determinism,
                &subscriber,
                context.active_skill_id,
            )
            .and_then(|ops| {
                ops.into_iter().find_map(|op| {
                    let RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss))) = op else {
                        return None;
                    };
                    Some(HpCommand::Lose(loss))
                })
            }),
            BuffActKind::PowerfulPoison => buff_act::powerful_poison::scheduled_repeat_damage_op(
                context.managers,
                context.pool,
                catalog,
                context.determinism,
                &subscriber,
                context.active_skill_id,
            )
            .and_then(|op| {
                let RuleOp::Command(BattleCommand::Hp(command)) = op else {
                    return None;
                };
                Some(command)
            }),
            BuffActKind::Poison if consuming_poison => {
                buff_act::damage_over_time::detonated_damage_rule_op(
                    context.managers,
                    context.pool,
                    catalog,
                    context.determinism,
                    &subscriber,
                    context.active_skill_id,
                )
                .and_then(|op| {
                    let RuleOp::Command(BattleCommand::Hp(command)) = op else {
                        return None;
                    };
                    Some(command)
                })
            }
            BuffActKind::Poison => buff_act::damage_over_time::damage_rule_op(
                context.managers,
                context.pool,
                catalog,
                context.determinism,
                &subscriber,
                false,
            )
            .and_then(|op| {
                let RuleOp::Command(BattleCommand::Hp(command)) = op else {
                    return None;
                };
                Some(command)
            }),
            _ => buff_act::cure::heal_command(context.managers, &subscriber, origin.key.opcode),
        };
        if !consumed.contains(&buff_uid) {
            consumed.push(buff_uid);
        }
        let duration = if consume {
            context
                .managers
                .buff
                .snapshot(context.target_uid, buff_uid)
                .and_then(|buff| buff.duration)
                .unwrap_or(1)
                .max(1)
        } else {
            1
        };
        let layers = if kind == BuffActKind::AdvancedCure {
            subscriber.amount.max(1)
        } else {
            1
        };
        let total_rate = rate.saturating_mul(duration).saturating_mul(layers);
        let Some(command) = command.and_then(|command| {
            if consuming_poison && matches!(kind, BuffActKind::Poison | BuffActKind::PowerfulPoison)
            {
                scaled_detonated_poison(command, origin, total_rate)
            } else {
                scaled(command, origin, total_rate)
            }
        }) else {
            continue;
        };
        let command = if consuming_poison {
            match command {
                HpCommand::Damage(mut damage) => {
                    let group = *merge_group
                        .get_or_insert_with(crate::engine::manager::hp::next_dot_merge_group);
                    crit_latched |= damage.hurt.is_crit;
                    damage
                        .hurt
                        .credit_skill_effect(context.active_skill_id, behavior.effect_id);
                    damage.hurt.hurt_effect_type = if crit_latched {
                        EffectType::Origincrit
                    } else {
                        EffectType::Origindamage
                    } as i32;
                    HpCommand::MergedDotDamage {
                        damage,
                        merge_group: group,
                    }
                }
                HpCommand::Lose(mut loss) => {
                    let group = *merge_group
                        .get_or_insert_with(crate::engine::manager::hp::next_dot_merge_group);
                    crit_latched |= loss.hurt.is_some_and(|hurt| hurt.is_crit);
                    if let Some(hurt) = &mut loss.hurt {
                        hurt.credit_skill_effect(context.active_skill_id, behavior.effect_id);
                        hurt.hurt_effect_type = if crit_latched {
                            EffectType::Origincrit
                        } else {
                            EffectType::Origindamage
                        } as i32;
                    }
                    HpCommand::MergedDotLoss {
                        loss,
                        merge_group: group,
                    }
                }
                other => other,
            }
        } else {
            command
        };
        effects.push(RuleOp::Command(BattleCommand::Hp(command)));
    }
    if consume {
        effects.extend(consumed.into_iter().map(|buff_uid| {
            let remove = BuffRemove {
                origin,
                target_uid: context.target_uid,
                selector: BuffRemoveSelector::Uid(buff_uid),
            };
            let command = if version == FightVersion::V7 {
                BuffCommand::RemoveDetonated(remove)
            } else {
                BuffCommand::Remove(remove)
            };
            RuleOp::Command(BattleCommand::Buff(command))
        }));
    }
    Some(effects)
}

fn scaled_detonated_poison(
    command: HpCommand,
    origin: crate::engine::skill::rule::CommandOrigin,
    rate: i32,
) -> Option<HpCommand> {
    let HpCommand::Damage(mut damage) = command else {
        return scaled(command, origin, rate);
    };
    damage.amount = damage.amount.saturating_mul(rate) / 1000;
    damage.config_effect = origin.key.opcode;
    damage.origin = origin;
    damage.hurt.hurt_effect_type = if damage.hurt.is_crit {
        EffectType::Origincrit
    } else {
        EffectType::Origindamage
    } as i32;
    Some(HpCommand::Damage(damage))
}

fn scaled(
    command: HpCommand,
    origin: crate::engine::skill::rule::CommandOrigin,
    rate: i32,
) -> Option<HpCommand> {
    match command {
        HpCommand::Heal(mut heal) => {
            heal.amount = heal.amount.saturating_mul(rate) / 1000;
            heal.config_effect = origin.key.opcode;
            heal.origin = origin;
            (heal.amount > 0).then_some(HpCommand::Heal(heal))
        }
        HpCommand::Damage(mut damage) => {
            damage.amount = damage.amount.saturating_mul(rate) / 1000;
            damage.config_effect = origin.key.opcode;
            damage.origin = origin;
            damage.hurt.hurt_effect_type = if damage.hurt.is_crit {
                EffectType::Origincrit
            } else {
                EffectType::Origindamage
            } as i32;
            (damage.amount > 0).then_some(HpCommand::Damage(damage))
        }
        HpCommand::Lose(mut loss) => {
            loss.amount = loss.amount.saturating_mul(rate) / 1000;
            loss.config_effect = origin.key.opcode;
            loss.origin = origin;
            if let Some(hurt) = &mut loss.hurt {
                hurt.hurt_effect_type = if hurt.is_crit {
                    EffectType::Origincrit
                } else {
                    EffectType::Origindamage
                } as i32;
                hurt.display_amount = Some(loss.amount);
            }
            (loss.amount > 0).then_some(HpCommand::Lose(loss))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
