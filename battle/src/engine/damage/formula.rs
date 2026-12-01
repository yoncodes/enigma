#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum DamageFormula {
    StandardSkill,
    AdditionalDamage,
    ResolvedHitProportionalAdditional,
    CreditedSourceAdditional,
    AttributeReplacementAdditional,
    MaxHpAdditionalDamage,
    AttributeReplacement,
    HpSkillDamage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageFormulaRules {
    pub applies_career: bool,
    pub applies_target_base_critical_defense: bool,
    pub applies_target_buff_critical_defense: bool,
    pub includes_trigger_history: bool,
    pub combines_action_with_might: bool,
    pub nets_final_damage_in_regular: bool,
    pub truncates_signed_defense_rate_delta: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeadlyPoisonFormulaInput {
    pub source_attack: i32,
    pub base_rate: i32,
    pub stacks: i32,
    pub compound_count: i32,
    pub compound_rate: i32,
}

impl DamageFormula {
    pub const fn rules(self) -> DamageFormulaRules {
        match self {
            Self::AdditionalDamage | Self::ResolvedHitProportionalAdditional => {
                DamageFormulaRules {
                    applies_career: false,
                    applies_target_base_critical_defense: true,
                    applies_target_buff_critical_defense: true,
                    includes_trigger_history: false,
                    combines_action_with_might: false,
                    nets_final_damage_in_regular: false,
                    truncates_signed_defense_rate_delta: false,
                }
            }
            Self::CreditedSourceAdditional => DamageFormulaRules {
                applies_career: true,
                applies_target_base_critical_defense: true,
                applies_target_buff_critical_defense: true,
                includes_trigger_history: false,
                combines_action_with_might: false,
                nets_final_damage_in_regular: false,
                truncates_signed_defense_rate_delta: false,
            },
            Self::AttributeReplacementAdditional => DamageFormulaRules {
                applies_career: true,
                applies_target_base_critical_defense: true,
                applies_target_buff_critical_defense: true,
                includes_trigger_history: true,
                combines_action_with_might: false,
                nets_final_damage_in_regular: false,
                truncates_signed_defense_rate_delta: false,
            },
            Self::MaxHpAdditionalDamage => DamageFormulaRules {
                applies_career: true,
                applies_target_base_critical_defense: true,
                applies_target_buff_critical_defense: false,
                includes_trigger_history: false,
                combines_action_with_might: false,
                nets_final_damage_in_regular: true,
                truncates_signed_defense_rate_delta: false,
            },
            Self::AttributeReplacement => DamageFormulaRules {
                applies_career: true,
                applies_target_base_critical_defense: true,
                applies_target_buff_critical_defense: true,
                includes_trigger_history: true,
                combines_action_with_might: true,
                nets_final_damage_in_regular: false,
                truncates_signed_defense_rate_delta: false,
            },
            Self::StandardSkill => DamageFormulaRules {
                applies_career: true,
                applies_target_base_critical_defense: true,
                applies_target_buff_critical_defense: true,
                includes_trigger_history: true,
                combines_action_with_might: false,
                nets_final_damage_in_regular: false,
                truncates_signed_defense_rate_delta: true,
            },
            Self::HpSkillDamage => DamageFormulaRules {
                applies_career: true,
                applies_target_base_critical_defense: true,
                applies_target_buff_critical_defense: true,
                includes_trigger_history: true,
                combines_action_with_might: false,
                nets_final_damage_in_regular: false,
                truncates_signed_defense_rate_delta: false,
            },
        }
    }

    pub const fn compose_might_and_action(self, might: i32, action: i32) -> (i32, i32) {
        if self.rules().combines_action_with_might {
            (might.saturating_add(action).saturating_sub(1000), 1000)
        } else {
            (might, action)
        }
    }

    pub const fn split_final_damage(self, delta: i32) -> (i32, i32) {
        if self.rules().nets_final_damage_in_regular {
            (delta, 0)
        } else {
            (0, delta)
        }
    }
}

pub fn attribute_scaled_damage(attribute: i32, rate: i32, stacks: i32) -> i32 {
    scale_permille_stacks(attribute, rate, stacks)
}

pub fn scale_permille(value: i32, rate: i32) -> i32 {
    scale_permille_stacks(value, rate, 1)
}

pub fn scale_permille_stacks(value: i32, rate: i32, stacks: i32) -> i32 {
    clamp_i32(
        i128::from(value.max(0)) * i128::from(rate.max(0)) * i128::from(stacks.max(0)) / 1_000,
    )
}

pub fn deadly_poison_damage(input: DeadlyPoisonFormulaInput) -> i32 {
    let base = attribute_scaled_damage(input.source_attack, input.base_rate, input.stacks);
    deadly_poison_compound(base, input.compound_count, input.compound_rate)
}

pub(crate) fn deadly_poison_compound(base: i32, count: i32, rate: i32) -> i32 {
    let compound_multiplier = 1_000_i128 + i128::from(count.max(0)) * i128::from(rate.max(0));
    clamp_i32(i128::from(base) * compound_multiplier / 1_000)
}

pub fn butterfly_damage(
    recorded_damage: i32,
    base_rate: i32,
    gauge_raw: i32,
    raw_step: i32,
    rate_per_step: i32,
    raw_cap: i32,
) -> i32 {
    if raw_step <= 0 || raw_cap < 0 {
        return 0;
    }
    let rate = base_rate.max(0).saturating_add(
        (gauge_raw.clamp(0, raw_cap) / raw_step).saturating_mul(rate_per_step.max(0)),
    );
    attribute_scaled_damage(recorded_damage, rate, 1)
}

pub(super) fn scaled_butterfly_damage(
    recorded_damage: i32,
    base_rate: i32,
    gauge_raw: i32,
    raw_step: i32,
    rate_per_step: i32,
    raw_cap: i32,
) -> i32 {
    if raw_step <= 0 || raw_cap < 0 {
        return 0;
    }
    let step = i128::from(raw_step);
    let gauge = i128::from(gauge_raw.clamp(0, raw_cap));
    let rate = i128::from(base_rate.max(0)) * step + gauge * i128::from(rate_per_step.max(0));
    clamp_i32(i128::from(recorded_damage.max(0)) * rate / (1_000 * step))
}

fn clamp_i32(value: i128) -> i32 {
    value.clamp(0, i128::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests;
