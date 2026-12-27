use super::{BattleManagers, BuffPlan, HpManager, HpPlan, buff, hp, hp_loss};
use crate::engine::{
    event::payload::{BattleEvent, HealCast, HealResolvedEvent},
    skill::buff_act::injury_bank::damage,
};

pub(super) struct Projection {
    pub(super) shares: Vec<(i64, i32)>,
    pub(super) changes: hp::HpChanges,
    pub(super) banks: Vec<Plan>,
}

pub(super) fn settle(
    managers: &mut BattleManagers,
    plan: &HpPlan,
) -> Result<Projection, hp::HpCommandError> {
    let mut gains: Vec<damage::Gain> = Vec::new();
    let mut budget = None;
    loop {
        let mut hp = managers.hp.clone();
        for &heal in gains.iter().flat_map(|gain| &gain.heals) {
            apply_heal(&mut hp, heal);
        }
        let mut shares = Vec::new();
        let mut bank_losses = Vec::new();
        for &command in plan.share.iter().flat_map(|share| &share.shares) {
            let changes = hp.commit_validated_command(command, hp::DamageSettlement::default());
            hp.validate_segment_loss(&changes)?;
            shares.extend(hp_loss(&changes));
            bank_losses.extend(bank_loss(&changes));
        }
        let changes = plan.commit_damage(&mut hp);
        hp.validate_segment_loss(&changes)?;
        let mut next = Vec::new();
        for (uid, amount) in bank_losses.into_iter().chain(bank_loss(&changes)) {
            next.extend(damage::plan(managers, uid, amount)?);
        }
        // A threshold heal can expose more HP to the hit that triggered it.
        let current_heals = gains.iter().flat_map(|gain| &gain.heals);
        let next_heals = next.iter().flat_map(|gain| &gain.heals);
        if current_heals.eq(next_heals) {
            let banks = next
                .into_iter()
                .map(|gain| Plan::prepare(managers, gain))
                .collect::<Result<_, _>>()?;
            return Ok(Projection {
                shares,
                changes,
                banks,
            });
        }
        let remaining = budget.get_or_insert_with(|| {
            next.iter()
                .map(|gain| gain.remaining_crossings)
                .sum::<usize>()
        });
        *remaining = remaining
            .checked_sub(1)
            .ok_or(hp::HpCommandError::InjuryBankDidNotConverge)?;
        gains = next;
    }
}

pub(crate) struct Plan {
    update: BuffPlan,
    heals: Vec<hp::HpHeal>,
}

impl Plan {
    fn prepare(
        managers: &mut BattleManagers,
        gain: damage::Gain,
    ) -> Result<Self, hp::HpCommandError> {
        for &heal in &gain.heals {
            managers.hp.validate_command(hp::HpCommand::Heal(heal))?;
        }
        let update = managers
            .plan_buff(gain.update, None)
            .map_err(|_| hp::HpCommandError::InvalidHpLossState)?;
        managers.commit_buff(update.clone());
        Ok(Self {
            update,
            heals: gain.heals,
        })
    }

    pub(crate) fn has_heals(&self) -> bool {
        !self.heals.is_empty()
    }

    pub(super) fn project_heals(&self, hp: &mut HpManager) {
        for &heal in &self.heals {
            apply_heal(hp, heal);
        }
    }

    pub(crate) fn commit_update(
        self,
        managers: &mut BattleManagers,
    ) -> (buff::BuffChanges, Vec<hp::HpHeal>) {
        (managers.commit_buff(self.update), self.heals)
    }

    pub(super) fn commit(self, managers: &mut BattleManagers) -> Settlement {
        Settlement {
            update: managers.commit_buff(self.update),
            heals: self
                .heals
                .into_iter()
                .map(|heal| commit_heal(managers, heal))
                .collect(),
        }
    }
}

pub(crate) fn commit_heal(managers: &mut BattleManagers, heal: hp::HpHeal) -> (hp::HpChanges, i32) {
    (apply_heal(&mut managers.hp, heal), heal.amount)
}

pub(crate) fn heal_events(changes: &hp::HpChanges, amount: i32) -> Vec<BattleEvent> {
    changes
        .events()
        .into_iter()
        .chain([BattleEvent::HealResolved(HealResolvedEvent {
            source_uid: changes.source_uid,
            target_uid: changes.target_uid,
            amount,
            cast: Some(HealCast::Passive),
            from_buff: false,
        })])
        .collect()
}

fn bank_loss(changes: &hp::HpChanges) -> Option<(i64, i32)> {
    if changes.kill.is_some() {
        return None;
    }
    let change = changes.hp.filter(hp::HpChange::is_loss)?;
    let amount = if changes.damage.is_some() {
        change
            .display_amount
            .unwrap_or_else(|| change.delta.saturating_abs())
    } else if let Some(requested) = changes.requested_loss {
        requested
    } else {
        change.delta.saturating_abs()
    };
    Some((change.target_uid, amount))
}

fn apply_heal(hp: &mut HpManager, heal: hp::HpHeal) -> hp::HpChanges {
    hp.commit_validated_command(hp::HpCommand::Heal(heal), hp::DamageSettlement::default())
}

pub(crate) struct Settlement {
    pub(crate) update: buff::BuffChanges,
    pub(crate) heals: Vec<(hp::HpChanges, i32)>,
}

impl Settlement {
    pub(crate) fn events(&self) -> impl Iterator<Item = BattleEvent> + '_ {
        self.update.events().into_iter().chain(
            self.heals
                .iter()
                .flat_map(|(changes, amount)| heal_events(changes, *amount)),
        )
    }

    pub(crate) fn update_events(&self) -> impl Iterator<Item = BattleEvent> + '_ {
        self.update.events().into_iter()
    }
}
