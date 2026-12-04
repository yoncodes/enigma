use super::{HpCommand, HpHealKind};
use crate::engine::{
    event::payload::{BattleEvent, HealResolvedEvent},
    manager::HpExecution,
};

pub(crate) struct ResolvedHeal {
    amount: i32,
    kind: HpHealKind,
}

pub(in crate::engine::manager) fn resolved_heal(command: HpCommand) -> Option<ResolvedHeal> {
    let HpCommand::Heal(heal) = command else {
        return None;
    };
    matches!(heal.kind, HpHealKind::Normal | HpHealKind::Critical).then_some(ResolvedHeal {
        amount: heal.amount,
        kind: heal.kind,
    })
}

impl HpExecution {
    pub(crate) fn critical_heal(&self) -> bool {
        self.changes.hp.is_some()
            && self
                .resolved_heal
                .as_ref()
                .is_some_and(|heal| heal.kind == HpHealKind::Critical)
    }

    pub(crate) fn events(&self) -> Vec<BattleEvent> {
        let mut events = self.changes.events();
        if let Some(heal) = &self.resolved_heal {
            events.push(BattleEvent::HealResolved(HealResolvedEvent {
                source_uid: self.changes.source_uid,
                target_uid: self.changes.target_uid,
                amount: heal.amount,
                cast: None,
            }));
        }
        events.extend(self.leech_events());
        events
    }

    // The hit's leech heal settles after the hit, as its own event group.
    pub(crate) fn event_groups(&self) -> Vec<Vec<BattleEvent>> {
        let mut events = self.events();
        let leech = events.split_off(events.len() - self.leech_events().len());
        [events, leech]
            .into_iter()
            .filter(|events| !events.is_empty())
            .collect()
    }

    fn leech_events(&self) -> Vec<BattleEvent> {
        self.changes
            .leech
            .iter()
            .flat_map(|leech| leech.events())
            .collect()
    }
}
