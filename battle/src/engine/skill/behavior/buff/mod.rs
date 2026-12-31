use crate::engine::{
    manager::{
        BattleManagers,
        buff::{
            BuffChangeDuration, BuffChildUidReservation, BuffCommand, BuffConsume, BuffConvert,
            BuffDispel, BuffDurationSelector, BuffGrant, BuffGrantChild,
            BuffRefreshDurationBySelector, BuffRemove, BuffRemoveSelector, BuffReplace,
            BuffSelector, BuffSetState, BuffStatus, CommandOrigin, DepletedBuff, DispelOrder,
        },
        card::{CardCommand, CardConsumeForEffect},
        eureka::{EUREKA_RESOURCE_ID, EurekaChange, EurekaCommand},
        shield::ShieldCommand,
    },
    skill::{
        behavior::{
            BehaviorOpContext,
            classify::BehaviorKind,
            registry::{BehaviorHandler, OutputOwner},
        },
        buff_act::{is_kind, registry::BuffActKind},
        effect::ParsedBehavior,
        rule::{
            RuleDomain, RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        target::{TargetRequest, TargetResolver},
    },
};

#[cfg(test)]
use crate::engine::skill::target::TargetPool;

mod application;
mod arsenal;
mod copy;
mod dispel;
mod distribute;
mod grant;

pub(super) fn supports_random_pool(behavior: &ParsedBehavior) -> bool {
    grant::supports_random_pool(behavior)
}
mod layer;
mod poison;
mod replace;
mod return_layers;
pub(super) mod status_duration;
pub(super) use return_layers::supports as supports_burn_return;

pub(super) use super::{command_origin, registry};
use application::*;
use copy::copy_status_ops;
pub(super) use copy::supports_status_copy;
use dispel::{
    damage_window_remove_ops, dispel_commands, excluded_dispel_command, purify_x_commands,
    remove_each_buff_family_ops, sort_buff_by_hp_ops, spread_buff_ops,
};
pub(super) use dispel::{
    supports_dispel, supports_disperse_force, supports_disperse_force3, supports_exact_buff_dispel,
    supports_excluded_dispel, supports_ordered_status_dispel, supports_status_dispel,
    supports_type_family_dispel,
};
use distribute::*;
use grant::{
    expand_repeated_replace_grants, grant_command, random_pool_grant_commands,
    snapshot_shared_attribute, stacks_as_copies,
};
pub use grant::{random_arsenal_pool, random_buff_pool};
pub(super) use layer::supports_team_layer;
use layer::{
    add_buff_by_buff_layer_chance_ops, add_buff_by_layer_ops, add_buff_by_layer_range_ops,
    add_buff_by_team_layer_ops, add_buff_from_enemy_burn_ops, consume_buff_add_buff_limit_ops,
    consume_buff_layer_and_team_grant_ops, multiply_buff_count_ops,
};
pub(in crate::engine::skill::behavior) use layer::{
    supports_add_buff_by_buff_layer_chance, supports_consume_buff_add_buff_limit,
};
pub(super) use poison::supports_add_target_buff_by_poison;
use poison::*;
pub(super) use replace::supports_layer_reward;
use replace::*;

pub(super) fn supports_consume_power_add_buff(behavior: &ParsedBehavior) -> bool {
    let exact_shape =
        behavior.raw_args.is_empty() && behavior.args.len() == 2 || behavior.raw_args.len() == 2;
    exact_shape
        && behavior.arg(0).is_some_and(|cost| cost > 0)
        && behavior
            .arg_list(1)
            .is_some_and(|buffs| buffs.iter().all(|buff_id| *buff_id > 0))
}

/// Listed heroes, then the buff for listed heroes and the buff for everyone else.
pub(super) fn supports_add_buff_by_hero_id(behavior: &ParsedBehavior) -> bool {
    let Some(heroes) = behavior.arg_list(0) else {
        return false;
    };
    let buffs = behavior
        .raw_args
        .iter()
        .skip(1)
        .map(|raw| raw.trim().parse::<i32>().ok())
        .collect::<Option<Vec<_>>>();
    buffs.is_some_and(|buffs| {
        !heroes.is_empty() && buffs.len() == 2 && heroes.iter().chain(&buffs).all(|id| *id > 0)
    })
}

pub(super) fn supports_consume_card_add_buff(behavior: &ParsedBehavior) -> bool {
    let rewards = if behavior.raw_args.is_empty() {
        behavior.args.get(1..).map(<[i32]>::to_vec)
    } else if behavior.raw_args.len() == 2 {
        behavior.arg_list(1)
    } else {
        None
    };
    let (Some(buff_id), Some(rewards)) = (behavior.arg(0), rewards) else {
        return false;
    };

    rewards.len() == 3
        && (buff_id > 0 && rewards.iter().all(|reward| *reward > 0)
            || buff_id == 0 && rewards.iter().all(|reward| *reward == 0))
}

pub(super) fn supports_consume_power_add_multi_buff(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [cost, required_allies, required_buff, base_layer, bonus_layer, base_buff, bonus_buff]
            if *cost > 0
                && *required_allies > 0
                && *required_buff > 0
                && *base_layer > 0
                && *bonus_layer > 0
                && *base_buff > 0
                && *bonus_buff > 0
    )
}

