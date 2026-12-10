use battle::tooling::{replay::ConditionRandomChoice, scan::SkillEffectCatalog};
use sonettobuf::{FightRound, FightStep};

const PASS: i32 = 0;
const FAIL: i32 = 999;

// These reactions publish their cast step even when it changes nothing, so a step means a pass.
pub(super) fn choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<ConditionRandomChoice> {
    observed_choices(&catalog.random_shown_cast_skills(), round)
}

fn observed_choices(skills: &[(i32, i32)], round: &FightRound) -> Vec<ConditionRandomChoice> {
    if skills.is_empty() {
        return Vec::new();
    }
    let mut casts = Vec::new();
    for step in &round.fight_step {
        collect_casts(step, &mut casts);
    }
    let mut sources = round
        .ex_point_info
        .iter()
        .filter_map(|info| info.uid)
        .collect::<Vec<_>>();
    sources.sort_unstable();
    sources.dedup();
    let mut choices = Vec::new();
    for &(skill_id, opcode) in skills {
        for &source_uid in &sources {
            choices.push(ConditionRandomChoice {
                skill_id,
                source_uid,
                opcode,
                roll: if casts.contains(&(skill_id, source_uid)) {
                    PASS
                } else {
                    FAIL
                },
            });
        }
    }
    choices
}

fn collect_casts(step: &FightStep, casts: &mut Vec<(i32, i64)>) {
    if let (Some(act_id), Some(from_id)) = (step.act_id, step.from_id) {
        casts.push((act_id, from_id));
    }
    for effect in &step.act_effect {
        if let Some(child) = effect.fight_step.as_ref() {
            collect_casts(child, casts);
        }
    }
}

#[cfg(test)]
#[path = "shown_cast_rolls/tests.rs"]
mod tests;
