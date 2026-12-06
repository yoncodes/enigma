use battle::tooling::{
    conduit_ex_point_overflow_bank_act, conduit_ex_point_type,
    replay::{ConditionOutcomes, ConditionRandomChoice},
    scan::{
        SetupStage, SkillEffectCatalog,
        condition_registry::{SetupMultiplicity, find_key},
    },
};
use sonettobuf::{ActEffect, FightEntityInfo, FightRound, FightStep, effect_type_enum::EffectType};

mod owned;
mod round_start;
pub(super) use owned::opening_outcomes;
pub(super) use round_start::round_start_outcomes;

const PASS: i32 = 0;
const FAIL: i32 = 999;

pub(super) fn opening_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<ConditionRandomChoice> {
    observed_opening_choices(&catalog.random_self_conduit_ex_point_skills(), round)
}

struct Grant {
    skill_id: i32,
    opcode: i32,
    amount: i32,
    multiplicity: SetupMultiplicity,
}

impl Grant {
    fn count(&self, entity: &FightEntityInfo, version_seven: bool) -> usize {
        let count = entity
            .passive_skill
            .iter()
            .filter(|&&id| id == self.skill_id)
            .count();
        if version_seven && self.multiplicity == SetupMultiplicity::PerOwnedPassiveV7 {
            count
        } else {
            count.min(1)
        }
    }

    fn outcomes(&self, source_uid: i64, passes: usize, count: usize) -> ConditionOutcomes {
        ConditionOutcomes {
            skill_id: self.skill_id,
            source_uid,
            opcode: self.opcode,
            passes,
            misses: count - passes,
        }
    }
}

fn configured_grants(catalog: &SkillEffectCatalog) -> impl Iterator<Item = Grant> {
    catalog
        .random_self_conduit_ex_point_skills()
        .into_iter()
        .filter_map(|(skill_id, opcode)| {
            let mut slots = catalog.get(skill_id)?.slots.iter().filter_map(|slot| {
                let key = slot
                    .setup_keys(SetupStage::RoundStartCondition, 101)
                    .into_iter()
                    .find(|key| key.opcode == opcode)?;
                let definition = find_key(key.opcode, key.type_name)?;
                let amount = slot.behavior.arg(0)?;
                (amount > 0).then_some(Grant {
                    skill_id,
                    opcode,
                    amount,
                    multiplicity: definition.setup_multiplicity,
                })
            });
            let (Some(grant), None) = (slots.next(), slots.next()) else {
                return None;
            };
            Some(grant)
        })
}

fn observed_opening_choices(
    skills: &[(i32, i32)],
    round: &FightRound,
) -> Vec<ConditionRandomChoice> {
    if skills.is_empty() {
        return Vec::new();
    }
    let sources = conduit_holders(round);
    let granted = round
        .fight_step
        .iter()
        .find_map(granted_uids)
        .unwrap_or_default();
    let mut choices = Vec::new();
    for &(skill_id, opcode) in skills {
        for &source_uid in &sources {
            choices.push(ConditionRandomChoice {
                skill_id,
                source_uid,
                opcode,
                roll: if granted.contains(&source_uid) {
                    PASS
                } else {
                    FAIL
                },
            });
        }
    }
    choices
}

fn conduit_holders(round: &FightRound) -> Vec<i64> {
    round
        .ex_point_info
        .iter()
        .filter(|info| info.ex_point_type == Some(conduit_ex_point_type()))
        .filter_map(|info| info.uid)
        .collect()
}

fn granted_uids(step: &FightStep) -> Option<Vec<i64>> {
    if step.act_effect.is_empty() {
        return None;
    }
    step.act_effect
        .iter()
        .map(|effect| granted_uid(effect.fight_step.as_ref()?))
        .collect()
}

fn granted_uid(child: &FightStep) -> Option<i64> {
    if child.act_id.unwrap_or_default() != 0 || child.from_id.unwrap_or_default() != 0 {
        return None;
    }
    let mut receipts = child.act_effect.iter().map(receipt_uid);
    let uid = receipts.next()??;
    receipts.all(|receipt| receipt == Some(uid)).then_some(uid)
}

fn receipt_uid(effect: &ActEffect) -> Option<i64> {
    let Some(bank) = &effect.fight_step else {
        return (effect.effect_type == Some(EffectType::Expointchange as i32)
            && effect.effect_num.unwrap_or_default() > 0)
            .then_some(effect.target_id)
            .flatten();
    };
    bank_receipt_uid(bank)
}

fn bank_receipt_uid(bank: &FightStep) -> Option<i64> {
    let [marker] = bank.act_effect.as_slice() else {
        return None;
    };
    let uid = bank_marker_uid(marker)?;
    if bank.act_id.unwrap_or_default() != 0
        || bank.from_id != Some(uid)
        || bank.to_id.is_some_and(|target| target != uid)
    {
        return None;
    }
    Some(uid)
}

fn bank_marker_uid(marker: &ActEffect) -> Option<i64> {
    (marker.effect_type == Some(EffectType::Buffactinfoupdate as i32)
        && marker.buff_act_info.as_ref().and_then(|info| info.act_id)
            == Some(conduit_ex_point_overflow_bank_act()))
    .then_some(marker.target_id)
    .flatten()
}

#[cfg(test)]
#[path = "conduit_ex_point_rolls/tests.rs"]
mod tests;
