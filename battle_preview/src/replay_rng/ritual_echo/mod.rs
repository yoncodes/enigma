use std::collections::{BTreeMap, BTreeSet};

use battle::tooling::{
    replay::{ReplayBattle, SkillRequest, UltimateRepeatTargets},
    scan::SkillEffectCatalog,
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

#[derive(Clone, Copy)]
struct Member {
    team: i32,
    ultimate: i32,
}

pub(super) fn choices(
    runtime: &ReplayBattle,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<UltimateRepeatTargets> {
    let members = round
        .ex_point_info
        .iter()
        .filter_map(|info| {
            let uid = info.uid?;
            let entity = runtime.entity_info(uid)?;
            if info.current_hp? <= 0 || entity.current_hp? <= 0 || entity.position? <= 0 {
                return None;
            }
            Some((
                uid,
                Member {
                    team: entity.team_type?,
                    ultimate: entity.ex_skill.unwrap_or_default(),
                },
            ))
        })
        .collect();
    observed_choices(catalog, round, &members)
}

fn observed_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    members: &BTreeMap<i64, Member>,
) -> Vec<UltimateRepeatTargets> {
    let mut casts = BTreeMap::new();
    let mut changed_roster = BTreeSet::new();
    for step in round.fight_step.iter().chain(&round.next_round_begin_step) {
        collect_roster_changes(step, &mut changed_roster);
    }
    for step in &round.fight_step {
        visit(catalog, step, false, members, &mut casts);
    }
    casts
        .into_values()
        .flatten()
        .filter(|choice| {
            choice
                .candidates
                .iter()
                .all(|uid| !changed_roster.contains(uid))
        })
        .collect()
}

fn collect_roster_changes(step: &FightStep, changed: &mut BTreeSet<i64>) {
    for effect in &step.act_effect {
        if matches!(
            effect
                .effect_type
                .and_then(|kind| EffectType::try_from(kind).ok()),
            Some(EffectType::Dead | EffectType::Changehero | EffectType::Monsterchange)
        ) {
            changed.extend(effect.target_id);
            changed.extend(effect.entity.as_ref().and_then(|entity| entity.uid));
        }
        if let Some(child) = &effect.fight_step {
            collect_roster_changes(child, changed);
        }
    }
}

fn visit(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    repeated: bool,
    members: &BTreeMap<i64, Member>,
    casts: &mut BTreeMap<i64, Option<UltimateRepeatTargets>>,
) {
    if !repeated
        && let Some(source_uid) = step.from_id
        && let Some(member) = members.get(&source_uid)
        && member.ultimate > 0
        && step.act_type == Some(ActType::Skill as i32)
        && step.act_id == Some(member.ultimate)
    {
        let mut recasts = children(step).filter(|child| is_repeat(catalog, step, child));
        let choice = match (recasts.next(), recasts.next()) {
            (Some(reaction), None) => observed_recast(step, reaction, member.team, members),
            _ => None,
        };
        casts
            .entry(source_uid)
            .and_modify(|entry| *entry = None)
            .or_insert(choice);
    }

    for child in children(step) {
        if is_repeat(catalog, step, child) {
            for recast in children(child) {
                let repeats_cause = recast.from_id == step.from_id && recast.act_id == step.act_id;
                visit(catalog, recast, repeats_cause, members, casts);
            }
        } else {
            visit(catalog, child, false, members, casts);
        }
    }
}

fn is_repeat(catalog: &SkillEffectCatalog, cause: &FightStep, reaction: &FightStep) -> bool {
    reaction.act_type == Some(ActType::Skill as i32)
        && reaction.from_id == cause.from_id
        && reaction.to_id == cause.to_id
        && reaction
            .act_id
            .is_some_and(|skill_id| catalog.is_ultimate_repeat(skill_id))
}

fn observed_recast(
    cause: &FightStep,
    reaction: &FightStep,
    team: i32,
    members: &BTreeMap<i64, Member>,
) -> Option<UltimateRepeatTargets> {
    let candidates = members
        .iter()
        .filter_map(|(&uid, member)| (member.team == team).then_some(uid))
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    let selected = children(reaction)
        .map(|child| {
            let uid = child.to_id?;
            (child.act_type == Some(ActType::Skill as i32)
                && child.from_id == cause.from_id
                && child.act_id == cause.act_id
                && candidates.contains(&uid)
                && seen.insert(uid))
            .then_some(uid)
        })
        .collect::<Option<Vec<_>>>()?;
    if selected.is_empty() {
        return None;
    }
    Some(UltimateRepeatTargets {
        rule: SkillRequest {
            skill_id: reaction.act_id?,
            source_uid: cause.from_id?,
        },
        cause_skill_id: cause.act_id?,
        candidates,
        selected,
    })
}

fn children(step: &FightStep) -> impl Iterator<Item = &FightStep> {
    step.act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
}

#[cfg(test)]
mod tests;
