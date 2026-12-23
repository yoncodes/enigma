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
    pub(crate) fn parts(&self) -> impl Iterator<Item = &Self> {
        self.redirected.as_deref().into_iter().chain([self])
    }

    pub(crate) fn take_deaths(&mut self) -> Vec<super::PendingDeath> {
        let mut deaths = self
            .redirected
            .iter_mut()
            .flat_map(|hit| hit.changes.take_deaths_with_shares())
            .collect::<Vec<_>>();
        deaths.extend(self.changes.take_deaths_with_shares());
        deaths
    }

    pub(crate) fn critical_heal(&self) -> bool {
        self.changes.hp.is_some()
            && self
                .resolved_heal
                .as_ref()
                .is_some_and(|heal| heal.kind == HpHealKind::Critical)
    }

    pub(crate) fn events(&self) -> Vec<BattleEvent> {
        let mut events: Vec<_> = self
            .redirected
            .iter()
            .flat_map(|hit| hit.events())
            .chain(
                self.injury_bank
                    .iter()
                    .flat_map(|settlement| settlement.events()),
            )
            .collect();
        self.extend_post_bank_events(&mut events);
        events
    }

    pub(crate) fn post_injury_bank_events(&self) -> Vec<BattleEvent> {
        let mut events: Vec<_> = self
            .redirected
            .iter()
            .flat_map(|hit| hit.post_injury_bank_events())
            .chain(
                self.injury_bank
                    .iter()
                    .flat_map(|settlement| settlement.update_events()),
            )
            .collect();
        self.extend_post_bank_events(&mut events);
        events
    }

    // The hit's leech heal settles after the hit, as its own event group.
    pub(crate) fn event_groups(&self) -> Vec<Vec<BattleEvent>> {
        self.split_leech_group(self.events())
    }

    pub(crate) fn post_injury_bank_event_groups(&self) -> Vec<Vec<BattleEvent>> {
        self.split_leech_group(self.post_injury_bank_events())
    }

    fn extend_post_bank_events(&self, events: &mut Vec<BattleEvent>) {
        events.extend(self.changes.events());
        if let Some(heal) = &self.resolved_heal {
            events.push(BattleEvent::HealResolved(HealResolvedEvent {
                source_uid: self.changes.source_uid,
                target_uid: self.changes.target_uid,
                amount: heal.amount,
                cast: None,
                from_buff: self.changes.origin.domain
                    == crate::engine::skill::rule::RuleDomain::BuffAct,
            }));
        }
        events.extend(self.leech_events());
    }

    fn split_leech_group(&self, mut events: Vec<BattleEvent>) -> Vec<Vec<BattleEvent>> {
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
