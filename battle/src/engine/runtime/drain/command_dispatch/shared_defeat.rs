use crate::engine::{
    event::payload::{BattleEvent, EntityDiedEvent},
    manager::entity::EntityManager,
    runtime::executor::RuleOutcome,
};

pub(super) fn group(
    outcome: &RuleOutcome,
    events: Vec<Vec<BattleEvent>>,
    entities: &EntityManager,
) -> Vec<Vec<BattleEvent>> {
    let hits = match outcome {
        RuleOutcome::Hp(hit) => std::slice::from_ref(hit.as_ref()),
        RuleOutcome::HpBatch(hits) => hits.as_slice(),
        _ => return events,
    };
    let cohorts = hits
        .iter()
        .filter(|hit| hit.changes.shared_hurt.is_some())
        .filter_map(|hit| {
            let defeats = hit
                .changes
                .with_shares()
                .filter_map(|change| change.death)
                .map(|death| {
                    let death = death.transition();
                    EntityDiedEvent {
                        source_uid: death.source_uid,
                        target_uid: death.target_uid,
                    }
                })
                .collect::<Vec<_>>();
            if defeats.len() < 2 {
                return None;
            }
            in_formation_order(&defeats, entities)
        })
        .collect::<Vec<_>>();
    if cohorts.is_empty() {
        return events;
    }

    let mut grouped = Vec::with_capacity(events.len());
    for mut events in events {
        let deaths = events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::EntityDied(death) => Some(*death),
                _ => None,
            })
            .collect::<Vec<_>>();
        let Some(cohort) = cohorts.iter().find(|cohort| {
            cohort.len() == deaths.len() && cohort.iter().all(|death| deaths.contains(death))
        }) else {
            grouped.push(events);
            continue;
        };
        events.retain(|event| !matches!(event, BattleEvent::EntityDied(_)));
        if !events.is_empty() {
            grouped.push(events);
        }
        grouped.extend(
            cohort
                .iter()
                .map(|death| vec![BattleEvent::EntityDied(*death)]),
        );
    }
    grouped
}

fn in_formation_order(
    deaths: &[EntityDiedEvent],
    entities: &EntityManager,
) -> Option<Vec<EntityDiedEvent>> {
    let mut ordered = Vec::with_capacity(deaths.len());
    let mut previous_position = 0;
    for uid in entities.ordered_uids() {
        let Some(death) = deaths.iter().find(|death| death.target_uid == uid) else {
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
