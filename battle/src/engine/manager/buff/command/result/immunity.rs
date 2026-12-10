use super::*;

impl BuffChanges {
    pub(in super::super) fn with_timed_immunity_order(mut self, stack_replacement: bool) -> Self {
        let Some(rejected) = self.change.rejected.as_ref() else {
            return self;
        };
        let BuffRejection::TimedImmunity { carrier_uid, .. } = rejected.reason else {
            return self;
        };

        let removals = self.change.removed.iter().map(|removal| {
            (
                removal.buff.uid,
                BuffLifecycleTransition::Removed(removal.clone()),
            )
        });
        let refreshes = self.change.refreshed.iter().map(|refresh| {
            (
                refresh.after.uid,
                BuffLifecycleTransition::Refreshed(refresh.clone()),
            )
        });
        for (uid, transition) in removals.chain(refreshes) {
            if stack_replacement && uid == Some(carrier_uid) {
                self.causing_immunity_charge = Some(transition);
            } else {
                self.lifecycle_transitions.push(transition);
            }
        }
        self.lifecycle_transitions
            .push(BuffLifecycleTransition::Rejected(rejected.clone()));
        self
    }

    pub(crate) fn immunity_charge_in_causing_action(
        &self,
        catalog: crate::catalog::BattleCatalog,
    ) -> Option<Self> {
        let charge = self.causing_immunity_charge.as_ref()?.clone();
        Some(
            Self::without_refresh_echo(catalog, self.origin, charge.change())
                .with_lifecycle_transitions(vec![charge]),
        )
    }
}