pub(super) struct Handler;

pub(super) fn supports_layer_range(behavior: &ParsedBehavior) -> bool {
    let (Some(source_buff_id), Some(buff_ids), Some(thresholds)) =
        (behavior.arg(0), behavior.arg_list(1), behavior.arg_list(2))
    else {
        return false;
    };

    source_buff_id > 0
        && buff_ids.iter().all(|id| *id > 0)
        && thresholds.len() == buff_ids.len() + 1
        && thresholds.iter().all(|value| *value > 0)
        && thresholds.windows(2).all(|pair| pair[0] < pair[1])
}

pub(super) fn supports_distribute(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [source, output] if *source > 0 && *output > 0)
}

pub(super) fn supports_duration_change(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [buff_id_or_type, delta] if *buff_id_or_type > 0 && *delta != 0)
}

pub(super) fn supports_channel_count_reduction(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [buff_id_or_type, amount] if *buff_id_or_type > 0 && *amount > 0)
}

pub(super) fn supports_count_multiplier(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [buff_id, multiplier] if *buff_id > 0 && *multiplier == 2)
}

impl BehaviorHandler for Handler {
    fn emit_ops(
        mut context: BehaviorOpContext<'_>,
        behavior: &ParsedBehavior,
    ) -> Option<Vec<RuleOp>> {
        match behavior.spec.kind {
            BehaviorKind::AddTargetBuffByPoison => {
                add_target_buff_by_poison_ops(&context, behavior)
            }
            BehaviorKind::AddBuffRanId
            | BehaviorKind::AddBuffRanTypeId
            | BehaviorKind::AddBuffRanTypeGroup => {
                random_pool_grant_commands(&mut context, behavior)
            }
            BehaviorKind::AddBuffByHeroId => hero_grant_command(&context, behavior)
                .map(|command| vec![RuleOp::Command(BattleCommand::Buff(command))]),
            BehaviorKind::DisperseForce2 => damage_window_remove_ops(&context, behavior),
            BehaviorKind::DisperseForce3 | BehaviorKind::DisperseTypeId => {
                remove_each_buff_family_ops(context.target_uid, behavior)
            }
            BehaviorKind::Purify2 => remove_each_buff_family_ops(context.target_uid, behavior),
            BehaviorKind::DisperseExclude => excluded_dispel_command(context.target_uid, behavior)
                .map(|command| vec![RuleOp::Command(BattleCommand::Buff(command))]),
            BehaviorKind::Disperse1
            | BehaviorKind::Disperse2
            | BehaviorKind::DisperseForce1
            | BehaviorKind::OrderedStatusDispel
            | BehaviorKind::Purify1 => {
                dispel_commands(context.target_uid, behavior).map(|commands| {
                    commands
                        .into_iter()
                        .map(|command| RuleOp::Command(BattleCommand::Buff(command)))
                        .collect()
                })
            }
            BehaviorKind::PurifyX => purify_x_commands(&mut context, behavior).map(|commands| {
                commands
                    .into_iter()
                    .map(|command| RuleOp::Command(BattleCommand::Buff(command)))
                    .collect()
            }),
            BehaviorKind::ReplaceBuff2 => replace_buff2_ops(&context, behavior),
            BehaviorKind::ConsumePowerAddBuff => consume_power_add_buff_ops(&context, behavior),
            BehaviorKind::ReplaceBuff => replace_buff_ops(&context, behavior),
            BehaviorKind::ConsumePowerAddMultiBuff1 => {
                consume_power_add_multi_buff_ops(&context, behavior)
            }
            BehaviorKind::AddBuffBasedOnEnemyBurnUseCount => {
                add_buff_from_enemy_burn_ops(&context, behavior)
            }
            BehaviorKind::AddBuffBySkillBuffAdditions => {
                return_layers::rule_ops(&context, behavior)
            }
            BehaviorKind::AddBuffByBuffLayer => add_buff_by_layer_ops(&mut context, behavior),
            BehaviorKind::PerBuffTypeIdAddRateBuffId => {
                add_buff_by_team_layer_ops(&context, behavior)
            }
            BehaviorKind::BuffSpread => spread_buff_ops(&context, behavior),
            BehaviorKind::BuffCountMulti => multiply_buff_count_ops(&context, behavior),
            BehaviorKind::BuffSortByHp => sort_buff_by_hp_ops(&context, behavior),
            BehaviorKind::AddBuffByBuffLayerRange => {
                add_buff_by_layer_range_ops(&context, behavior)
            }
            BehaviorKind::ConsumeBuffLayerAndOtherAddBuff => {
                consume_buff_layer_and_team_grant_ops(&mut context, behavior)
            }
            BehaviorKind::AddBuffByBuffLayerChance => {
                add_buff_by_buff_layer_chance_ops(&mut context, behavior)
            }
            BehaviorKind::ConsumeBuffAddBuffLimit => {
                consume_buff_add_buff_limit_ops(&context, behavior)
            }
            BehaviorKind::DistributeBuff => distribute_buff_ops(&context, behavior),
            BehaviorKind::SelfRandomCopyBuffs => copy_status_ops(&mut context, behavior),
            BehaviorKind::ConsumeCardAddBuff => {
                consume_card_grant_ops(&context, context.target_uid, behavior)
            }
            BehaviorKind::ConsumeBuffByTypeId | BehaviorKind::ConsumeBuffByTypeId2 => {
                consume_buff_command(context.target_uid, behavior)
                    .map(|command| vec![RuleOp::Command(BattleCommand::Buff(command))])
            }
            BehaviorKind::AddBuffDuration => refresh_duration_command(context.target_uid, behavior)
                .map(|command| vec![RuleOp::Command(BattleCommand::Buff(command))]),
            BehaviorKind::AddBuffRound => change_duration_command(context.target_uid, behavior)
                .map(|command| vec![RuleOp::Command(BattleCommand::Buff(command))]),
            BehaviorKind::ReduceCastChannelCount => {
                reduce_channel_count_command(context.managers, context.target_uid, behavior)
                    .map(|command| vec![RuleOp::Command(BattleCommand::Buff(command))])
            }
            BehaviorKind::AddBuff | BehaviorKind::AddBuffPowerUse => {
                shield_grant_ops(&context, behavior)
                    .or_else(|| synchronization_cycle_grant_ops(&context, behavior))
                    .or_else(|| heat_scale_snapshot_grant_ops(&context, behavior))
                    .or_else(|| team_energy_snapshot_grant_ops(&context, behavior))
                    .or_else(|| source_relative_attribute_snapshot_grant_ops(&context, behavior))
                    .or_else(|| {
                        grant_command(
                            context.source_uid,
                            context.target_uid,
                            context.transfer_count.max(0) as u32,
                            context.event,
                            behavior,
                        )
                        .map(|command| {
                            expand_repeated_replace_grants(command)
                                .into_iter()
                                .map(|command| {
                                    RuleOp::Command(snapshot_shared_attribute(
                                        context.managers,
                                        stacks_as_copies(command),
                                    ))
                                })
                                .collect()
                        })
                    })
            }
            BehaviorKind::RemoveBuffToAddBuff => remove_buff_to_add_buff_ops(&context, behavior),
            _ => None,
        }
    }

