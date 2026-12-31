use std::collections::HashMap;

use crate::engine::{
    event::payload::{BattleEvent, ShareRecipient},
    manager::hp::HurtDamageFromType,
};

#[derive(Default)]
pub(super) struct ShareReceipts(HashMap<i64, i32>);

impl ShareReceipts {
    pub(super) fn record(&mut self, events: &[BattleEvent]) {
        for event in events {
            let BattleEvent::DamageShared {
                recipients,
                damage_from: HurtDamageFromType::Skill | HurtDamageFromType::SkillEffect,
                ..
            } = event
            else {
                continue;
            };
            for recipient in recipients {
                let count = self.0.entry(recipient.uid).or_default();
                *count = count.saturating_add(1);
            }
        }
    }

    fn action_receipts(&self) -> Vec<ShareRecipient> {
        self.0
            .iter()
            .map(|(&uid, &action_count)| ShareRecipient { uid, action_count })
            .collect()
    }

    pub(super) fn bind(&self, events: &mut [BattleEvent]) {
        for event in events {
            match event {
                BattleEvent::DamageShared {
                    recipients,
                    action_receipts,
                    ..
                } => {
                    for recipient in recipients {
                        if let Some(count) = self.0.get(&recipient.uid) {
                            recipient.action_count = *count;
                        }
                    }
                    *action_receipts = self.action_receipts();
                }
                BattleEvent::Hit(hit) => {
                    if let Some(count) = self.0.get(&hit.target_uid) {
                        hit.received_share_count = *count;
                    }
                    hit.action_receipts = self.action_receipts();
                }
                _ => {}
            }
        }
    }
}
