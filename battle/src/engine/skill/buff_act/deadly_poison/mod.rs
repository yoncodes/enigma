use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{
        DamageFormulaInput, DeadlyPoisonFormulaInput, calculate_genesis, deadly_poison_damage,
        handler::{crit_chance, crit_damage_multiplier},
        modifiers::{GenesisSource, genesis_multiplier},
        scale_permille,
    },
    entity::attr::AttrId,
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{ActiveBuffFeature, BuffAccumulateActValue, BuffCommand},
        hp::{DeadlyPoisonSettlement, HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{
            self,
            damage_over_time::{poison_can_crit, poison_damage_multiplier},
            registry::{BuffActKind, RuntimeContext},
        },
        rule::{
            CommandOrigin,
            output::{BattleCommand, RuleOp},
        },
        subscriber::{BuffActSubscriber, active_buffs_for_owners},
        target::TargetPool,
    },
};

#[derive(Clone, Copy)]
enum SettlementTrigger {
    Scheduled,
    RoundEnd,
    Induced,
}

#[derive(Clone, Copy)]
struct PeriodicDamage {
    genesis: i32,
    poison: i32,
    critical: Option<i32>,
}

impl PeriodicDamage {
    fn amount(&self, input: DeadlyPoisonFormulaInput) -> i32 {
        let base = scale_permille(input.source_attack, input.base_rate);
        let mut formula = DamageFormulaInput::genesis(base, 1_000, self.genesis);
        formula.poison_multiplier = Some(self.poison);
        if let Some(critical) = self.critical {
            formula.is_crit = true;
            formula.crit_multiplier = critical;
        }
        let damage = calculate_genesis(formula).amount;
        compound(
            damage,
            input.compound_count as u32,
            input.compound_rate as u32,
        )
        .saturating_mul(input.stacks)
    }
}

const PERMILLE: u64 = 1_000;

fn compound(damage: i32, count: u32, rate: u32) -> i32 {
    if count == 0 || rate == 0 || damage <= 0 {
        return damage.max(0);
    }
    // Each of these groups at least doubles the amount, by Bernoulli's inequality.
    let doubling_steps = PERMILLE.div_ceil(u64::from(rate));
    if u64::from(count) / doubling_steps >= u64::from(i32::BITS - 1) {
        return i32::MAX;
    }

    let factor = PERMILLE + u64::from(rate);
    let damage = damage as u64;
    if let Some((numerator, denominator)) = u128::from(factor)
        .checked_pow(count)
        .and_then(|power| power.checked_mul(u128::from(damage)))
        .zip(u128::from(PERMILLE).checked_pow(count))
    {
        return i32::try_from(numerator / denominator).unwrap_or(i32::MAX);
    }
    compound_wide(damage, count, factor)
}

fn compound_wide(damage: u64, count: u32, factor: u64) -> i32 {
    const POWERS_PER_LIMB: u32 = 3;
    const RADIX: u64 = PERMILLE.pow(POWERS_PER_LIMB);
    let mut limbs = vec![damage % RADIX];
    if damage >= RADIX {
        limbs.push(damage / RADIX);
    }
    for _ in 0..count {
        let mut carry = 0;
        for limb in &mut limbs {
            let product = *limb * factor + carry;
            *limb = product % RADIX;
            carry = product / RADIX;
        }
        while carry > 0 {
            limbs.push(carry % RADIX);
            carry /= RADIX;
        }
    }

    let dropped = (count / POWERS_PER_LIMB) as usize;
    let amount = limbs.iter().skip(dropped).rev().fold(0_u64, |value, limb| {
        value.saturating_mul(RADIX).saturating_add(*limb)
    });
    let remainder = PERMILLE.pow(count % POWERS_PER_LIMB);
    i32::try_from(amount / remainder).unwrap_or(i32::MAX)
}

pub fn runtime_rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let subscriber = context.subscriber;
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::DeadlyPoison) {
        return None;
    }
    if !matches!(context.event?, BattleEvent::Kind(EventKind::RoundEnd)) {
        return Some(Vec::new());
    }
    let critical = periodic_crit(context);
    periodic_settlement(
        context.managers,
        context.pool,
        context.catalog,
        context.determinism,
        subscriber,
        critical,
        SettlementTrigger::RoundEnd,
    )
}

