use std::collections::BTreeMap;

use battle::tooling::replay::{StatusGrantObservation, buff_status, status_grant_spec};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

pub(super) fn choices(
    game: &'static config::GameDB,
    round: &FightRound,
) -> Vec<StatusGrantObservation> {
    let mut counts = BTreeMap::new();
    for step in round.fight_step.iter().chain(&round.next_round_begin_step) {
        count_actions(step, &mut counts);
    }
    round
        .fight_step
        .iter()
        .filter(|step| counts.get(&(step.from_id, step.act_id)) == Some(&1))
        .filter_map(|step| observed_grant(game, step))
        .collect()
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

fn observed_grant(
    game: &'static config::GameDB,
    step: &FightStep,
) -> Option<StatusGrantObservation> {
    let actor = step.from_id?;
    let skill = step.act_id?;
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let mut reactions = step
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
        });
    let (index, reaction, carrier, granted, categories) = reactions.next()?;
    if reactions.next().is_some() {
        return None;
    }
    let applier = reaction.from_id?;
    let mut applications = BTreeMap::new();
    let mut by_target = BTreeMap::new();
    for effect in &step.act_effect[..index] {
        let kind = effect
            .effect_type
            .and_then(|value| EffectType::try_from(value).ok());
        if !matches!(kind, Some(EffectType::Buffadd | EffectType::Buffupdate)) {
            continue;
        }
        let buff = effect.buff.as_ref()?;
        if buff.from_uid != Some(actor) {
            continue;
        }
        let status = buff_status(game, buff.buff_id?)?;
        if !categories.contains(&status) {
            continue;
        }
        if kind != Some(EffectType::Buffadd) {
            return None;
        }
        let uid = effect.target_id?;
        *applications.entry((uid, status)).or_insert(0) += 1;
        *by_target.entry(uid).or_insert(0usize) += 1;
    }
    let mut recipients = Vec::new();
    for effect in &reaction.act_effect {
        let kind = effect
            .effect_type
            .and_then(|value| EffectType::try_from(value).ok())?;
        match kind {
            EffectType::Buffadd => {
                let buff = effect.buff.as_ref()?;
                let uid = effect.target_id?;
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

#[cfg(test)]
mod tests;
