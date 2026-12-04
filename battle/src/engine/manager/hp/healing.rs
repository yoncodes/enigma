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
        events
    }
}