pub(in crate::engine::skill) fn triggered_settlement(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Option<Vec<RuleOp>> {
    let source = subscriber.source_uid;
    let target = subscriber.owner_uid;
    let critical = (poison_can_crit(managers, pool, source)
        && determinism.roll_hidden_crit(
            subscriber.buff_id,
            source,
            target,
            crit_chance(source, target, pool, managers, &[]),
        ))
    .then(|| crit_damage_multiplier(source, target, pool, managers));
    periodic_settlement(
        managers,
        pool,
        catalog,
        determinism,
        subscriber,
        critical,
        SettlementTrigger::Scheduled,
    )
}

pub(in crate::engine::skill) fn scheduled_settlement(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    cast_skill_id: i32,
) -> Option<Vec<RuleOp>> {
    let source = subscriber.source_uid;
    let target = subscriber.owner_uid;
    let critical = (poison_can_crit(managers, pool, source)
        && determinism.roll_scheduled_dot_crit(
            cast_skill_id,
            source,
            target,
            crit_chance(source, target, pool, managers, &[]),
        ))
    .then(|| crit_damage_multiplier(source, target, pool, managers));
    periodic_settlement(
        managers,
        pool,
        catalog,
        determinism,
        subscriber,
        critical,
        SettlementTrigger::Scheduled,
    )
}

fn periodic_settlement(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    critical: Option<i32>,
    trigger: SettlementTrigger,
) -> Option<Vec<RuleOp>> {
    let source = subscriber.source_uid;
    let target = subscriber.owner_uid;
    let damage = PeriodicDamage {
        genesis: genesis_multiplier(managers, source, target, GenesisSource::Periodic),
        poison: poison_damage_multiplier(managers, pool, catalog, determinism, source, target),
        critical,
    };
    settle(
        managers,
        &ActiveBuffFeature {
            owner_uid: subscriber.owner_uid,
            source_uid: subscriber.source_uid,
            buff_uid: subscriber.buff_uid,
            buff_id: subscriber.buff_id,
            amount: subscriber.amount,
            team_type: subscriber.team_type,
            owner_alive: subscriber.owner_alive,
            act_type: subscriber.act_type.clone(),
            effect_time: subscriber.effect_time,
            effect_condition: subscriber.effect_condition,
            raw: subscriber.raw.clone(),
            values: std::iter::once(subscriber.key.definition.opcode)
                .chain(subscriber.args.iter().copied())
                .collect(),
        },
        buff_act::command_origin(subscriber)?,
        1,
        Some(damage),
        trigger,
    )
}

fn periodic_crit(context: &mut RuntimeContext<'_>) -> Option<i32> {
    let subscriber = context.subscriber;
    let source = subscriber.source_uid;
    let target = subscriber.owner_uid;
    let managers = context.managers;
    if !poison_can_crit(managers, context.pool, source) {
        return None;
    }
    context
        .determinism
        .validate_periodic_crit((subscriber.buff_id, source, target), || {
            !active_buffs_for_owners(managers, EventKind::RoundEnd, &[target])
                .into_iter()
                .any(|other| {
                    other.buff_uid != subscriber.buff_uid
                        && other.buff_id == subscriber.buff_id
                        && other.source_uid == source
                        && other.key.definition == subscriber.key.definition
                })
        });
    context
        .determinism
        .roll_periodic_origin_crit(
            subscriber.buff_id,
            source,
            target,
            crit_chance(source, target, context.pool, managers, &[]),
        )
        .then(|| crit_damage_multiplier(source, target, context.pool, managers))
}

pub fn settlement_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    feature: &ActiveBuffFeature,
    origin: CommandOrigin,
    times: i32,
) -> Option<Vec<RuleOp>> {
    if times < 0 {
        return None;
    }
    let source = feature.source_uid;
    let target = feature.owner_uid;
    let genesis = genesis_multiplier(managers, source, target, GenesisSource::Periodic);
    let poison = poison_damage_multiplier(managers, pool, catalog, determinism, source, target);
    let can_crit = poison_can_crit(managers, pool, source);
    let act_id = feature.values.first().copied()?;
    let mut ops = Vec::new();
    for offset in 0..times {
        let critical = (can_crit
            && determinism.roll_hidden_crit(
                act_id,
                source,
                target,
                crit_chance(source, target, pool, managers, &[]),
            ))
        .then(|| crit_damage_multiplier(source, target, pool, managers));
        ops.extend(settle_one(
            managers,
            feature,
            origin,
            offset,
            Some(PeriodicDamage {
                genesis,
                poison,
                critical,
            }),
            SettlementTrigger::Induced,
        )?);
    }
    Some(ops)
}

