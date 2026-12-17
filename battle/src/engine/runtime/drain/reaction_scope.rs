use crate::engine::runtime::{
    record::{FrameOwner, SemanticFrame, frame_at},
    skill::SkillOpTrigger,
};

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

use crate::engine::runtime::record::FrameTrigger;

pub(super) fn parent_path<'a>(
    frames: &[SemanticFrame],
    frame_path: &'a [usize],
    event_scope: &'a [usize],
    trigger: &SkillOpTrigger,
) -> &'a [usize] {
    if (super::reactive_skill::is_reactive_skill_frame(frames, frame_path, trigger)
        || is_setup_side_skill_frame(frames, frame_path, trigger))
        && event_scope.len() >= frame_path.len()
    {
        &frame_path[..frame_path.len() - 1]
    } else {
        event_scope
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
