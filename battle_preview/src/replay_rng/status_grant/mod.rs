use std::collections::{BTreeMap, BTreeSet};

use battle::tooling::replay::{
    ReplayBattle, StatusGrantObservation, buff_status, status_grant_spec,
};
use sonettobuf::{
    ActEffect, FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType,
};

pub(super) fn choices(
    runtime: &ReplayBattle,
    game: &'static config::GameDB,
    round: &FightRound,
) -> Vec<StatusGrantObservation> {
    extract_choices(
        game,
        round,
        |actor| runtime.active_status_grant_carriers(actor),
        |actor, target| {
            let actor_team = runtime
                .entity_info(actor)
                .and_then(|entity| entity.team_type);
            let target_team = runtime
                .entity_info(target)
                .and_then(|entity| entity.team_type);
            match (actor_team, target_team) {
                (Some(left), Some(right)) => left != right,
                _ => actor != target,
            }
        },
    )
}

fn extract_choices(
    game: &'static config::GameDB,
    round: &FightRound,
    active_carriers: impl Fn(i64) -> Vec<(i64, i32, Vec<i32>)>,
    is_enemy: impl Fn(i64, i64) -> bool,
) -> Vec<StatusGrantObservation> {
    let mut observations = Vec::new();
    let mut unemitted = BTreeSet::new();
    let mut ambiguous = BTreeSet::new();
    for step in &round.fight_step {
        collect_step_observations(
            game,
            step,
            &active_carriers,
            &is_enemy,
            &mut observations,
            &mut unemitted,
            &mut ambiguous,
        );
    }
    observations.retain(|entry| !ambiguous.contains(&(entry.actor, entry.skill)));
    observations
}

fn has_skill_descendant(step: &FightStep, actor: i64, skill: i32) -> bool {
    step.act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .any(|child| {
            (child.act_type == Some(ActType::Skill as i32)
                && child.from_id == Some(actor)
                && child.act_id == Some(skill))
                || has_skill_descendant(child, actor, skill)
        })
}

