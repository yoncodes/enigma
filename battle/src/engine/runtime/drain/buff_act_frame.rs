use crate::engine::{
    runtime::{
        record::{FrameOwner, FrameTrigger, SemanticFrame, frame_at},
        skill::SkillOpTrigger,
    },
    skill::buff_act,
};

pub(super) fn publishes_reactions_after_frame(
    frames: &[SemanticFrame],
    frame_path: &[usize],
    trigger: &SkillOpTrigger,
) -> bool {
    if !matches!(trigger, SkillOpTrigger::Event(_)) || frame_path.len() <= 1 {
        return false;
    }
    let frame = frame_at(frames, frame_path);
    let FrameOwner::BuffAct { key, .. } = frame.owner else {
        return false;
    };
    matches!(frame.trigger, FrameTrigger::Event(_))
        && buff_act::registry::publishes_reactions_after_frame(key)
}
