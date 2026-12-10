use super::defeat_order::{death_event, in_formation_order};
use crate::engine::fight::rules::Side;
use crate::engine::{
    event::payload::BattleEvent,
    manager::{entity::EntityManager, hp::PendingDeath},
    runtime::executor::RuleOutcome,
};

pub(super) fn group(
    outcome: &RuleOutcome,
    events: Vec<Vec<BattleEvent>>,
    entities: &EntityManager,
) -> (Vec<Vec<BattleEvent>>, Vec<PendingDeath>) {
    let hits = match outcome {
        RuleOutcome::Hp(hit) => std::slice::from_ref(hit.as_ref()),
        RuleOutcome::HpBatch(hits) => hits.as_slice(),
        _ => return (events, Vec::new()),
    };
    let cohorts = hits
        .iter()
        .filter(|hit| hit.changes.shared_hurt.is_some())
        .filter_map(|hit| {
            let defeats = hit
                .changes
                .with_shares()
                .filter_map(|change| change.death)
                .collect::<Vec<_>>();
            if defeats.len() < 2 {
                return None;
            }
            in_formation_order(&defeats, entities)
        })
        .collect::<Vec<_>>();
    if cohorts.is_empty() {
        return (events, Vec::new());
    }

    let mut grouped = Vec::with_capacity(events.len());
    let mut allied_defeats = Vec::new();
    for mut events in events {
        let deaths = events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::EntityDied(death) => Some(*death),
                _ => None,
            })
            .collect::<Vec<_>>();
        let Some(cohort) = cohorts.iter().find(|cohort| {
            cohort.len() == deaths.len()
                && cohort
                    .iter()
                    .all(|&death| deaths.contains(&death_event(death)))
        }) else {
            grouped.push(events);
            continue;
        };
        events.retain(|event| !matches!(event, BattleEvent::EntityDied(_)));
        if !events.is_empty() {
            grouped.push(events);
        }
        for &death in cohort {
            let event = death_event(death);
            grouped.push(vec![BattleEvent::EntityDied(event)]);
            if Side::Attacker.is(entities.team_type(event.target_uid)) {
                allied_defeats.push(death);
            }
        }
    }
    (grouped, allied_defeats)
}

#[cfg(test)]
mod tests;
