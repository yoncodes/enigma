use super::RoundDeterminism;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConduitAimSlot {
    pub source_uid: i64,
    pub device_index: i32,
    pub skill_position: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConduitAimChoice {
    pub slot: ConduitAimSlot,
    pub skill_id: Option<i32>,
    pub targets: Vec<i64>,
}

impl ConduitAimChoice {
    pub(crate) fn target(&self, mut candidates: impl ExactSizeIterator<Item = i64>) -> Option<i64> {
        self.targets.first().copied().filter(|_| {
            self.targets.len() == candidates.len()
                && candidates.all(|uid| self.targets.contains(&uid))
        })
    }
}

impl RoundDeterminism {
    pub(crate) fn replace_conduit_aims(
        &mut self,
        choices: impl IntoIterator<Item = ConduitAimChoice>,
    ) {
        self.conduit_aims = choices.into_iter().collect();
    }

    pub(crate) fn take_conduit_aim(
        &mut self,
        slot: ConduitAimSlot,
        skill_id: Option<i32>,
    ) -> Option<ConduitAimChoice> {
        let index = self
            .conduit_aims
            .iter()
            .position(|choice| choice.slot == slot)?;
        let choice = self.conduit_aims.remove(index)?;
        if choice.skill_id != skill_id {
            self.conduit_aims.retain(|choice| choice.slot != slot);
            return None;
        }
        Some(choice)
    }
}
