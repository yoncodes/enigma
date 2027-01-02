use crate::engine::diagnostics::{self, TraceArea};
use crate::engine::{
    damage::{
        DamageFormulaInput, attribute_scaled_damage, calculate_genesis, modifiers,
        pipeline::MIN_CRITICAL_DAMAGE_MULTIPLIER, scale_permille,
    },
    entity::attr::AttrId,
    fight::versions::FightVersion,
    manager::BattleManagers,
    skill::{effect::ParsedBehavior, target::TargetPool},
};

use super::critical_technique_bonus;

#[derive(Clone, Copy)]
pub(super) struct OriginRuntime<'a> {
    pub managers: &'a BattleManagers,
    pub pool: &'a TargetPool,
    pub performs_extra_action: bool,
    pub origin_damage_rate_bonus: i32,
}

pub(super) fn amount(
    source_uid: i64,
    target_uid: i64,
    runtime: OriginRuntime<'_>,
    attack_attributes: &[(AttrId, i32)],
    is_crit: bool,
    behavior: &ParsedBehavior,
) -> Option<i32> {
    let managers = runtime.managers;
    let [mode, raw_attr, rate] = behavior.args.as_slice() else {
        return None;
    };
    let attr_id = AttrId::from_raw(*raw_attr)?;
    let basis_uid = match *mode {
        0 => source_uid,
        1 => target_uid,
        2 if behavior
            .spec
            .is(crate::engine::skill::behavior::registry::DAMAGE_KEY)
            && attr_id == AttrId::Attack =>
        {
            runtime
                .pool
                .main_allies(source_uid)
                .iter()
                .filter(|ally| managers.hp.current(ally.uid) > 0)
                .max_by_key(|ally| managers.origin_attribute(ally.uid, AttrId::Attack))?
                .uid
        }
        _ => return None,
    };
    let crit_multiplier = if is_crit {
        critical_multiplier(source_uid, target_uid, runtime, attack_attributes)
    } else {
        1000
    };
    let basis = managers.origin_attribute(basis_uid, attr_id);
    let (input_basis, input_rate) = if managers.fight_version() == FightVersion::V7 {
        (scale_permille(basis, *rate), 1_000)
    } else {
        (basis, *rate)
    };
    let mut formula = DamageFormulaInput::genesis(
        input_basis,
        input_rate,
        genesis_multiplier(managers, source_uid, target_uid, runtime),
    );
    formula.crit_multiplier = crit_multiplier;
    formula.is_crit = is_crit;
    let trace = calculate_genesis(formula);
    if diagnostics::enabled(TraceArea::Damage) {
        eprintln!(
            "genesis behavior={} source={source_uid} target={target_uid} basis_uid={basis_uid} attr={attr_id:?} trace={trace:?}",
            behavior.spec.key.opcode,
        );
    }
    Some(trace.amount)
}

fn critical_multiplier(
    source_uid: i64,
    target_uid: i64,
    runtime: OriginRuntime<'_>,
    attack_attributes: &[(AttrId, i32)],
) -> i32 {
    let OriginRuntime { managers, pool, .. } = runtime;
    let technique = pool
        .entity(source_uid)
        .zip(pool.entity(target_uid))
        .map(|(source, target)| {
            critical_technique_bonus(managers.catalog(), source, target.level, 12)
        })
        .unwrap_or_default();
    let transient_crit = attack_attributes
        .iter()
        .filter_map(|(attr_id, delta)| (*attr_id == AttrId::CriticalDmg).then_some(*delta))
        .sum::<i32>();
    let multiplier = managers.attribute.get(source_uid, AttrId::CriticalDmg)
        + managers
            .buff
            .fixed_attribute_delta(source_uid, AttrId::CriticalDmg)
        + technique
        + modifiers::dynamic_attribute_delta(
            &managers.buff,
            &managers.hp,
            source_uid,
            AttrId::CriticalDmg,
        )
        + pool.entity(source_uid).map_or(0, |_| {
            modifiers::damage_type_attribute_delta(
                &managers.buff,
                &managers.hp,
                source_uid,
                crate::engine::skill::buff_act::emitter_damage_type::source_type(
                    source_uid, pool, managers,
                ),
                AttrId::CriticalDmg,
            )
        })
        + transient_crit
        - managers.attribute.get(target_uid, AttrId::CriticalDef)
        - modifiers::dynamic_attribute_delta(
            &managers.buff,
            &managers.hp,
            target_uid,
            AttrId::CriticalDef,
        )
        - pool.entity(target_uid).map_or(0, |target| {
            modifiers::damage_type_attribute_delta(
                &managers.buff,
                &managers.hp,
                target_uid,
                target.damage_type,
                AttrId::CriticalDef,
            )
        });
    multiplier.max(0)
}

