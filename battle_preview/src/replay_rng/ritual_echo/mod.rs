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
    echo: Option<i32>,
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
            let mut echoes = entity
                .passive_skill
                .iter()
                .copied()
                .filter(|&skill_id| catalog.is_ultimate_repeat(skill_id));
            let echo = echoes.next().filter(|_| echoes.next().is_none());
            Some((
                uid,
                Member {
                    team: entity.team_type?,
                    ultimate: entity.ex_skill.unwrap_or_default(),
                    echo,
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
    let mut context = Context::default();
    for step in round.fight_step.iter().chain(&round.next_round_begin_step) {
        context.collect(catalog, step);
    }
    for step in &round.fight_step {
        visit(catalog, step, Location::Root, members, &mut casts);
    }
    casts
        .into_values()
        .flatten()
        .filter(|choice| {
            choice
                .candidates
                .iter()
                .all(|uid| !context.changed_roster.contains(uid))
                && (!choice.selected.is_empty()
                    || !context.echo_sources.contains(&choice.rule.source_uid))
        })
        .collect()
}

#[derive(Default)]
struct Context {
    changed_roster: BTreeSet<i64>,
    echo_sources: BTreeSet<i64>,
}

impl Context {
    fn collect(&mut self, catalog: &SkillEffectCatalog, step: &FightStep) {
        if step.act_type == Some(ActType::Skill as i32)
            && let Some(source) = step.from_id
            && step
                .act_id
                .is_some_and(|skill| catalog.is_ultimate_repeat(skill))
        {
            self.echo_sources.insert(source);
        }
        for effect in &step.act_effect {
            if matches!(
                effect
                    .effect_type
                    .and_then(|kind| EffectType::try_from(kind).ok()),
                Some(EffectType::Dead | EffectType::Changehero | EffectType::Monsterchange)
            ) {
                self.changed_roster.extend(effect.target_id);
                self.changed_roster
                    .extend(effect.entity.as_ref().and_then(|entity| entity.uid));
            }
            if let Some(child) = &effect.fight_step {
                self.collect(catalog, child);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Location {
    Root,
    Nested,
    Repeat,
}

fn visit(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    location: Location,
    members: &BTreeMap<i64, Member>,
    casts: &mut BTreeMap<i64, Option<UltimateRepeatTargets>>,
) {
    if location != Location::Repeat
        && let Some(source_uid) = step.from_id
        && let Some(member) = members.get(&source_uid)
        && member.ultimate > 0
        && step.act_type == Some(ActType::Skill as i32)
        && step.act_id == Some(member.ultimate)
    {
        let mut recasts = children(step).filter(|child| is_repeat(catalog, step, child));
        let choice = match (recasts.next(), recasts.next()) {
            (Some(reaction), None) => observed_recast(step, reaction, member.team, members),
            (None, None) if location == Location::Root => observed_miss(step, *member, members),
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
                let location = if repeats_cause {
                    Location::Repeat
                } else {
                    Location::Nested
                };
                visit(catalog, recast, location, members, casts);
            }
        } else {
            visit(catalog, child, Location::Nested, members, casts);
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

fn observed_miss(
    cause: &FightStep,
    member: Member,
    members: &BTreeMap<i64, Member>,
) -> Option<UltimateRepeatTargets> {
    let source_uid = cause.from_id?;
    let skill_id = member.echo?;
    if cause.card_index.is_none_or(|index| index <= 0)
        || !cause.act_effect.iter().any(|effect| {
            effect.effect_type == Some(EffectType::Expointchange as i32)
                && effect.target_id == Some(source_uid)
                && effect.effect_num.is_some_and(|amount| amount < 0)
        })
    {
        return None;
    }
    Some(UltimateRepeatTargets {
        rule: SkillRequest {
            skill_id,
            source_uid,
        },
        cause_skill_id: cause.act_id?,
        candidates: allies(member.team, members),
        selected: Vec::new(),
    })
}

fn allies(team: i32, members: &BTreeMap<i64, Member>) -> Vec<i64> {
    members
        .iter()
        .filter_map(|(&uid, member)| (member.team == team).then_some(uid))
        .collect()
}

fn observed_recast(
    cause: &FightStep,
    reaction: &FightStep,
    team: i32,
    members: &BTreeMap<i64, Member>,
) -> Option<UltimateRepeatTargets> {
    let candidates = allies(team, members);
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
