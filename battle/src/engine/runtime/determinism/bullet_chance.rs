use crate::engine::{event::payload::BuffFeatureTriggeredEvent, skill::action::SkillRequest};

use super::{ConditionRandomChoice, RoundDeterminism};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BulletCharge {
    pub action_skill_id: i32,
    pub owner_uid: i64,
    pub target_uid: i64,
    pub buff_id: i32,
    pub act_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulletConditionRoll {
    pub charge: BulletCharge,
    pub reaction: ConditionRandomChoice,
}

impl RoundDeterminism {
    pub(crate) fn replace_bullet_condition_rolls(
        &mut self,
        rolls: impl IntoIterator<Item = BulletConditionRoll>,
    ) {
        self.bullet_condition_rolls.clear();
        self.bullet_condition_rolls.extend(rolls);
    }

    pub(crate) fn take_bullet_condition_roll(
        &mut self,
        event: &BuffFeatureTriggeredEvent,
        reaction: SkillRequest,
        opcode: i32,
    ) -> Option<i32> {
        if event.source_uid != event.owner_uid {
            return None;
        }
        let charge = BulletCharge {
            action_skill_id: event.action_skill_id,
            owner_uid: event.owner_uid,
            target_uid: event.target_uid,
            buff_id: event.buff_id,
            act_id: event.act_id,
        };
        let index = self.bullet_condition_rolls.iter().position(|choice| {
            choice.charge == charge
                && choice.reaction.source_uid == reaction.source_uid
                && choice.reaction.skill_id == reaction.skill_id
                && choice.reaction.opcode == opcode
        })?;
        Some(
            self.bullet_condition_rolls
                .remove(index)
                .reaction
                .roll
                .clamp(0, 999),
        )
    }
}
