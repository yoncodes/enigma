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

fn is_setup_side_skill_frame(
    frames: &[SemanticFrame],
    frame_path: &[usize],
    trigger: &SkillOpTrigger,
) -> bool {
    if !matches!(trigger, SkillOpTrigger::Setup { .. }) || frame_path.len() <= 1 {
        return false;
    }
    let frame = frame_at(frames, frame_path);
    let parent = frame_at(frames, &frame_path[..frame_path.len() - 1]);
    matches!(frame.owner, FrameOwner::Skill { .. })
        && matches!(frame.trigger, FrameTrigger::Setup { .. })
        && matches!(parent.owner, FrameOwner::SetupSide(_))
}

pub(super) fn parent_path<'a>(
    frames: &[SemanticFrame],
    frame_path: &'a [usize],
    event_scope: &'a [usize],
    trigger: &SkillOpTrigger,
) -> &'a [usize] {
    if (is_reactive_skill_frame(frames, frame_path, trigger)
        || is_setup_side_skill_frame(frames, frame_path, trigger))
        && event_scope.len() >= frame_path.len()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::runtime::record::{SetupSide, push_child, push_root};
    use crate::engine::skill::rule::SetupStage;

    #[test]
    fn setup_side_owned_skills_publish_reactions_to_setup_side() {
        let setup_trigger = SkillOpTrigger::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        };
        let frame_trigger = FrameTrigger::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        };
        let mut frames = Vec::new();
        let side = push_root(
            &mut frames,
            FrameOwner::SetupSide(SetupSide::Attacker),
            frame_trigger.clone(),
        );
        let setup_skill = push_child(
            &mut frames,
            &side,
            FrameOwner::Skill {
                source_uid: 10,
                skill_id: 20,
                card_index: 0,
                target_uid: Some(10),
            },
            frame_trigger.clone(),
        );
        let entity = push_child(
            &mut frames,
            &side,
            FrameOwner::SetupEntity { owner_uid: 10 },
            frame_trigger.clone(),
        );
        let entity_skill = push_child(
            &mut frames,
            &entity,
            FrameOwner::Skill {
                source_uid: 10,
                skill_id: 30,
                card_index: 0,
                target_uid: Some(10),
            },
            frame_trigger,
        );
        let active_skill = push_child(
            &mut frames,
            &side,
            FrameOwner::Skill {
                source_uid: 10,
                skill_id: 40,
                card_index: 0,
                target_uid: Some(10),
            },
            FrameTrigger::Active,
        );

        assert_eq!(
            parent_path(&frames, &setup_skill, &setup_skill, &setup_trigger),
            side.as_slice()
        );
        assert_eq!(
            parent_path(&frames, &entity_skill, &entity, &setup_trigger),
            entity.as_slice()
        );
        assert_eq!(
            parent_path(
                &frames,
                &active_skill,
                &active_skill,
                &SkillOpTrigger::Active
            ),
            active_skill.as_slice()
        );
    }
}
