use std::collections::BTreeMap;

use battle::tooling::{
    replay::{
        ConditionRandomChoice, PreviousCardRepeatRoll, ReplayBattle, SkillRequest,
        active_skill_slot, authored_skill_rank, loaded_passive_skills, previous_card_repeat_rule,
    },
    scan::SkillEffectCatalog,
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

pub(super) fn choices(
    runtime: &ReplayBattle,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<PreviousCardRepeatRoll> {
    let mut observed = BTreeMap::new();
    for cast in &round.fight_step {
        let Some((action, card_index)) = active_incantation(runtime, cast) else {
            continue;
        };
        let choice = observed_choice(runtime, catalog, round, cast, action, card_index);
        observed
            .entry((action.source_uid, card_index))
            .and_modify(|entry| *entry = None)
            .or_insert(choice);
    }
    observed.into_values().flatten().collect()
}

fn active_incantation(runtime: &ReplayBattle, cast: &FightStep) -> Option<(SkillRequest, i32)> {
    let source_uid = cast.from_id?;
    let skill_id = cast.act_id?;
    let card_index = cast.card_index?;
    let slot = active_skill_slot(runtime, source_uid, skill_id, false);
    if cast.act_type != Some(ActType::Skill as i32)
        || card_index <= 0
        || !(matches!(slot, 1 | 2) || (slot < 0 && authored_skill_rank(skill_id) > 0))
    {
        return None;
    }
    Some((
        SkillRequest {
            source_uid,
            skill_id,
        },
        card_index,
    ))
}

fn observed_choice(
    runtime: &ReplayBattle,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    cast: &FightStep,
    action: SkillRequest,
    card_index: i32,
) -> Option<PreviousCardRepeatRoll> {
    let entity = runtime.entity_info(action.source_uid)?;
    if entity.team_type != Some(1)
        || entity.current_hp? <= 0
        || round
            .fight_step
            .iter()
            .any(|step| roster_changed(step, action.source_uid))
    {
        return None;
    }
    let rank = authored_skill_rank(action.skill_id);
    let mut rules = loaded_passive_skills(runtime, action.source_uid)
        .iter()
        .filter_map(|&id| {
            let (opcode, ranks) = previous_card_repeat_rule(catalog, id)?;
            ranks.contains(&rank).then_some((id, opcode))
        });
    let (skill_id, opcode) = rules.next().filter(|_| rules.next().is_none())?;
    let repeated = observed_repeat(cast, skill_id)?;
    if !repeated
        && round.fight_step.iter().any(|step| {
            let is_other_active_incantation = !std::ptr::eq(step, cast)
                && active_incantation(runtime, step)
                    .is_some_and(|(other, _)| other.source_uid == action.source_uid);
            !is_other_active_incantation && contains_reaction(step, action.source_uid, skill_id)
        })
    {
        return None;
    }
    Some(PreviousCardRepeatRoll {
        action,
        card_index,
        reaction: ConditionRandomChoice {
            skill_id,
            source_uid: action.source_uid,
            opcode,
            roll: if repeated { 0 } else { 999 },
        },
    })
}

fn observed_repeat(cast: &FightStep, reaction_id: i32) -> Option<bool> {
    let source_uid = cast.from_id?;
    let mut reactions = children(cast).filter(|step| is_skill(step, source_uid, reaction_id));
    let Some(reaction) = reactions.next() else {
        return Some(false);
    };
    if reactions.next().is_some() {
        return None;
    }
    let mut recasts = children(reaction).filter(|step| {
        step.from_id == cast.from_id
            && step.act_id == cast.act_id
            && step.act_type == Some(ActType::Skill as i32)
            && step.card_index.unwrap_or_default() == 0
    });
    (recasts.next().is_some() && recasts.next().is_none()).then_some(true)
}

fn roster_changed(step: &FightStep, source_uid: i64) -> bool {
    step.act_effect.iter().any(|effect| {
        matches!(
            effect
                .effect_type
                .and_then(|value| EffectType::try_from(value).ok()),
            Some(EffectType::Dead | EffectType::Changehero | EffectType::Monsterchange)
        ) && (effect.target_id == Some(source_uid)
            || effect.entity.as_ref().and_then(|entity| entity.uid) == Some(source_uid))
    }) || children(step).any(|child| roster_changed(child, source_uid))
}

fn contains_reaction(step: &FightStep, source_uid: i64, skill_id: i32) -> bool {
    is_skill(step, source_uid, skill_id)
        || children(step).any(|child| contains_reaction(child, source_uid, skill_id))
}

fn is_skill(step: &FightStep, source_uid: i64, skill_id: i32) -> bool {
    step.act_type == Some(ActType::Skill as i32)
        && step.from_id == Some(source_uid)
        && step.act_id == Some(skill_id)
}

fn children(step: &FightStep) -> impl Iterator<Item = &FightStep> {
    step.act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
}

#[cfg(test)]
#[path = "previous_card_repeat/tests.rs"]
mod tests;
