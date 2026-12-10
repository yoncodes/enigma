use super::RoundDeterminism;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConditionOutcomes {
    pub skill_id: i32,
    pub source_uid: i64,
    pub opcode: i32,
    pub passes: usize,
    pub misses: usize,
}

impl RoundDeterminism {
    pub fn replace_condition_outcomes(&mut self, outcomes: Vec<ConditionOutcomes>) {
        self.condition_outcomes = outcomes;
    }

    pub(super) fn take_condition_outcome(
        &mut self,
        skill_id: i32,
        source_uid: i64,
        opcode: i32,
    ) -> Option<i32> {
        let index = self.condition_outcomes.iter().position(|entry| {
            entry.skill_id == skill_id && entry.source_uid == source_uid && entry.opcode == opcode
        })?;
        let entry = self.condition_outcomes[index];
        let remaining = entry.passes.checked_add(entry.misses)?;
        let passed = match (entry.passes, entry.misses) {
            (0, 0) => return None,
            (_, 0) => true,
            (0, _) => false,
            _ => self.lua_random_index(remaining)? < entry.passes,
        };
        if remaining == 1 {
            self.condition_outcomes.remove(index);
        } else if passed {
            self.condition_outcomes[index].passes -= 1;
        } else {
            self.condition_outcomes[index].misses -= 1;
        }
        Some(if passed { 0 } else { 999 })
    }
}
