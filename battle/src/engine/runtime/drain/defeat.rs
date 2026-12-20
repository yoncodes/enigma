use crate::engine::{
    event::payload::EntityDiedEvent, manager::hp::PendingDeath, mechanic::array_lifetime,
    runtime::change::BattleChange,
};

use super::*;

mod scope;
pub(super) use scope::Settlements;

pub(super) fn complete_group(
    access: DrainAccess<'_>,
    group: DeathEventGroup,
    path: &[usize],
    queue: &mut VecDeque<QueuedOp>,
) -> Result<(), DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    state.complete_death_event_group(group);
    let death = group.death();
    if !managers.hp.is_current_death(death) {
        return Ok(());
    }

    let transition = death.transition();
    let mut settlements = queued_defeated_entity_halo_cleanup(managers, transition, path)
        .into_iter()
        .collect::<Vec<_>>();
    settlements.push(queued_death_event_group_settlement(death, path));
    if matches!(group, DeathEventGroup::BatchCards(_)) {
        prepend(queue, settlements);
        return Ok(());
    }

    drain_nested_queue(
        managers,
        pool,
        catalog,
        determinism,
        settlements.into(),
        result,
        state,
    )?;
    if managers.hp.is_current_death(death)
        && let Some(cleanup) = queued_defeated_owner_card_cleanup(
            pool,
            managers,
            transition,
            path,
            state.defender_card_cleanup_owner(),
        )
    {
        queue.push_front(cleanup);
    }
    Ok(())
}

pub(super) fn settle_defeat(
    access: DrainAccess<'_>,
    path: &[usize],
    death: PendingDeath,
) -> Result<(), DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    if !managers.hp.is_current_death(death) {
        return Ok(());
    }
    managers.conduit.record_death(death);
    let check_health = state.defeats.is_primary(death);
    let already_published = state.defeats.take_published_death(death);
    let death = death.transition();
    for change in fight_tasks::settle_death(managers, death.target_uid, check_health)
        .into_iter()
        .flatten()
    {
        push_change(&mut result.frames, path, BattleChange::FightTask(change));
    }
    if !already_published {
        push_change(&mut result.frames, path, BattleChange::Death(death));
    }

    let trigger = SkillOpTrigger::Event(BattleEvent::EntityDied(EntityDiedEvent {
        source_uid: death.source_uid,
        target_uid: death.target_uid,
    }));
    let queue: VecDeque<_> = array_lifetime::caster_defeated(managers, death.target_uid)
        .into_iter()
        .map(|op| QueuedOp {
            op,
            trigger: trigger.clone(),
            skill_execution: None,
            frame_path: Some(path.to_vec()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        })
        .collect();
    if !queue.is_empty() {
        drain_nested_queue(managers, pool, catalog, determinism, queue, result, state)?;
    }
    Ok(())
}
