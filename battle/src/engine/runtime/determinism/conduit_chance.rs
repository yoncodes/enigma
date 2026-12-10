use crate::engine::skill::action::{SkillActionEvent, SkillExecutionMode, SkillRequest};

use super::{ConditionRandomChoice, RoundDeterminism};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConduitConditionRoll {
    pub cast: SkillRequest,
    pub target_uid: i64,
    pub reaction: ConditionRandomChoice,
}

impl RoundDeterminism {
    pub(crate) fn replace_conduit_condition_rolls(
        &mut self,
        rolls: impl IntoIterator<Item = ConduitConditionRoll>,
    ) {
        self.conduit_condition_rolls.clear();
        self.conduit_condition_rolls.extend(rolls);
    }

    pub(crate) fn take_conduit_condition_roll(
        &mut self,
        cast: &SkillActionEvent,
        reaction: SkillRequest,
        opcode: i32,
    ) -> Option<i32> {
        if cast.mode != SkillExecutionMode::Device {
            return None;
        }
        let index = self.conduit_condition_rolls.iter().position(|choice| {
            choice.cast.source_uid == cast.source_uid
                && choice.cast.skill_id == cast.skill_id
                && choice.target_uid == cast.target_uid
                && choice.reaction.source_uid == reaction.source_uid
                && choice.reaction.skill_id == reaction.skill_id
                && choice.reaction.opcode == opcode
        })?;
        Some(
            self.conduit_condition_rolls
                .remove(index)
                .reaction
                .roll
                .clamp(0, 999),
        )
    }
}
