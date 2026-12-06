use std::collections::BTreeMap;

mod closed_boundary;

use battle::tooling::{
    replay::{ConditionRandomChoice, ReplayBattle},
    scan::SkillEffectCatalog,
};
use sonettobuf::{FightRound, FightStep, fight_step::ActType};

pub(super) fn replay_choices(
    runtime: &ReplayBattle,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<ConditionRandomChoice> {
    let mut observed = observed_casts(catalog, round);
    for owner_uid in closed_boundary::witnessed_owners(runtime, round) {
        for (skill_id, opcode) in runtime.round_end_ultimate_checks(owner_uid) {
            observed.entry((skill_id, owner_uid, opcode)).or_insert(0);
        }
    }
    outcomes(observed)
}

fn observed_casts(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> BTreeMap<(i32, i64, i32), usize> {
    let mut observed = BTreeMap::new();
    for step in &round.fight_step {
        collect(catalog, step, &mut observed);
    }
    observed
}

fn outcomes(observed: BTreeMap<(i32, i64, i32), usize>) -> Vec<ConditionRandomChoice> {
    observed
        .into_iter()
        .filter_map(|((skill_id, source_uid, opcode), count)| {
            let roll = match count {
                0 => 999,
                1 => 0,
                _ => return None,
            };
            Some(ConditionRandomChoice {
                skill_id,
                source_uid,
                opcode,
                roll,
            })
        })
        .collect()
}

fn collect(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    observed: &mut BTreeMap<(i32, i64, i32), usize>,
) {
    if step.act_type == Some(ActType::Skill as i32)
        && let Some(source_uid) = step.from_id.filter(|uid| *uid != 0)
        && step.to_id == Some(source_uid)
        && let Some(skill_id) = step.act_id
        && let Some(opcode) = catalog.round_end_ultimate_chance(skill_id)
    {
        *observed.entry((skill_id, source_uid, opcode)).or_default() += 1;
    }
    for effect in &step.act_effect {
        if let Some(child) = &effect.fight_step {
            collect(catalog, child, observed);
        }
    }
}

#[cfg(test)]
#[path = "round_end_ultimate/tests.rs"]
mod tests;
