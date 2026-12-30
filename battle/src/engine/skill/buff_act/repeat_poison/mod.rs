use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    event::kind::EventKind,
    manager::{BattleManagers, hp::HpCommand},
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{
            self, BuffActRuleOp,
            damage_over_time::scheduled_damage_rule_op,
            registry::{BuffActKind, RuntimeContext},
        },
        effect::SkillEffectCatalog,
        rule::{
            CommandOrigin,
            output::{BattleCommand, RuleOp},
        },
        subscriber::{BuffActSubscriber, active_buffs_for_owners},
        target::TargetPool,
    },
};

#[derive(Debug, Clone, PartialEq)]
pub enum RepeatPoisonOp {
    Start(BuffActSubscriber),
    Next(RepeatPoisonBatch),
}

impl RepeatPoisonOp {
    pub(crate) fn owner_uid(&self) -> i64 {
        match self {
            Self::Start(subscriber) => subscriber.owner_uid,
            Self::Next(batch) => batch.owner_uid,
        }
    }

    pub(crate) fn unallocated_merge_flags(&self, managers: &BattleManagers) -> i32 {
        match self {
            Self::Start(subscriber) => {
                if round_end_poisons(managers, subscriber.owner_uid).is_empty() {
                    0
                } else {
                    subscriber.amount.max(0)
                }
            }
            Self::Next(batch) => {
                if batch.poisons.is_empty() {
                    0
                } else if batch.merge_group.is_some() {
                    batch.remaining_rounds.saturating_sub(1).max(0)
                } else {
                    batch.remaining_rounds.max(0)
                }
            }
        }
    }
}

fn round_end_poisons(managers: &BattleManagers, owner_uid: i64) -> Vec<BuffActSubscriber> {
    active_buffs_for_owners(managers, EventKind::RoundEnd, &[owner_uid])
        .into_iter()
        .filter(|poison| {
            matches!(
                buff_act::subscriber_kind(poison),
                Some(BuffActKind::Poison | BuffActKind::PowerfulPoison)
            )
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct RepeatPoisonBatch {
    origin: CommandOrigin,
    owner_uid: i64,
    buff_id: i32,
    buff_uid: i64,
    remaining_rounds: i32,
    poisons: Vec<BuffActSubscriber>,
    next_index: usize,
    merge_group: Option<u64>,
    crit_latched: bool,
}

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
        RuleOp::RepeatPoison(Box::new(RepeatPoisonOp::Start(subscriber.clone()))),
    )])
}

pub(crate) fn expand_step(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    step: RepeatPoisonOp,
) -> Vec<RuleOp> {
    if managers.hp.current(step.owner_uid()) <= 0 {
        return Vec::new();
    }
    let mut batch = match step {
        RepeatPoisonOp::Start(subscriber) => {
            let Some(origin) = buff_act::command_origin(&subscriber) else {
                return Vec::new();
            };
            if subscriber.amount <= 0 {
                return Vec::new();
            }
            let poisons = round_end_poisons(managers, subscriber.owner_uid);
            RepeatPoisonBatch {
                origin,
                owner_uid: subscriber.owner_uid,
                buff_id: subscriber.buff_id,
                buff_uid: subscriber.buff_uid,
                remaining_rounds: subscriber.amount,
                poisons,
                next_index: 0,
                merge_group: None,
                crit_latched: false,
            }
        }
        RepeatPoisonOp::Next(batch) => batch,
    };

    while batch.remaining_rounds > 0 {
        let pass_terminated = batch.merge_group.is_some_and(|group| {
            managers
                .hp
                .is_merged_dot_group_terminated(group, batch.owner_uid)
        });
        if batch.next_index >= batch.poisons.len() || pass_terminated {
            batch.remaining_rounds -= 1;
            batch.next_index = 0;
            batch.merge_group = None;
            batch.crit_latched = false;
            continue;
        }
        let poison = &batch.poisons[batch.next_index];
        batch.next_index += 1;
        let op = match buff_act::subscriber_kind(poison) {
            Some(BuffActKind::PowerfulPoison) => {
                buff_act::powerful_poison::scheduled_repeat_damage_op(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    poison,
                    batch.buff_id,
                )
            }
            _ => scheduled_damage_rule_op(
                managers,
                pool,
                catalog,
                determinism,
                poison,
                batch.buff_id,
            ),
        };
        let Some(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(mut damage)))) = op else {
            continue;
        };
        let merge_group = *batch
            .merge_group
            .get_or_insert_with(crate::engine::manager::hp::next_dot_merge_group);
        batch.crit_latched |= damage.hurt.is_crit;
        damage.origin = batch.origin;
        damage.hurt.buff_act_id = batch.origin.key.opcode;
        damage.hurt.buff_uid = batch.buff_uid;
        damage.hurt.hurt_effect_type = if batch.crit_latched {
            EffectType::Origincrit
        } else {
            EffectType::Origindamage
        } as i32;
        let mut ops = vec![RuleOp::Command(BattleCommand::Hp(
            HpCommand::MergedDotDamage {
                damage,
                merge_group,
            },
        ))];
        if batch.next_index < batch.poisons.len() || batch.remaining_rounds > 1 {
            ops.push(RuleOp::RepeatPoison(Box::new(RepeatPoisonOp::Next(batch))));
        }
        return ops;
    }

    Vec::new()
}

#[cfg(test)]
mod tests;
