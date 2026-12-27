use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{
        DamageFormulaInput, calculate_genesis,
        handler::{crit_chance, crit_damage_multiplier},
        modifiers::{GenesisSource, genesis_multiplier},
    },
    entity::attr::AttrId,
    manager::hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    skill::{
        behavior::magic_circle,
        buff_act::registry::{ParsedBuffAct, RuntimeContext},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        target::TargetContext,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [rate, buff_id] if *rate > 0 && *buff_id > 0)
}

pub fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    RuleReferences {
        buffs: feature.args.get(1).copied().into_iter().collect(),
        ..RuleReferences::default()
    }
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let subscriber = context.subscriber;
    let managers = context.managers;
    let [rate, buff_id] = subscriber.args.as_slice() else {
        return None;
    };
    let source_uid = subscriber.source_uid;
    let target_uid = subscriber.owner_uid;
    let source_team = context.pool.team_type(source_uid)?;
    let layers = managers.buff.buff_id_amount(target_uid, *buff_id);
    let spent = managers.ex_point.round_ultimate_spend(source_team);
    if !subscriber.owner_alive || managers.hp.current(source_uid) <= 0 || layers <= 0 || spent <= 0
    {
        return Some(Vec::new());
    }

    let attack = managers.origin_attribute(source_uid, AttrId::Attack);
    let base_rate = rate.saturating_mul(layers).saturating_mul(spent);
    let mut formula = DamageFormulaInput::genesis(
        attack,
        base_rate,
        genesis_multiplier(managers, source_uid, target_uid, GenesisSource::Periodic),
    );
    let mut field_attributes = Vec::new();
    magic_circle::emit_attributes(
        &mut field_attributes,
        source_uid,
        0,
        crate::engine::skill::behavior::rate::RateRuntime {
            effects: context.catalog,
            managers,
            pool: context.pool,
            context: TargetContext {
                runtime_target_uid: target_uid,
                ..Default::default()
            },
        },
        context.determinism,
        Some(AttrId::UltimateMight),
    );
    formula.might = field_attributes.into_iter().map(|(_, value)| value).fold(
        1_000i32.saturating_add(managers.origin_attribute(source_uid, AttrId::UltimateMight)),
        i32::saturating_add,
    );
    formula.is_crit = context.determinism.roll_periodic_origin_crit(
        subscriber.buff_id,
        source_uid,
        target_uid,
        crit_chance(source_uid, target_uid, context.pool, managers, &[]),
    );
    if formula.is_crit {
        formula.crit_multiplier =
            crit_damage_multiplier(source_uid, target_uid, context.pool, managers);
    }
    let amount = calculate_genesis(formula).amount;
    if amount <= 0 {
        return Some(Vec::new());
    }
    let hurt_effect = if formula.is_crit {
        EffectType::Origincrit
    } else {
        EffectType::Origindamage
    };
    Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
        HpDamage {
            origin: super::command_origin(subscriber)?,
            source_uid,
            target_uid,
            amount,
            config_effect: 0,
            effect_kind: DamageEffectKind::Genesis,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: source_uid,
                is_crit: formula.is_crit,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: subscriber.key.definition.opcode,
                buff_uid: subscriber.buff_uid,
                hurt_effect_type: hurt_effect as i32,
                display_amount: None,
            },
            leech: None,
        },
    )))])
}

#[cfg(test)]
mod tests;
