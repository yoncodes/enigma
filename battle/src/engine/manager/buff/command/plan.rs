use super::*;

const PROVOKE_REAPPLY_UID_RESERVATIONS: i32 = 1;

impl BuffManager {
    #[cfg(test)]
    pub(super) fn plan(
        &self,
        hp: &HpManager,
        command: BuffCommand,
    ) -> Result<BuffPlan, BuffCommandError> {
        self.plan_with_source_attack(hp, command, GrantInputs::default())
    }

    #[cfg(test)]
    pub(in crate::engine::manager::buff) fn plan_grant(
        &self,
        hp: &HpManager,
        request: GrantRequest,
    ) -> Result<GrantPlan, BuffCommandError> {
        self.plan_grant_with_source_attack(hp, request, GrantInputs::default())
    }
}

mod attack;
mod grant;
mod state;
mod transition;
