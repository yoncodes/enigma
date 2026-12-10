use std::collections::HashMap;

use crate::engine::{event::payload::BattleEvent, runtime::record::FramePath};

#[derive(Default)]
pub(super) struct Chains(HashMap<FramePath, PaidAssist>);

struct PaidAssist {
    owner_uid: i64,
    grants: Vec<i64>,
}

impl Chains {
    pub(super) fn begin(&mut self, path: FramePath, owner_uid: i64) {
        self.0.entry(path).or_insert_with(|| PaidAssist {
            owner_uid,
            grants: Vec::new(),
        });
    }

    pub(super) fn cancel(&mut self, path: &[usize]) {
        self.0.remove(path);
    }

    pub(super) fn record_grants(&mut self, path: &[usize], events: &[BattleEvent]) {
        let Some(root) = self.root(path) else { return };
        let cast = self.0.get_mut(root).expect("paid assist chain");
        cast.grants.extend(events.iter().filter_map(|event| {
            let BattleEvent::BuffAdded(change) = event else {
                return None;
            };
            (change.source_uid == cast.owner_uid && change.target_uid == cast.owner_uid)
                .then_some(change.buff_uid)
        }));
    }

    pub(super) fn grants(&self, path: &[usize]) -> &[i64] {
        self.root(path)
            .map_or(&[], |root| self.0[root].grants.as_slice())
    }

    fn root<'a>(&self, path: &'a [usize]) -> Option<&'a [usize]> {
        (1..=path.len())
            .map(|depth| &path[..depth])
            .find(|prefix| self.0.contains_key(*prefix))
    }
}
