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
    let mut counts = BTreeMap::new();
    for step in round.fight_step.iter().chain(&round.next_round_begin_step) {
        count_actions(step, &mut counts);
    }
    let mut observations = Vec::new();
    for step in &round.fight_step {
        collect_step_observations(
            game,
            step,
            &counts,
            &active_carriers,
            &is_enemy,
            &mut observations,
        );
    }
    observations
}

fn collect_step_observations(
    game: &'static config::GameDB,
    step: &FightStep,
    counts: &BTreeMap<(Option<i64>, Option<i32>), usize>,
    active_carriers: &impl Fn(i64) -> Vec<(i64, i32, Vec<i32>)>,
    is_enemy: &impl Fn(i64, i64) -> bool,
    observations: &mut Vec<StatusGrantObservation>,
) {
    if step.act_type == Some(ActType::Skill as i32)
        && counts.get(&(step.from_id, step.act_id)) == Some(&1)
    {
        observations.extend(observed_grants(game, step, active_carriers, is_enemy));
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        collect_step_observations(game, child, counts, active_carriers, is_enemy, observations);
    }
}

fn count_actions(step: &FightStep, counts: &mut BTreeMap<(Option<i64>, Option<i32>), usize>) {
    if step.act_type == Some(ActType::Skill as i32) {
        *counts.entry((step.from_id, step.act_id)).or_insert(0) += 1;
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        count_actions(child, counts);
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

fn observed_grants(
    game: &'static config::GameDB,
    step: &FightStep,
    active_carriers: &impl Fn(i64) -> Vec<(i64, i32, Vec<i32>)>,
    is_enemy: &impl Fn(i64, i64) -> bool,
) -> Vec<StatusGrantObservation> {
    let (Some(actor), Some(skill)) = (step.from_id, step.act_id) else {
        return Vec::new();
    };
    if step.act_type != Some(ActType::Skill as i32) {
        return Vec::new();
    }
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
        return Vec::new();
    }
    if let Some((index, reaction, carrier, granted, categories)) = reactions.into_iter().next() {
        let Some(applier) = reaction.from_id else {
            return Vec::new();
        };
        let mut applications = BTreeMap::new();
        let mut by_target = BTreeMap::new();
        let mut dead = BTreeSet::new();
        if collect_applications(
            game,
            &step.act_effect[..index],
            actor,
            &categories,
            is_enemy,
            &mut applications,
            &mut by_target,
            &mut dead,
        )
        .is_none()
        {
            return Vec::new();
        }
        applications.retain(|(uid, _), _| !dead.contains(uid));
        by_target.retain(|uid, _| !dead.contains(uid));
        let mut recipients = Vec::new();
        for effect in &reaction.act_effect {
            let Some(kind) = effect
                .effect_type
                .and_then(|value| EffectType::try_from(value).ok())
            else {
                return Vec::new();
            };
            match kind {
                EffectType::Buffadd => {
                    let (Some(buff), Some(uid)) = (effect.buff.as_ref(), effect.target_id) else {
                        return Vec::new();
                    };
                    if buff.buff_id != Some(granted) || buff.from_uid != Some(actor) {
                        return Vec::new();
                    }
                    let Some(remaining) = by_target.get_mut(&uid) else {
                        return Vec::new();
                    };
                    let Some(next) = remaining.checked_sub(1) else {
                        return Vec::new();
                    };
                    *remaining = next;
                    recipients.push(uid);
                }
                EffectType::Poison => (),
                _ => return Vec::new(),
            }
        }
        return (!recipients.is_empty())
            .then_some(StatusGrantObservation {
                actor,
                skill,
                applier,
                carrier,
                applications,
                recipients,
            })
            .into_iter()
            .collect();
    }

    let mut observations = Vec::new();
    for (applier, carrier, categories) in active_carriers(actor) {
        let mut applications = BTreeMap::new();
        let mut by_target = BTreeMap::new();
        let mut dead = BTreeSet::new();
        if collect_applications(
            game,
            &step.act_effect,
            actor,
            &categories,
            is_enemy,
            &mut applications,
            &mut by_target,
            &mut dead,
        )
        .is_none()
        {
            continue;
        }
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
    observations
}

#[cfg(test)]
mod tests;
