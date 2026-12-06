use super::{EntityManager, HpManager, RosterLane};
use sonettobuf::Fight;

impl EntityManager {
    pub(crate) fn seed_defender_entries(&mut self, fight: &Fight, hp: &HpManager) {
        self.pending_defender_entries = fight
            .defender
            .iter()
            .flat_map(|team| team.entitys.iter().chain(&team.sp_entitys))
            .filter_map(|entity| entity.uid)
            .filter(|&uid| hp.current(uid) > 0)
            .collect();
    }

    pub(crate) fn queue_defender_entry(&mut self, uid: i64) {
        if !self.pending_defender_entries.contains(&uid) {
            self.pending_defender_entries.push(uid);
        }
    }

    pub(crate) fn take_defender_entries(&mut self, hp: &HpManager) -> Vec<i64> {
        let mut owners = std::mem::take(&mut self.pending_defender_entries);
        owners.retain(|&uid| {
            hp.current(uid) > 0
                && matches!(
                    self.roster_lane(uid),
                    Some(RosterLane::Main | RosterLane::Special)
                )
        });
        owners
    }
}
