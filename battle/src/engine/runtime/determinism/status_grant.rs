use std::collections::BTreeMap;

use super::RoundDeterminism;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusGrantObservation {
    pub actor: i64,
    pub skill: i32,
    pub applier: i64,
    pub carrier: i32,
    pub applications: BTreeMap<(i64, i32), usize>,
    pub recipients: Vec<i64>,
}

impl RoundDeterminism {
    pub(crate) fn replace_status_grants(&mut self, observed: Vec<StatusGrantObservation>) {
        self.status_grants = observed;
    }

    pub(crate) fn take_status_grants(
        &mut self,
        actor: i64,
        skill: i32,
        applier: i64,
        carrier: i32,
        applications: impl Iterator<Item = (i64, i32)>,
    ) -> Option<Vec<i64>> {
        let index = self.status_grants.iter().position(|entry| {
            entry.actor == actor
                && entry.skill == skill
                && entry.applier == applier
                && entry.carrier == carrier
        })?;
        let observed = self.status_grants.remove(index);
        let mut counts = BTreeMap::new();
        let mut by_target = BTreeMap::new();
        for (uid, status) in applications {
            *counts.entry((uid, status)).or_insert(0) += 1;
            *by_target.entry(uid).or_insert(0usize) += 1;
        }
        if observed.applications.is_empty() || observed.applications != counts {
            return None;
        }
        for uid in &observed.recipients {
            let remaining = by_target.get_mut(uid)?;
            *remaining = remaining.checked_sub(1)?;
        }
        Some(observed.recipients)
    }
}