fn collect_step_observations(
    game: &'static config::GameDB,
    step: &FightStep,
    active_carriers: &impl Fn(i64) -> Vec<(i64, i32, Vec<i32>)>,
    is_enemy: &impl Fn(i64, i64) -> bool,
    observations: &mut Vec<StatusGrantObservation>,
    unemitted: &mut BTreeSet<(i64, i32)>,
    ambiguous: &mut BTreeSet<(i64, i32)>,
) {
    let Some((actor, skill)) = (step.act_type == Some(ActType::Skill as i32))
        .then_some(step.from_id.zip(step.act_id))
        .flatten()
    else {
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            collect_step_observations(
                game,
                child,
                active_carriers,
                is_enemy,
                observations,
                unemitted,
                ambiguous,
            );
        }
        return;
    };

    let reactions = step
        .act_effect
        .iter()
        .enumerate()
        .filter_map(|(index, effect)| {
            let child = effect.fight_step.as_ref()?;
            if child.act_type != Some(ActType::Effect as i32) || child.to_id != Some(actor) {
                return None;
            }
            let carrier = child.act_id?;
            let (granted, categories) = status_grant_spec(game, carrier)?;
            Some((index, child, carrier, granted, categories))
        })
        .collect::<Vec<_>>();

    if reactions.len() > 1 {
        ambiguous.insert((actor, skill));
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            collect_step_observations(
                game,
                child,
                active_carriers,
                is_enemy,
                observations,
                unemitted,
                ambiguous,
            );
        }
        return;
    }

    if let Some((index, reaction, carrier, granted, categories)) = reactions.into_iter().next() {
        for child in step.act_effect[..index]
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            collect_step_observations(
                game,
                child,
                active_carriers,
                is_enemy,
                observations,
                unemitted,
                ambiguous,
            );
        }
        match observed_reaction_grant(
            game,
            &step.act_effect[..index],
            (actor, skill),
            (reaction, carrier, granted, &categories),
            is_enemy,
        ) {
            Some(observation) => {
                if unemitted.contains(&(actor, skill)) {
                    ambiguous.insert((actor, skill));
                } else {
                    observations.push(observation);
                }
            }
            None => {
                ambiguous.insert((actor, skill));
            }
        }
        for child in step.act_effect[index + 1..]
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            collect_step_observations(
                game,
                child,
                active_carriers,
                is_enemy,
                observations,
                unemitted,
                ambiguous,
            );
        }
        return;
    }

    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        collect_step_observations(
            game,
            child,
            active_carriers,
            is_enemy,
            observations,
            unemitted,
            ambiguous,
        );
    }
    if has_skill_descendant(step, actor, skill) {
        ambiguous.insert((actor, skill));
    }
    match observed_zero_hit_grants(game, step, actor, skill, active_carriers, is_enemy) {
        Some(zero_hits) if zero_hits.is_empty() => {
            unemitted.insert((actor, skill));
        }
        Some(zero_hits) => {
            if unemitted.contains(&(actor, skill)) {
                ambiguous.insert((actor, skill));
            } else {
                observations.extend(zero_hits);
            }
        }
        None => {
            ambiguous.insert((actor, skill));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_applications(
    game: &'static config::GameDB,
    effects: &[ActEffect],
    actor: i64,
    categories: &[i32],
    is_enemy: &impl Fn(i64, i64) -> bool,
    applications: &mut BTreeMap<(i64, i32), usize>,
    by_target: &mut BTreeMap<i64, usize>,
    dead: &mut BTreeSet<i64>,
) -> Option<()> {
    for effect in effects {
        let kind = effect
            .effect_type
            .and_then(|value| EffectType::try_from(value).ok());
        if kind == Some(EffectType::Dead)
            && let Some(uid) = effect.target_id
        {
            dead.insert(uid);
        }
        if matches!(kind, Some(EffectType::Buffadd | EffectType::Buffupdate)) {
            let buff = effect.buff.as_ref()?;
            if buff.from_uid == Some(actor)
                && let Some(status) = buff_status(game, buff.buff_id?)
                && categories.contains(&status)
            {
                let uid = effect.target_id?;
                if is_enemy(actor, uid) {
                    if kind != Some(EffectType::Buffadd) {
                        return None;
                    }
                    *applications.entry((uid, status)).or_insert(0) += 1;
                    *by_target.entry(uid).or_insert(0usize) += 1;
                }
            }
        }
        if let Some(child) = effect.fight_step.as_ref()
            && child.act_type != Some(ActType::Skill as i32)
        {
            collect_applications(
                game,
                &child.act_effect,
                actor,
                categories,
                is_enemy,
                applications,
                by_target,
                dead,
            )?;
        }
    }
    Some(())
}

fn observed_reaction_grant(
    game: &'static config::GameDB,
    preceding_effects: &[ActEffect],
    (actor, skill): (i64, i32),
    (reaction, carrier, granted, categories): (&FightStep, i32, i32, &[i32]),
    is_enemy: &impl Fn(i64, i64) -> bool,
) -> Option<StatusGrantObservation> {
    let applier = reaction.from_id?;
    let mut applications = BTreeMap::new();
    let mut by_target = BTreeMap::new();
    let mut dead = BTreeSet::new();
    collect_applications(
        game,
        preceding_effects,
        actor,
        categories,
        is_enemy,
        &mut applications,
        &mut by_target,
        &mut dead,
    )?;
    applications.retain(|(uid, _), _| !dead.contains(uid));
    by_target.retain(|uid, _| !dead.contains(uid));
    let mut recipients = Vec::new();
    for effect in &reaction.act_effect {
        let kind = effect
            .effect_type
            .and_then(|value| EffectType::try_from(value).ok())?;
        match kind {
            EffectType::Buffadd => {
                let (Some(buff), Some(uid)) = (effect.buff.as_ref(), effect.target_id) else {
                    return None;
                };
                if buff.buff_id != Some(granted) || buff.from_uid != Some(actor) {
                    return None;
                }
                let remaining = by_target.get_mut(&uid)?;
                *remaining = remaining.checked_sub(1)?;
                recipients.push(uid);
            }
            EffectType::Poison => (),
            _ => return None,
        }
    }
    (!recipients.is_empty()).then_some(StatusGrantObservation {
        actor,
        skill,
        applier,
        carrier,
        applications,
        recipients,
    })
}

fn observed_zero_hit_grants(
    game: &'static config::GameDB,
    step: &FightStep,
    actor: i64,
    skill: i32,
    active_carriers: &impl Fn(i64) -> Vec<(i64, i32, Vec<i32>)>,
    is_enemy: &impl Fn(i64, i64) -> bool,
) -> Option<Vec<StatusGrantObservation>> {
    let mut observations = Vec::new();
    for (applier, carrier, categories) in active_carriers(actor) {
        let mut applications = BTreeMap::new();
        let mut by_target = BTreeMap::new();
        let mut dead = BTreeSet::new();
        collect_applications(
            game,
            &step.act_effect,
            actor,
            &categories,
            is_enemy,
            &mut applications,
            &mut by_target,
            &mut dead,
        )?;
        applications.retain(|(uid, _), _| !dead.contains(uid));
        if !applications.is_empty() {
            observations.push(StatusGrantObservation {
                actor,
                skill,
                applier,
                carrier,
                applications,
                recipients: Vec::new(),
            });
        }
    }
    Some(observations)
}

#[cfg(test)]
mod tests;
