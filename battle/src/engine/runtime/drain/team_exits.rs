use std::collections::HashMap;

use crate::engine::{
    event::payload::BattleEvent, manager::BattleManagers, skill::target::TargetPool,
};

#[derive(Default)]
pub(super) struct BatchTeamExits(HashMap<u64, Vec<i64>>);

impl BatchTeamExits {
    pub(super) fn record(&mut self, batch_id: u64, events: &[BattleEvent]) {
        let mut target_uids = Vec::new();
        for event in events {
            let BattleEvent::EntityDied(death) = event else {
                continue;
            };
            if !target_uids.contains(&death.target_uid) {
                target_uids.push(death.target_uid);
            }
        }
        if !target_uids.is_empty() {
            self.0.insert(batch_id, target_uids);
        }
    }

    pub(super) fn opposing_exit_count(
        &self,
        batch_id: u64,
        source_uid: i64,
        pool: &TargetPool,
        managers: &BattleManagers,
    ) -> Option<i32> {
        let target_uids = self.0.get(&batch_id)?;
        let source_is_attacker = pool.source_is_attacker(source_uid);
        let count = target_uids
            .iter()
            .filter(|&&uid| {
                managers.hp.current(uid) <= 0 && pool.source_is_attacker(uid) != source_is_attacker
            })
            .count();
        Some(count as i32)
    }
}
