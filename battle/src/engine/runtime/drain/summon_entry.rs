use crate::engine::{event::payload::EntityEntry, manager::entity::EntityOperation};

use super::*;

pub(super) fn spawns_combatant(op: &RuleOp) -> bool {
    matches!(op, RuleOp::Command(BattleCommand::Entity(command))
        if matches!(command.operation, EntityOperation::SummonCombatant { .. }))
}

fn pending<'a>(queue: &'a mut VecDeque<QueuedOp>, cast: &[usize]) -> Option<&'a mut Vec<i64>> {
    queue.iter_mut().find_map(|queued| match &mut queued.op {
        RuleOp::CompleteCombatantSummons(entrants)
            if queued.frame_path.as_deref() == Some(cast) =>
        {
            Some(entrants)
        }
        _ => None,
    })
}

pub(super) fn completion(queue: &mut VecDeque<QueuedOp>, cast: &[usize]) -> Option<QueuedOp> {
    (pending(queue, cast).is_none()).then(|| QueuedOp {
        op: RuleOp::CompleteCombatantSummons(Vec::new()),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(cast.to_vec()),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    })
}

// A cast's summon entries publish at its CompleteCombatantSummons step, after the cast settles.
pub(super) fn hold(
    queue: &mut VecDeque<QueuedOp>,
    cast: &[usize],
    outcome: &RuleOutcome,
    events: &mut Vec<BattleEvent>,
) {
    let RuleOutcome::Entity(change) = outcome else {
        return;
    };
    if !matches!(change.operation, EntityOperation::SummonCombatant { .. }) {
        return;
    }
    let Some(entrants) = pending(queue, cast) else {
        return;
    };
    events.retain(|event| match event {
        BattleEvent::EntityEntered {
            target_uid,
            entry: EntityEntry::Summoned,
        } => {
            entrants.push(*target_uid);
            false
        }
        _ => true,
    });
}

pub(super) fn release(
    queue: &mut VecDeque<QueuedOp>,
    cast: &[usize],
    entrants: Vec<i64>,
    pool: &TargetPool,
    managers: &BattleManagers,
    state: &DrainState,
) {
    let parent = &cast[..cast.len() - 1];
    for target_uid in entrants.iter().copied().rev() {
        let event = BattleEvent::EntityEntered {
            target_uid,
            entry: EntityEntry::Summoned,
        };
        queue.push_front(QueuedOp {
            op: RuleOp::Publish(event.clone()),
            trigger: SkillOpTrigger::Event(event),
            skill_execution: None,
            frame_path: Some(cast.to_vec()),
            parent_path: Some(parent.to_vec()),
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        });
    }
    if entrants.is_empty() {
        return;
    }
    let entrant_teams: Vec<i32> = entrants
        .iter()
        .filter_map(|&uid| pool.team_type(uid).or_else(|| managers.buff.team_type(uid)))
        .collect();
    if entrant_teams.is_empty() {
        return;
    }
    for death in state.defeats.current_pending_deaths().iter().copied().rev() {
        if !managers.hp.is_current_death(death) {
            continue;
        }
        let transition = death.transition();
        let Some(team_type) = pool
            .team_type(transition.target_uid)
            .or_else(|| managers.buff.team_type(transition.target_uid))
        else {
            continue;
        };
        if !entrant_teams.contains(&team_type) {
            continue;
        }
        if let Some(cleanup) = queued_defeated_owner_card_cleanup(
            pool,
            managers,
            transition,
            parent,
            DefenderCardCleanupOwner::DeathAction,
        ) {
            queue.push_front(cleanup);
        }
    }
}

pub(super) fn followup_scope(op: &RuleOp, parent: Option<&[usize]>) -> Option<FramePath> {
    let parent = parent?;
    matches!(
        op,
        RuleOp::Publish(BattleEvent::EntityEntered {
            entry: EntityEntry::Summoned,
            ..
        })
    )
    .then(|| parent.to_vec())
}