fn settle(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    origin: CommandOrigin,
    times: i32,
    periodic: Option<PeriodicDamage>,
    trigger: SettlementTrigger,
) -> Option<Vec<RuleOp>> {
    if !buff_act::is_kind(feature, BuffActKind::DeadlyPoison) || times < 0 {
        return None;
    }
    let mut ops = Vec::new();
    for offset in 0..times {
        ops.extend(settle_one(
            managers,
            feature,
            origin,
            offset,
            periodic.as_ref().copied(),
            trigger,
        )?);
    }
    Some(ops)
}

fn settle_one(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    origin: CommandOrigin,
    offset: i32,
    periodic: Option<PeriodicDamage>,
    trigger: SettlementTrigger,
) -> Option<Vec<RuleOp>> {
    if !buff_act::is_kind(feature, BuffActKind::DeadlyPoison) || offset < 0 {
        return None;
    }
    let [act_id, base_permille, compound_permille, compound_cap, ..] = feature.values.as_slice()
    else {
        return None;
    };
    if *base_permille <= 0 || *compound_permille < 0 || *compound_cap < 0 {
        return None;
    }
    let source_attack = managers.origin_attribute(feature.source_uid, AttrId::Attack);
    let previous = managers
        .buff
        .act_value(feature.buff_uid, *act_id)
        .max(0)
        .saturating_add(super::dudu_bone_continue_channel::compound_offset(
            managers,
            feature.source_uid,
        ));
    let is_crit = periodic
        .as_ref()
        .is_some_and(|damage| damage.critical.is_some());
    let effect = if is_crit {
        EffectType::Deadlypoisonorigincrit
    } else {
        EffectType::Deadlypoisonorigindamage
    };
    let mut ops = Vec::new();
    let compound_index = previous.saturating_add(offset);
    let compound = compound_index.min(*compound_cap);
    let input = DeadlyPoisonFormulaInput {
        source_attack,
        base_rate: *base_permille,
        stacks: feature.amount.max(1),
        compound_count: compound,
        compound_rate: *compound_permille,
    };
    let amount = match &periodic {
        Some(damage) => damage.amount(input),
        None => deadly_poison_damage(input),
    };
    if amount > 0 {
        let loss = HpLoss {
            origin,
            source_uid: feature.source_uid,
            target_uid: feature.owner_uid,
            amount,
            config_effect: 0,
            hurt: Some(HurtInfoData {
                from_uid: feature.source_uid,
                is_crit,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: *act_id,
                buff_uid: feature.buff_uid,
                hurt_effect_type: effect as i32,
                display_amount: None,
            }),
        };
        let hp_command = match trigger {
            SettlementTrigger::Scheduled => HpCommand::Lose(loss),
            SettlementTrigger::RoundEnd => HpCommand::DeadlyPoisonLoss {
                loss,
                settlement: DeadlyPoisonSettlement {
                    compound_index,
                    induced: false,
                },
            },
            SettlementTrigger::Induced => HpCommand::DeadlyPoisonLoss {
                loss,
                settlement: DeadlyPoisonSettlement {
                    compound_index,
                    induced: true,
                },
            },
        };
        ops.push(RuleOp::Command(BattleCommand::Hp(hp_command)));
    }
    ops.push(RuleOp::Command(BattleCommand::Buff(
        BuffCommand::AccumulateActValue(BuffAccumulateActValue {
            origin,
            target_uid: feature.owner_uid,
            buff_uid: feature.buff_uid,
            act_id: *act_id,
            delta: 1,
        }),
    )));
    Some(ops)
}

#[cfg(test)]
mod tests;