    fn output_owner(behavior: &ParsedBehavior, _op: &RuleOp, index: usize) -> Option<OutputOwner> {
        matches!(
            (behavior.spec.kind, index),
            (BehaviorKind::ConsumePowerAddBuff, 0)
        )
        .then_some(OutputOwner::Parent)
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        references(behavior)
    }
}

fn references(behavior: &ParsedBehavior) -> RuleReferences {
    let buffs = match behavior.spec.kind {
        BehaviorKind::AddBuff
        | BehaviorKind::AddBuffPowerUse
        | BehaviorKind::AddBuffRound
        | BehaviorKind::ConsumeCardAddBuff => behavior.arg(0).into_iter().collect(),
        BehaviorKind::AddTargetBuffByPoison => behavior.arg(2).into_iter().collect(),
        BehaviorKind::ConsumePowerAddBuff => behavior.arg_list(1).unwrap_or_default(),
        BehaviorKind::ConsumePowerAddMultiBuff1 => [2, 5, 6]
            .into_iter()
            .filter_map(|index| behavior.arg(index))
            .collect(),
        BehaviorKind::RemoveBuffToAddBuff => [0, 1]
            .into_iter()
            .filter_map(|index| behavior.arg(index))
            .collect(),
        // Both select existing buff state by id or type; neither introduces a
        // concrete buff dependency.
        BehaviorKind::AddBuffDuration | BehaviorKind::ReduceCastChannelCount => Vec::new(),
        // These own id-or-type selectors, so their operands are not necessarily
        // concrete buff dependencies (for example type 8112).
        BehaviorKind::DisperseForce2 | BehaviorKind::DisperseForce3 => Vec::new(),
        BehaviorKind::BuffSortByHp | BehaviorKind::BuffSpread => {
            behavior.arg(0).into_iter().collect()
        }
        BehaviorKind::BuffCountMulti => behavior.arg(0).into_iter().collect(),
        BehaviorKind::ReplaceBuff => [0, 2, 3]
            .into_iter()
            .filter_map(|index| behavior.arg(index))
            .collect(),
        BehaviorKind::ReplaceBuff2 => behavior
            .arg_list(0)
            .into_iter()
            .flatten()
            .chain(behavior.arg(1))
            .collect(),
        BehaviorKind::AddBuffBasedOnEnemyBurnUseCount => behavior.arg(0).into_iter().collect(),
        BehaviorKind::AddBuffBySkillBuffAdditions => behavior.arg(0).into_iter().collect(),
        BehaviorKind::AddBuffByBuffLayer => [0, 1]
            .into_iter()
            .filter_map(|index| behavior.arg(index))
            .collect(),
        BehaviorKind::AddBuffByBuffLayerRange => behavior
            .arg(0)
            .into_iter()
            .chain(behavior.arg_list(1).into_iter().flatten())
            .collect(),
        BehaviorKind::ConsumeBuffLayerAndOtherAddBuff => [1, 3]
            .into_iter()
            .filter_map(|index| behavior.arg(index))
            .collect(),
        BehaviorKind::AddBuffByBuffLayerChance | BehaviorKind::ConsumeBuffAddBuffLimit => [0, 2]
            .into_iter()
            .filter_map(|index| behavior.arg(index))
            .collect(),
        BehaviorKind::DistributeBuff => behavior.args.clone(),
        BehaviorKind::AddBuffByHeroId => behavior
            .raw_args
            .iter()
            .skip(1)
            .flat_map(|raw| raw.split(','))
            .filter_map(|raw| raw.trim().parse().ok())
            .collect(),
        _ => Vec::new(),
    };
    RuleReferences {
        skills: Vec::new(),
        buffs,
        models: Vec::new(),
        summons: Vec::new(),
    }
}

fn reduce_channel_count_command(
    managers: &BattleManagers,
    target_uid: i64,
    behavior: &ParsedBehavior,
) -> Option<BuffCommand> {
    let [buff_id_or_type, amount] = behavior.args.as_slice() else {
        return None;
    };
    let buff_uid = managers
        .buff
        .buff_id_or_type_uid(target_uid, *buff_id_or_type)?;
    let current = managers
        .buff
        .snapshot(target_uid, buff_uid)?
        .ex_info
        .unwrap_or_default();
    Some(BuffCommand::SetState(BuffSetState {
        origin: command_origin(behavior)?,
        target_uid,
        buff_uid,
        ex_info: Some(current.saturating_sub(*amount).max(0)),
        params: None,
        act_info: None,
    }))
}

#[cfg(test)]
mod tests;
