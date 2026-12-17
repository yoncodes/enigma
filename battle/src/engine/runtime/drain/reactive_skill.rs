use std::collections::VecDeque;

use crate::engine::runtime::{
    record::{FrameOwner, FramePath, FrameTrigger, SemanticFrame, frame_at},
    skill::SkillOpTrigger,
};

use super::{QueuedOp, prepend, queued_belongs_to_frame_subtree};

pub(super) fn is_reactive_skill_frame(
    frames: &[SemanticFrame],
    frame_path: &[usize],
    trigger: &SkillOpTrigger,
) -> bool {
    if !matches!(trigger, SkillOpTrigger::Event(_)) || frame_path.len() <= 1 {
        return false;
    }
    let frame = frame_at(frames, frame_path);
    matches!(frame.owner, FrameOwner::Skill { .. })
        && matches!(frame.trigger, FrameTrigger::Event(_))
}

pub(super) fn parent_path<'a>(
    frames: &[SemanticFrame],
    frame_path: &'a [usize],
    event_scope: &'a [usize],
    trigger: &SkillOpTrigger,
) -> &'a [usize] {
    if is_reactive_skill_frame(frames, frame_path, trigger) && event_scope.len() >= frame_path.len()
    {
        &frame_path[..frame_path.len() - 1]
    } else {
        event_scope
    }
}

pub(super) fn partition_frame_ops(
    frame_path: &[usize],
    ops: Vec<QueuedOp>,
) -> (Vec<QueuedOp>, Vec<QueuedOp>) {
    ops.into_iter()
        .partition(|queued| queued_belongs_to_frame_subtree(queued, frame_path))
}

#[derive(Default)]
pub(super) struct ReactiveSkillReactions {
    pending: Vec<(FramePath, Vec<QueuedOp>)>,
}

impl ReactiveSkillReactions {
    pub(super) fn record(&mut self, frame_path: &[usize], ops: Vec<QueuedOp>) {
        if ops.is_empty() {
            return;
        }
        if let Some((_, existing)) = self.pending.iter_mut().find(|(path, _)| path == frame_path) {
            existing.extend(ops);
        } else {
            self.pending.push((frame_path.to_vec(), ops));
        }
    }

    pub(super) fn flush_ready(&mut self, queue: &mut VecDeque<QueuedOp>) {
        for index in (0..self.pending.len()).rev() {
            let ready = !queue
                .iter()
                .any(|queued| queued_belongs_to_frame_subtree(queued, &self.pending[index].0));
            if ready {
                let (_, ops) = self.pending.remove(index);
                prepend(queue, ops);
            }
        }
    }
}