pub(super) fn buff_group_amount(
    source_uid: i64,
    target_uid: i64,
    runtime: OriginRuntime<'_>,
    attack_attributes: &[(AttrId, i32)],
    is_crit: bool,
    behavior: &ParsedBehavior,
) -> Option<i32> {
    let managers = runtime.managers;
    let [source_mode, raw_attr, rate, buff_group] = behavior.args.as_slice() else {
        return None;
    };
    if *source_mode != 1 || *buff_group <= 0 {
        return None;
    }
    let count = managers.buff.buff_group_amount(target_uid, *buff_group);
    if managers.fight_version() == FightVersion::V7 {
        let attr = AttrId::from_raw(*raw_attr)?;
        let attribute = managers.origin_attribute(source_uid, attr);
        let base = attribute_scaled_damage(attribute, *rate, count);
        let after_crit = if is_crit {
            let multiplier =
                critical_multiplier(source_uid, target_uid, runtime, attack_attributes)
                    .max(MIN_CRITICAL_DAMAGE_MULTIPLIER);
            scale_permille(base, multiplier)
        } else {
            base
        };
        let genesis = genesis_multiplier(managers, source_uid, target_uid, runtime);
        let amount = scale_permille(after_crit, genesis);
        if diagnostics::enabled(TraceArea::Damage) {
            eprintln!(
                "genesis behavior={} source={source_uid} target={target_uid} attribute={attribute} rate={rate} group={buff_group} count={count} base={base} after_crit={after_crit} genesis={genesis} amount={amount}",
                behavior.spec.key.opcode,
            );
        }
        return Some(amount);
    }
    let mut base = behavior.clone();
    base.args = vec![0, *raw_attr, *rate];
    amount(
        source_uid,
        target_uid,
        runtime,
        attack_attributes,
        is_crit,
        &base,
    )
    .map(|amount| attribute_scaled_damage(amount, 1_000, count))
}

pub(super) fn team_attribute_amount(
    source_uid: i64,
    target_uid: i64,
    runtime: OriginRuntime<'_>,
    behavior: &ParsedBehavior,
) -> Option<i32> {
    let managers = runtime.managers;
    let pool = runtime.pool;
    let [source_team, raw_attr, rate] = behavior.args.as_slice() else {
        return None;
    };
    if *source_team != 1 || *rate < 0 {
        return None;
    }
    let attr_id = AttrId::from_raw(*raw_attr)?;
    let basis = pool
        .main_allies(source_uid)
        .iter()
        .map(|entity| i128::from(managers.origin_attribute(entity.uid, attr_id)))
        .sum::<i128>()
        .clamp(0, i128::from(i32::MAX)) as i32;
    let trace = calculate_genesis(DamageFormulaInput::genesis(
        basis,
        *rate,
        genesis_multiplier(managers, source_uid, target_uid, runtime),
    ));
    if diagnostics::enabled(TraceArea::Damage) {
        eprintln!(
            "genesis behavior={} source={source_uid} target={target_uid} team_attr={attr_id:?} basis={basis} trace={trace:?}",
            behavior.spec.key.opcode,
        );
    }
    Some(trace.amount)
}

pub(super) fn genesis_multiplier(
    managers: &BattleManagers,
    source_uid: i64,
    target_uid: i64,
    runtime: OriginRuntime<'_>,
) -> i32 {
    let local = if runtime.performs_extra_action {
        managers
            .buff
            .active_features(&managers.hp)
            .iter()
            .filter(|feature| feature.owner_uid == source_uid)
            .map(|feature| {
                crate::engine::skill::buff_act::extra_action_performer_attribute_delta(
                    feature,
                    AttrId::GenesisDmgBonus,
                    &managers.attribute,
                    &managers.buff,
                    &managers.hp,
                )
            })
            .sum::<i32>()
    } else {
        0
    };
    modifiers::genesis_multiplier(
        managers,
        source_uid,
        target_uid,
        modifiers::GenesisSource::Direct,
    )
    .saturating_add(local)
    .saturating_add(runtime.origin_damage_rate_bonus)
}
