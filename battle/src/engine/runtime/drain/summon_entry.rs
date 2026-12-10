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

pub(super) fn release(queue: &mut VecDeque<QueuedOp>, cast: &[usize], entrants: Vec<i64>) {
    let parent = &cast[..cast.len() - 1];
    for target_uid in entrants.into_iter().rev() {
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
