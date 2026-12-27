use crate::engine::{
    event::payload::{BattleEvent, EntityDiedEvent},
    manager::hp::{HpCommand, HpManager, PendingDeath},
    runtime::{executor::RuleOutcome, skill::SkillOpTrigger},
    skill::{
        condition::registry::ENTITY_DEAD_KEY,
        rule::{
            DefinitionKey,
            output::{BattleCommand, RuleOp},
        },
    },
};

struct Settlement {
    pending: Vec<PendingDeath>,
    recovered: Vec<PendingDeath>,
    redefeated: Vec<PendingDeath>,
}

#[derive(Default)]
pub(in crate::engine::runtime::drain) struct Settlements {
    scopes: Vec<Settlement>,
    published_deaths: Vec<PendingDeath>,
}

impl Settlements {
    pub(in crate::engine::runtime::drain) fn enter(&mut self, pending: &[PendingDeath]) {
        self.scopes.push(Settlement {
            pending: pending.to_vec(),
            recovered: Vec::new(),
            redefeated: Vec::new(),
        });
    }

    pub(in crate::engine::runtime::drain) fn leave(&mut self) -> Vec<PendingDeath> {
        self.scopes
            .pop()
            .map(|scope| scope.redefeated)
            .unwrap_or_default()
    }

    pub(in crate::engine::runtime::drain) fn record_published_death(
        &mut self,
        death: PendingDeath,
    ) {
        if !self.published_deaths.contains(&death) {
            self.published_deaths.push(death);
        }
    }

    pub(in crate::engine::runtime::drain) fn take_published_death(
        &mut self,
        death: PendingDeath,
    ) -> bool {
        let Some(index) = self
            .published_deaths
            .iter()
            .position(|published| *published == death)
        else {
            return false;
        };
        self.published_deaths.remove(index);
        true
    }

    fn recovering(&self, target_uid: i64) -> Option<usize> {
        self.scopes.iter().rposition(|scope| {
            scope
                .recovered
                .iter()
                .any(|death| death.transition().target_uid == target_uid)
        })
    }

    // A subject defeated again while its recovered defeat is still settling
    // stays with that settlement instead of starting a second defeat.
    pub(in crate::engine::runtime::drain) fn hold_redefeat_events(
        &self,
        events: &mut Vec<BattleEvent>,
    ) {
        events.retain(|event| {
            !matches!(event, BattleEvent::EntityDied(death)
                if self.recovering(death.target_uid).is_some())
        });
    }

    pub(in crate::engine::runtime::drain) fn absorb_redefeats(
        &mut self,
        deaths: &mut Vec<PendingDeath>,
    ) {
        deaths.retain(|&death| {
            let Some(index) = self.recovering(death.transition().target_uid) else {
                return true;
            };
            self.scopes[index].redefeated.push(death);
            false
        });
    }

    pub(in crate::engine::runtime::drain) fn in_progress(&self) -> bool {
        !self.scopes.is_empty()
    }

    pub(in crate::engine::runtime::drain) fn current_pending_deaths(&self) -> &[PendingDeath] {
        self.scopes
            .last()
            .map(|scope| scope.pending.as_slice())
            .unwrap_or(&[])
    }

    pub(in crate::engine::runtime::drain) fn is_primary(&self, death: PendingDeath) -> bool {
        self.scopes
            .first()
            .is_none_or(|scope| scope.pending.contains(&death))
    }

    fn pending(&self, event: &EntityDiedEvent) -> Option<(usize, PendingDeath)> {
        for (index, scope) in self.scopes.iter().enumerate().rev() {
            let mut matches = scope.pending.iter().copied().filter(|death| {
                let transition = death.transition();
                transition.source_uid == event.source_uid
                    && transition.target_uid == event.target_uid
            });
            if let Some(death) = matches.next() {
                return matches.next().is_none().then_some((index, death));
            }
        }
        None
    }

    pub(in crate::engine::runtime::drain) fn recovery(
        &self,
        hp: &HpManager,
        trigger: &SkillOpTrigger,
        command: &RuleOp,
    ) -> Option<(usize, PendingDeath)> {
        let RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal))) = command else {
            return None;
        };
        let SkillOpTrigger::Event(BattleEvent::EntityDied(event)) = trigger else {
            return None;
        };
        if heal.target_uid != event.target_uid {
            return None;
        }
        self.pending(event)
            .filter(|&(_, death)| hp.is_current_death(death))
    }

    pub(in crate::engine::runtime::drain) fn record_recovery(
        &mut self,
        (index, death): (usize, PendingDeath),
        outcome: &RuleOutcome,
    ) {
        if let RuleOutcome::Hp(heal) = outcome
            && heal
                .changes
                .hp
                .is_some_and(|change| change.before == 0 && change.after > 0)
        {
            self.scopes[index].recovered.push(death);
        }
    }

    pub(in crate::engine::runtime::drain) fn canceled_reaction(
        &self,
        hp: &HpManager,
        trigger: &SkillOpTrigger,
        condition: Option<DefinitionKey>,
    ) -> bool {
        condition == Some(ENTITY_DEAD_KEY)
            && matches!(
                trigger,
                SkillOpTrigger::Event(BattleEvent::EntityDied(event))
                    if hp.current(event.target_uid) > 0 && self.pending(event).is_some_and(|(index, death)| {
                        self.scopes[index].recovered.contains(&death)
                    })
            )
    }
}

#[cfg(test)]
mod tests;
