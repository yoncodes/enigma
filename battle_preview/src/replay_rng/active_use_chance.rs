use battle::tooling::{
    replay::{ConditionRandomChoice, ReplayBattle, active_skill_slot},
    scan::SkillEffectCatalog,
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

const PASS: i32 = 0;
const FAIL: i32 = 999;

// One recorded roll per slot-1/2 active cast, in cast order: the mark lands only when the roll passed.
pub(super) fn choices(
    runtime: &ReplayBattle,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<ConditionRandomChoice> {
    let mut choices = observed_choices(
        &catalog.active_use_chance_marks(),
        round,
        |source_uid, skill_id, device| active_skill_slot(runtime, source_uid, skill_id, device),
    );
    choices.extend(observed_skill_id_choices(
        &catalog.active_use_skill_id_chance_marks(),
        round,
    ));
    choices
}

fn observed_skill_id_choices(
    marks: &[(i32, i32, i32, i32)],
    round: &FightRound,
) -> Vec<ConditionRandomChoice> {
    if marks.is_empty() {
        return Vec::new();
    }
    let mut choices = Vec::new();
    for (cast, _) in round.fight_step.iter().flat_map(active_casts) {
        let (Some(source_uid), Some(skill_id)) = (cast.from_id, cast.act_id) else {
            continue;
        };
        for &(reaction, trigger_skill_id, opcode, mark) in marks {
            if skill_id != trigger_skill_id {
                continue;
            }
            choices.push(ConditionRandomChoice {
                skill_id: reaction,
                source_uid,
                opcode,
                roll: if adds_mark(cast, reaction, source_uid, mark) {
                    PASS
                } else {
                    FAIL
                },
            });
        }
    }
    choices
}

fn observed_choices(
    marks: &[(i32, i32, i32)],
    round: &FightRound,
    slot: impl Fn(i64, i32, bool) -> i32,
) -> Vec<ConditionRandomChoice> {
    if marks.is_empty() {
        return Vec::new();
    }
    let mut choices = Vec::new();
    for (cast, device) in round.fight_step.iter().flat_map(active_casts) {
        let (Some(source_uid), Some(skill_id)) = (cast.from_id, cast.act_id) else {
            continue;
        };
        if !matches!(slot(source_uid, skill_id, device), 1 | 2) {
            continue;
        }
        for &(reaction, opcode, mark) in marks {
            choices.push(ConditionRandomChoice {
                skill_id: reaction,
                source_uid,
                opcode,
                roll: if adds_mark(cast, reaction, source_uid, mark) {
                    PASS
                } else {
                    FAIL
                },
            });
        }
    }
    choices
}

fn active_casts(step: &FightStep) -> Vec<(&FightStep, bool)> {
    if step.from_id.is_none_or(|uid| uid == 0) || step.card_index.is_none_or(|index| index <= 0) {
        return Vec::new();
    }
    if step.act_type == Some(ActType::Device as i32) && step.act_id.unwrap_or_default() == 0 {
        super::conduit_aim::device_casts(step)
            .map(|cast| (cast, true))
            .collect()
    } else if step.act_type == Some(ActType::Skill as i32) {
        vec![(step, false)]
    } else {
        Vec::new()
    }
}

fn adds_mark(cast: &FightStep, reaction: i32, source_uid: i64, mark: i32) -> bool {
    cast.act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .filter(|child| {
            child.act_type == Some(ActType::Skill as i32)
                && child.act_id == Some(reaction)
                && child.from_id == Some(source_uid)
        })
        .flat_map(|child| &child.act_effect)
        .any(|effect| {
            (effect.effect_type == Some(EffectType::Buffadd as i32)
                || effect.effect_type == Some(EffectType::Buffupdate as i32))
                && effect
                    .buff
                    .as_ref()
                    .is_some_and(|buff| buff.buff_id == Some(mark))
        })
}

#[cfg(test)]
#[path = "active_use_chance/tests.rs"]
mod tests;
