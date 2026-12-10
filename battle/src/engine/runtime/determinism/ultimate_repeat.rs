use crate::engine::skill::action::SkillRequest;

use super::RoundDeterminism;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UltimateRepeatTargets {
    pub rule: SkillRequest,
    pub cause_skill_id: i32,
    pub candidates: Vec<i64>,
    pub selected: Vec<i64>,
}

impl RoundDeterminism {
    pub(crate) fn replace_ultimate_repeat_targets(&mut self, observed: Vec<UltimateRepeatTargets>) {
        self.ultimate_repeat_targets = observed;
    }

    pub(crate) fn take_ultimate_repeat_targets(
        &mut self,
        rule: SkillRequest,
        cause_skill_id: i32,
        candidates: &[i64],
    ) -> Option<Vec<i64>> {
        let index = self
            .ultimate_repeat_targets
            .iter()
            .position(|entry| entry.rule == rule && entry.cause_skill_id == cause_skill_id)?;
        let choice = self.ultimate_repeat_targets.remove(index);
        (choice.candidates.len() == candidates.len()
            && choice.candidates.iter().all(|uid| candidates.contains(uid))
            && choice.selected.iter().all(|uid| candidates.contains(uid)))
        .then_some(choice.selected)
    }
}
