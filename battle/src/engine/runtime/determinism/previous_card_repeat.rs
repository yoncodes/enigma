use crate::engine::skill::action::{SkillActionEvent, SkillExecutionMode, SkillRequest};

use super::{ConditionRandomChoice, RoundDeterminism};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviousCardRepeatRoll {
    pub action: SkillRequest,
    pub card_index: i32,
    pub reaction: ConditionRandomChoice,
}

impl RoundDeterminism {
    pub(crate) fn replace_previous_card_repeat_rolls(
        &mut self,
        rolls: impl IntoIterator<Item = PreviousCardRepeatRoll>,
    ) {
        self.previous_card_repeat_rolls.clear();
        self.previous_card_repeat_rolls.extend(rolls);
    }

    pub(crate) fn take_previous_card_repeat_roll(
        &mut self,
        cast: &SkillActionEvent,
        reaction: SkillRequest,
        opcode: i32,
    ) -> Option<i32> {
        if cast.mode != SkillExecutionMode::Active || cast.card_index <= 0 {
            return None;
        }
        let index = self.previous_card_repeat_rolls.iter().position(|choice| {
            choice.action.source_uid == cast.source_uid
                && choice.action.skill_id == cast.skill_id
                && choice.card_index == cast.card_index
                && choice.reaction.source_uid == reaction.source_uid
                && choice.reaction.skill_id == reaction.skill_id
                && choice.reaction.opcode == opcode
        })?;
        Some(
            self.previous_card_repeat_rolls
                .remove(index)
                .reaction
                .roll
                .clamp(0, 999),
        )
    }
}
