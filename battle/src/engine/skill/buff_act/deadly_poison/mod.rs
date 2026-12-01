use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{
        DamageFormulaInput, DeadlyPoisonFormulaInput, calculate_genesis, deadly_poison_damage,
        formula::deadly_poison_compound,
        handler::{crit_chance, crit_damage_multiplier},
        modifiers::{GenesisSource, genesis_multiplier},
        scale_permille,
    },
    entity::attr::AttrId,
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{ActiveBuffFeature, BuffAccumulateActValue, BuffCommand},
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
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
        subscriber::active_buffs_for_owners,
    },
};

struct RoundEndDamage {
    genesis: i32,
    poison: i32,
    critical: Option<i32>,
}

impl RoundEndDamage {
    fn amount(&self, input: DeadlyPoisonFormulaInput) -> i32 {
        let base = scale_permille(input.source_attack, input.base_rate);
        let mut formula = DamageFormulaInput::genesis(base, 1_000, self.genesis);
        formula.poison_multiplier = Some(self.poison);
        if let Some(critical) = self.critical {
            formula.is_crit = true;
            formula.crit_multiplier = critical;
        }
        let damage = calculate_genesis(formula).amount;
        deadly_poison_compound(damage, input.compound_count, input.compound_rate)
            .saturating_mul(input.stacks)
    }
}

pub fn runtime_rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let subscriber = context.subscriber;
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::DeadlyPoison) {
        return None;
    }
    if !matches!(context.event?, BattleEvent::Kind(EventKind::RoundEnd)) {
        return Some(Vec::new());
    }
    let managers = context.managers;
    let source = subscriber.source_uid;
    let target = subscriber.owner_uid;
    let damage = RoundEndDamage {
        genesis: genesis_multiplier(managers, source, target, GenesisSource::Periodic),
        poison: poison_damage_multiplier(managers, source, target),
        critical: periodic_crit(context),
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
    feature: &ActiveBuffFeature,
    origin: CommandOrigin,
    times: i32,
) -> Option<Vec<RuleOp>> {
    settle(managers, feature, origin, times, None)
}

fn settle(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    origin: CommandOrigin,
    times: i32,
    round_end: Option<RoundEndDamage>,
) -> Option<Vec<RuleOp>> {
    if !buff_act::is_kind(feature, BuffActKind::DeadlyPoison) || times < 0 {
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
    let is_crit = round_end
        .as_ref()
        .is_some_and(|damage| damage.critical.is_some());
    let effect = if is_crit {
        EffectType::Deadlypoisonorigincrit
    } else {
        EffectType::Deadlypoisonorigindamage
    };
    let mut ops = Vec::new();
    for offset in 0..times {
        let compound = (previous + offset).min(*compound_cap);
        let input = DeadlyPoisonFormulaInput {
            source_attack,
            base_rate: *base_permille,
            stacks: feature.amount.max(1),
            compound_count: compound,
            compound_rate: *compound_permille,
        };
        let amount = match &round_end {
            Some(damage) => damage.amount(input),
            None => deadly_poison_damage(input),
        };
        if amount > 0 {
            ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
                HpLoss {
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
                },
            ))));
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
    }
    Some(ops)
}

#[cfg(test)]
mod tests;
