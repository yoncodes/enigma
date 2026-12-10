use super::*;

pub fn resolve_additional_damage_command(
    request: DamageRequest<'_>,
    runtime: DamageRuntime<'_>,
    formula: DamageFormula,
    attack_replacement: Option<crate::engine::skill::buff_act::AttackReplacement>,
    credited_source_uid: i64,
    assassinate: bool,
    origin: CommandOrigin,
) -> Option<HpCommand> {
    let resolved = resolve_additional_damage_result(
        request,
        runtime,
        formula,
        attack_replacement,
        credited_source_uid,
    )?;
    Some(HpCommand::Damage(HpDamage {
        origin,
        source_uid: resolved.source_uid,
        target_uid: resolved.target_uid,
        amount: resolved.amount,
        config_effect: -1,
        effect_kind: if resolved.hurt.is_crit {
            DamageEffectKind::Critical
        } else {
            DamageEffectKind::Normal
        },
        typed_attack: None,
        assassinate,
        ignore_riposte: false,
        hurt: resolved.hurt,
        leech: None,
    }))
}

#[derive(Clone, Copy)]
pub struct ProportionalAdditionalDamageRequest {
    pub main: HpDamage,
    pub main_fraction: Option<DamageFraction>,
    pub rate: i32,
    pub main_rate: i32,
    pub credited_source_uid: i64,
    pub force_career_restraint: bool,
    pub assassinate: bool,
    pub origin: CommandOrigin,
}

pub fn resolve_proportional_additional_damage_command(
    request: ProportionalAdditionalDamageRequest,
    runtime: DamageRuntime<'_>,
) -> Option<HpCommand> {
    let ProportionalAdditionalDamageRequest {
        main,
        main_fraction,
        rate,
        main_rate,
        credited_source_uid,
        force_career_restraint,
        assassinate,
        origin,
    } = request;
    if main.amount <= 0 || rate <= 0 || main_rate <= 0 || credited_source_uid == 0 {
        return None;
    }
    let amount = if let Some(fraction) = main_fraction {
        let (numerator, denominator) = crate::engine::damage::pipeline::multiply_reduced_fraction(
            (fraction.numerator, fraction.denominator),
            (i128::from(rate), i128::from(main_rate)),
        );
        (numerator / denominator).clamp(0, i128::from(i32::MAX)) as i32
    } else {
        (i64::from(main.amount) * i64::from(rate) / i64::from(main_rate))
            .clamp(0, i64::from(i32::MAX)) as i32
    };
    let credited_source = runtime.pool.entity(credited_source_uid)?;
    let target = runtime.pool.entity(main.target_uid)?;
    let active_features = runtime.buffs.active_features(runtime.hp);
    let career_restraint = force_career_restraint
        || active_features
            .iter()
            .filter(|feature| feature.owner_uid == credited_source_uid)
            .any(crate::engine::skill::buff_act::forces_career_restraint)
        || restrains_target_either(
            runtime.pool.catalog(),
            attack_career(credited_source, None, &active_features),
            None,
            target,
        );
    (amount > 0).then_some(HpCommand::Damage(HpDamage {
        origin,
        source_uid: credited_source_uid,
        target_uid: main.target_uid,
        amount,
        config_effect: -1,
        effect_kind: if main.hurt.is_crit {
            DamageEffectKind::Critical
        } else {
            DamageEffectKind::Normal
        },
        typed_attack: None,
        assassinate,
        ignore_riposte: main.ignore_riposte,
        hurt: HurtInfoData {
            from_uid: credited_source_uid,
            is_crit: main.hurt.is_crit,
            career_restraint,
            reduce_hp: 0,
            effect_id: 0,
            skill_id: 0,
            damage_from: HurtDamageFromType::Additional,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: if main.hurt.is_crit {
                EffectType::Additionaldamagecrit as i32
            } else {
                EffectType::Additionaldamage as i32
            },
            display_amount: None,
        },
        leech: None,
    }))
}

struct ResolvedAdditionalDamage {
    source_uid: i64,
    target_uid: i64,
    amount: i32,
    hurt: HurtInfoData,
}

fn resolve_additional_damage_result(
    request: DamageRequest<'_>,
    runtime: DamageRuntime<'_>,
    formula: DamageFormula,
    attack_replacement: Option<crate::engine::skill::buff_act::AttackReplacement>,
    credited_source_uid: i64,
) -> Option<ResolvedAdditionalDamage> {
    let DamageRequest {
        target_uid,
        is_crit,
        ..
    } = request;
    if attack_replacement.is_some_and(|replacement| {
        !matches!(
            replacement.formula,
            crate::engine::damage::DamageFormula::AdditionalDamage
                | crate::engine::damage::DamageFormula::CreditedSourceAdditional
                | crate::engine::damage::DamageFormula::AttributeReplacementAdditional
                | crate::engine::damage::DamageFormula::MaxHpAdditionalDamage
        )
    }) {
        return None;
    }
    let amount =
        additional_replaced_attack_damage_amount(request, runtime, formula, attack_replacement);
    let source = runtime.pool.entity(credited_source_uid)?;
    let target = runtime.pool.entity(target_uid)?;
    let active_features = runtime.buffs.active_features(runtime.hp);
    let career_restraint = formula.rules().applies_career
        && (request.force_career_restraint
            || restrains_target_either(
                runtime.pool.catalog(),
                attack_career(source, request.attack_career, &active_features),
                request.additional_attack_career,
                target,
            ));
    (amount > 0).then_some(ResolvedAdditionalDamage {
        source_uid: credited_source_uid,
        target_uid,
        amount,
        hurt: HurtInfoData {
            from_uid: credited_source_uid,
            is_crit,
            career_restraint,
            reduce_hp: 0,
            effect_id: 0,
            skill_id: 0,
            damage_from: HurtDamageFromType::Additional,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: if is_crit {
                EffectType::Additionaldamagecrit as i32
            } else {
                EffectType::Additionaldamage as i32
            },
            display_amount: None,
        },
    })
}

fn additional_replaced_attack_damage_amount(
    request: DamageRequest<'_>,
    runtime: DamageRuntime<'_>,
    formula: DamageFormula,
    attack_replacement: Option<crate::engine::skill::buff_act::AttackReplacement>,
) -> i32 {
    let DamageRequest {
        source_uid,
        target_uid,
        ..
    } = request;
    let DamageRuntime { pool, .. } = runtime;
    let Some(source) = pool.entity(source_uid) else {
        return 0;
    };
    let Some(target) = pool.entity(target_uid) else {
        return 0;
    };
    let (base_rate, added_rate) = composed_damage_rates(request.rate, request.rate_terms);
    let formula = attack_replacement
        .map(|replacement| replacement.formula)
        .unwrap_or(formula);
    let (_, damage) = direct_damage(
        request,
        runtime,
        source,
        target,
        DirectOptions {
            base_rate,
            added_rate,
            formula,
            attack_replacement,
        },
    );
    damage.amount
}
