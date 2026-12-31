use crate::engine::{
    event::payload::{BattleEvent, EntityDiedEvent},
    manager::{
        entity::EntityManager,
        hp::{HpCommand, HurtDamageFromType, PendingDeath},
    },
    runtime::executor::RuleOutcome,
    skill::rule::output::{BattleCommand, RuleOp},
};

pub(super) fn is_direct_attack_batch(op: &RuleOp) -> bool {
    matches!(op, RuleOp::Command(BattleCommand::HpBatch(commands))
    if commands.len() > 1 && commands.iter().all(|command| {
        matches!(
            command,
            HpCommand::Damage(hit) | HpCommand::PreCappedMultiHitDamage(hit)
                if hit.hurt.damage_from == HurtDamageFromType::Skill
        )
    }))
}

pub(super) fn direct_batch(
    outcome: &RuleOutcome,
    groups: &mut Vec<Vec<BattleEvent>>,
    entities: &EntityManager,
) -> Option<Vec<PendingDeath>> {
    let RuleOutcome::HpBatch(hits) = outcome else {
        return None;
    };
    if hits.iter().any(|hit| {
        hit.changes
            .shared_hurt
            .as_ref()
            .is_some_and(|shared| !shared.shares.is_empty())
    }) {
        return None;
    }
    let deaths = hits
        .iter()
        .filter_map(|hit| hit.changes.death)
        .collect::<Vec<_>>();
    let first = deaths.first()?.transition();
    let team = entities.team_type(first.target_uid)?;
    if deaths.len() < 2
        || deaths.iter().any(|death| {
            let death = death.transition();
            death.source_uid != first.source_uid
                || entities.team_type(death.target_uid) != Some(team)
        })
    {
        return None;
    }
    let ordered = in_formation_order(&deaths, entities)?;
    let mut selected = Vec::with_capacity(deaths.len());
    let mut has_breaks = false;
    for (index, group) in groups.iter().enumerate() {
        if !group
            .iter()
            .any(|event| matches!(event, BattleEvent::EntityDied(_)))
        {
            continue;
        }
        let (BattleEvent::EntityDied(event), preceding) = group.split_last()? else {
            return None;
        };
        if !preceding.is_empty() {
            let hit = hits.iter().find(|hit| {
                hit.changes
                    .death
                    .is_some_and(|death| death_event(death) == *event)
            })?;
            let shield = hit.changes.shield_broken.as_ref()?;
            if shield.carrier.events().as_slice() != preceding {
                return None;
            }
            has_breaks = true;
        }
        selected.push((index, *event));
    }
    if selected.is_empty() {
        return Some(ordered);
    }
    if selected.len() != deaths.len()
        || !deaths.iter().all(|&death| {
            selected
                .iter()
                .any(|(_, event)| *event == death_event(death))
        })
    {
        return None;
    }
    if has_breaks {
        for &(index, _) in selected.iter().rev() {
            groups[index].pop();
            if groups[index].is_empty() {
                groups.remove(index);
            }
        }
        let insert_at = groups
            .iter()
            .position(|group| {
                group
                    .iter()
                    .all(|event| matches!(event, BattleEvent::ToughnessBroken { .. }))
            })
            .unwrap_or(groups.len());
        groups.splice(
            insert_at..insert_at,
            ordered
                .iter()
                .map(|&death| vec![BattleEvent::EntityDied(death_event(death))]),
        );
    } else {
        for ((index, _), &death) in selected.into_iter().zip(&ordered) {
            groups[index][0] = BattleEvent::EntityDied(death_event(death));
        }
    }
    Some(ordered)
}

pub(super) fn death_event(death: PendingDeath) -> EntityDiedEvent {
    let death = death.transition();
    EntityDiedEvent {
        source_uid: death.source_uid,
        target_uid: death.target_uid,
    }
}

pub(super) fn in_formation_order(
    deaths: &[PendingDeath],
    entities: &EntityManager,
) -> Option<Vec<PendingDeath>> {
    let mut ordered = Vec::with_capacity(deaths.len());
    let mut previous_position = 0;
    for uid in entities.ordered_uids() {
        let Some(death) = deaths
            .iter()
            .find(|death| death.transition().target_uid == uid)
        else {
            continue;
        };
        let position = entities.identity(uid)?.position?;
        if position <= previous_position || !entities.is_main_combatant(uid) {
            return None;
        }
        previous_position = position;
        ordered.push(*death);
    }
    (ordered.len() == deaths.len()).then_some(ordered)
}

#[cfg(test)]
mod tests;
