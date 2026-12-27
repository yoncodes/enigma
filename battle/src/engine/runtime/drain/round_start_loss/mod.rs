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

#[derive(Default)]
pub struct SplitRoundStartLoss {
    pub losses: DrainResult,
    pub loss_reactions: DrainResult,
}

pub(super) fn run_split(
    battle: BattleAccess<'_>,
    queue: &mut VecDeque<QueuedOp>,
    frames: Vec<SemanticFrame>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<SplitRoundStartLoss, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut state = DrainState::new(context).with_defender_card_cleanup_owner(cleanup_owner);
    state.round_start_loss_casts = Some(VecDeque::new());
    let losses = drain_state_queue(
        managers,
        pool,
        catalog,
        determinism,
        queue,
        frames,
        &mut state,
    )?;
    let mut casts = state.round_start_loss_casts.take().unwrap_or_default();
    let loss_reactions = if casts.is_empty() {
        DrainResult::default()
    } else {
        drain_state_queue(
            managers,
            pool,
            catalog,
            determinism,
            &mut casts,
            Vec::new(),
            &mut state,
        )?
    };
    Ok(SplitRoundStartLoss {
        losses,
        loss_reactions,
    })
}

pub(super) fn run(
    battle: BattleAccess<'_>,
    queue: &mut VecDeque<QueuedOp>,
    frames: Vec<SemanticFrame>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let SplitRoundStartLoss {
        mut losses,
        loss_reactions,
    } = run_split(battle, queue, frames, cleanup_owner)?;
    losses.outcomes.extend(loss_reactions.outcomes);
    losses.events.extend(loss_reactions.events);
    if !loss_reactions.frames.is_empty() {
        let phase = SemanticFrame {
            owner: FrameOwner::RoundPhase(RoundPhase::RoundStartLossReactions),
            trigger: FrameTrigger::Active,
            items: loss_reactions
                .frames
                .into_iter()
                .map(|frame| FrameItem::Child(Box::new(frame)))
                .collect(),
        };
        losses.frames.push(phase);
    }
    Ok(losses)
}

#[cfg(test)]
mod tests;
