use super::*;
use crate::engine::damage::{DamagePrecision, calculate_with_trace};
use crate::engine::fight::versions::FightVersion;

fn legacy_damage(input: DamageInputs) -> i32 {
    calculate_with_trace(input, FightVersion::V6, DamagePrecision::default()).amount
}

#[test]
fn fractional_minimum_is_limited_to_standard_skills() {
    assert_eq!(
        minimum_damage_for_direct_formula(DamageFormula::StandardSkill, 894),
        MinimumDamage::AttackTenth
    );
    for formula in [
        DamageFormula::AdditionalDamage,
        DamageFormula::ResolvedHitProportionalAdditional,
        DamageFormula::CreditedSourceAdditional,
        DamageFormula::AttributeReplacementAdditional,
        DamageFormula::MaxHpAdditionalDamage,
        DamageFormula::AttributeReplacement,
        DamageFormula::HpSkillDamage,
    ] {
        assert_eq!(
            minimum_damage_for_direct_formula(formula, 894),
            MinimumDamage::Absolute(89)
        );
    }
}

#[test]
fn standard_critical_hit_preserves_the_version_seven_minimum() {
    let formula = DamageFormula::StandardSkill;
    let input = DamageInputs {
        kind: DamageKind::Reality,
        attack: 1_988,
        defense: 1_400,
        defense_multiplier: 1_300,
        minimum: minimum_damage_for_direct_formula(formula, 1_988),
        base_rate: 3_000,
        career: 1_300,
        regular: 1_757,
        might: 1_230,
        crit_multiplier: 1_867,
        is_crit: true,
        ..DamageInputs::genesis(0, 0, 1_000)
    };

    for (version, expected) in [(FightVersion::V7, 3_129), (FightVersion::V6, 3_116)] {
        let trace = calculate_with_trace(
            input,
            version,
            DamagePrecision {
                critical_remainder: 750,
                truncates_signed_defense_rate_delta: formula
                    .rules()
                    .truncates_signed_defense_rate_delta,
                ..DamagePrecision::default()
            },
        );
        assert_eq!(trace.amount, expected);
    }
}

#[test]
fn formula_truncates_once_then_applies_crit() {
    let inputs = DamageInputs {
        kind: DamageKind::Reality,
        attack: 1380,
        defense: 200,
        defense_multiplier: 1000,
        penetration: 0,
        minimum: MinimumDamage::Absolute(138),
        base_rate: 4500,
        added_rate: 0,
        career: 1300,
        regular: 300,
        attack_local: 1000,
        might: 1162,
        action: 1000,
        genesis: 1000,
        final_rate: 1000,
        poison_multiplier: None,
        crit_multiplier: 1850,
        is_crit: true,
    };

    assert_eq!(legacy_damage(inputs), 4451);
    assert_eq!(
        legacy_damage(DamageInputs {
            is_crit: false,
            ..inputs
        }),
        2406
    );
}
#[test]
fn attack_local_bonus_is_a_separate_multiplier() {
    let base = DamageInputs {
        kind: DamageKind::Reality,
        attack: 1380,
        defense: 200,
        defense_multiplier: 1000,
        penetration: 0,
        minimum: MinimumDamage::Absolute(138),
        base_rate: 1000,
        added_rate: 0,
        career: 1300,
        regular: 300,
        attack_local: 1000,
        might: 1000,
        action: 1000,
        genesis: 1000,
        final_rate: 1000,
        poison_multiplier: None,
        crit_multiplier: 2126,
        is_crit: true,
    };

    assert_eq!(legacy_damage(base), 978);
    assert_eq!(
        legacy_damage(DamageInputs {
            attack_local: 1500,
            ..base
        }),
        1467
    );
}
