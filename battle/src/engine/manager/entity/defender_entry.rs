use super::{EntityManager, HpManager, RosterLane};
use sonettobuf::Fight;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum DefenderEntryWindow {
    #[default]
    Deferred,
    Immediate,
}

#[derive(Debug, Clone, Default)]
pub(super) struct DefenderEntryState {
    pending: Vec<i64>,
    window: DefenderEntryWindow,
}

impl EntityManager {
    pub(crate) fn seed_defender_entries(&mut self, fight: &Fight, hp: &HpManager) {
        self.defender_entry.pending = fight
            .defender
            .iter()
            .flat_map(|team| team.entitys.iter().chain(&team.sp_entitys))
            .filter_map(|entity| entity.uid)
            .filter(|&uid| hp.current(uid) > 0)
            .collect();
    }

    pub(crate) fn queue_defender_entry(&mut self, uid: i64) {
        if !self.defender_entry.pending.contains(&uid) {
            self.defender_entry.pending.push(uid);
        }
    }

    pub(crate) fn clear_defender_entry(&mut self, uid: i64) {
        self.defender_entry
            .pending
            .retain(|&pending| pending != uid);
    }

    pub(crate) fn take_defender_entries(&mut self, hp: &HpManager) -> Vec<i64> {
        let mut owners = std::mem::take(&mut self.defender_entry.pending);
        owners.retain(|&uid| {
            hp.current(uid) > 0
                && matches!(
                    self.roster_lane(uid),
                    Some(RosterLane::Main | RosterLane::Special)
                )
        });
        owners
    }

    pub(crate) fn defender_entry_window(&self) -> DefenderEntryWindow {
        self.defender_entry.window
    }

    pub(crate) fn set_defender_entry_window(
        &mut self,
        window: DefenderEntryWindow,
    ) -> DefenderEntryWindow {
        std::mem::replace(&mut self.defender_entry.window, window)
    }
}
