use super::*;
use crate::engine::runtime::record::FrameItem;

pub(super) fn hold(state: &mut DrainState, mut queued: QueuedOp) -> Option<QueuedOp> {
    use crate::engine::skill::action::SkillStart;

    if let Some(casts) = &mut state.round_start_loss_casts
        && matches!(&queued.op, RuleOp::Skill(invocation) if invocation.start == SkillStart::AfterLossBatch)
    {
        queued.parent_path = None;
        casts.push_back(queued);
        None
    } else {
        Some(queued)
    }
}

pub(super) fn run(
    battle: BattleAccess<'_>,
    queue: &mut VecDeque<QueuedOp>,
    frames: Vec<SemanticFrame>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut state = DrainState::new(context).with_defender_card_cleanup_owner(cleanup_owner);
    state.round_start_loss_casts = Some(VecDeque::new());
    let mut result = drain_state_queue(
        managers,
        pool,
        catalog,
        determinism,
        queue,
        frames,
        &mut state,
    )?;
    let mut casts = state.round_start_loss_casts.take().unwrap_or_default();
    if !casts.is_empty() {
        let cast_result = drain_state_queue(
            managers,
            pool,
            catalog,
            determinism,
            &mut casts,
            Vec::new(),
            &mut state,
        )?;
        result.outcomes.extend(cast_result.outcomes);
        result.events.extend(cast_result.events);
        if !cast_result.frames.is_empty() {
            let phase = SemanticFrame {
                owner: FrameOwner::RoundPhase(RoundPhase::RoundStartLossReactions),
                trigger: FrameTrigger::Active,
                items: cast_result
                    .frames
                    .into_iter()
                    .map(|frame| FrameItem::Child(Box::new(frame)))
                    .collect(),
            };
            result.frames.push(phase);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
