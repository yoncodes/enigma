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
        matches!(command, HpCommand::Damage(hit) if hit.hurt.damage_from == HurtDamageFromType::Skill)
    }))
}

pub(super) fn direct_batch(
    outcome: &RuleOutcome,
    groups: &mut [Vec<BattleEvent>],
    entities: &EntityManager,
) -> Option<Vec<PendingDeath>> {
    let RuleOutcome::HpBatch(hits) = outcome else {
        return None;
    };
    if hits.iter().any(|hit| hit.changes.shared_hurt.is_some()) {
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
    let groups_with_deaths = groups
        .iter_mut()
        .filter(|group| {
            group
                .iter()
                .any(|event| matches!(event, BattleEvent::EntityDied(_)))
        })
        .collect::<Vec<_>>();
    if !groups_with_deaths.is_empty() {
        if groups_with_deaths.len() != deaths.len()
            || !deaths.iter().all(|&death| {
                let expected = BattleEvent::EntityDied(death_event(death));
                groups_with_deaths
                    .iter()
                    .any(|group| group.as_slice() == std::slice::from_ref(&expected))
            })
        {
            return None;
        }
        for (group, &death) in groups_with_deaths.into_iter().zip(&ordered) {
            group[0] = BattleEvent::EntityDied(death_event(death));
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
