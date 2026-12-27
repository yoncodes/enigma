use std::collections::HashMap;

use super::ToughnessChange;

#[derive(Debug, Clone, Default)]
pub(super) struct OverflowRecord {
    amounts: HashMap<i64, i64>,
}

impl OverflowRecord {
    pub(super) fn record(&mut self, change: ToughnessChange) {
        if !change.broke {
            return;
        }
        let before = change.before;
        let crossed = i64::from(before.point) * i64::from(before.segment_value);
        let overflow = i64::from(change.reduction) - i64::from(before.value) - crossed;
        if overflow > 0 {
            let amount = self.amounts.entry(change.target_uid).or_default();
            *amount = amount.saturating_add(overflow);
        }
    }

    pub(super) fn settle(&mut self, uid: i64, loss: Option<i32>) -> i64 {
        let amount = self.amounts.remove(&uid).unwrap_or_default();
        if loss.is_none() {
            return 0;
        }
        amount
    }

    pub(super) fn clear(&mut self, uid: i64) {
        self.amounts.remove(&uid);
    }
}
