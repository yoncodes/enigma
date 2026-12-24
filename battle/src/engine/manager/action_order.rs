use std::collections::HashMap;

use crate::engine::skill::action::SkillExecutionMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveActionOrder {
    source_uid: i64,
    skill_id: i32,
    card_index: i32,
    order: i32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ActionOrderManager {
    team_counts: HashMap<i32, i32>,
    active: Option<ActiveActionOrder>,
}

impl ActionOrderManager {
    pub(crate) fn begin_round(&mut self) {
        self.team_counts.clear();
        self.active = None;
    }

    pub(crate) fn begin_action(
        &mut self,
        team_type: i32,
        source_uid: i64,
        skill_id: i32,
        card_index: i32,
    ) -> i32 {
        let count = self.team_counts.entry(team_type).or_default();
        *count = count.saturating_add(1);
        let order = *count;
        self.active = Some(ActiveActionOrder {
            source_uid,
            skill_id,
            card_index,
            order,
        });
        order
    }

    pub(crate) fn end_action(&mut self) {
        self.active = None;
    }

    pub(crate) fn order_for(
        &self,
        source_uid: i64,
        skill_id: i32,
        card_index: i32,
        mode: SkillExecutionMode,
    ) -> Option<i32> {
        let active = self.active?;
        (mode == SkillExecutionMode::Active
            && active.source_uid == source_uid
            && active.skill_id == skill_id
            && active.card_index == card_index)
            .then_some(active.order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_action_order_independently_per_team_and_resets_each_round() {
        let mut manager = ActionOrderManager::default();

        assert_eq!(manager.begin_action(1, 10, 31260121, 1), 1);
        assert_eq!(
            manager.order_for(10, 31260121, 1, SkillExecutionMode::Active),
            Some(1)
        );
        manager.end_action();
        assert_eq!(
            manager.order_for(10, 31260121, 1, SkillExecutionMode::Active),
            None
        );

        assert_eq!(manager.begin_action(1, 11, 308801211, 3), 2);
        assert_eq!(
            manager.order_for(11, 308801211, 3, SkillExecutionMode::Active),
            Some(2)
        );
        assert_eq!(
            manager.order_for(11, 308801211, 0, SkillExecutionMode::Active),
            None
        );
        assert_eq!(
            manager.order_for(11, 31260181, 0, SkillExecutionMode::Nested),
            None
        );
        assert_eq!(
            manager.order_for(11, 308801211, 3, SkillExecutionMode::DeviceCard),
            None
        );
        manager.end_action();

        assert_eq!(manager.begin_action(2, -1, 117373073, 1), 1);
        assert_eq!(
            manager.order_for(-1, 117373073, 1, SkillExecutionMode::Active),
            Some(1)
        );
        manager.end_action();

        manager.begin_round();
        assert_eq!(manager.begin_action(1, 10, 31260121, 1), 1);
        assert_eq!(manager.begin_action(2, -1, 117373073, 1), 1);
    }
}
