use super::*;

pub(super) fn follow_receipt(
    outcome: &RuleOutcome,
    frames: &[SemanticFrame],
    receipt_path: &[usize],
    state: &mut DrainState,
    queue: &mut VecDeque<QueuedOp>,
) {
    let RuleOutcome::Shell(changes) = outcome else {
        return;
    };
    let Some(claim) = changes.pending_claim else {
        return;
    };
    let Some(action) =
        active_skill_scope_path(frames, receipt_path).filter(|path| state.action_in_progress(path))
    else {
        return;
    };

    let queued = queue.iter().position(|queued| {
        matches!(&queued.op, RuleOp::Skill(invocation) if claim.matches(invocation))
            && queued.frame_path.is_none()
            && queued
                .parent_path
                .as_deref()
                .is_some_and(|parent| action.len() > parent.len() && action.starts_with(parent))
    });
    let pending = if let Some(mut queued) = queued.and_then(|index| queue.remove(index)) {
        Some((queued.caster_frame.take(), queued))
    } else {
        state.take_shell_claim(&action, claim)
    };
    if let Some((caster, mut queued)) = pending {
        queued.parent_path = Some(action.clone());
        state.push_after_action_cast(action, caster, queued);
    }
}
