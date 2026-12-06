use std::collections::BTreeMap;

use battle::tooling::{replay::ConditionRandomChoice, scan::SkillEffectCatalog};
use sonettobuf::{FightRound, FightStep, fight_step::ActType};

pub(super) fn choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<ConditionRandomChoice> {
    let mut observed = BTreeMap::new();
    for step in &round.fight_step {
        collect(catalog, step, &mut observed);
    }
    observed
        .into_iter()
        .filter_map(|((skill_id, source_uid, opcode), count)| {
            (count == 1).then_some(ConditionRandomChoice {
                skill_id,
                source_uid,
                opcode,
                roll: 0,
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
