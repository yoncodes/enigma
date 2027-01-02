#[cfg(test)]
use super::hp::HpChanges;

use std::collections::{HashMap, HashSet, VecDeque};

use super::{
    BattleManagers, HpCommit, HpExecution,
    hp::{HpCommand, HpCommandError, HpManager, LinkedHit},
};

#[derive(Clone)]
enum BatchPart {
    Direct(Vec<HpCommand>),
    Linked(LinkedHit),
}

#[derive(Clone)]
enum ActiveBatchPart {
    Direct(VecDeque<HpCommand>),
    Linked(VecDeque<HpCommand>),
}

pub(crate) struct PreparedHpHit {
    plan: super::hp_ops::HpPlan,
}

impl PreparedHpHit {
    pub(crate) fn take_injury_bank(&mut self) -> Vec<super::hp_ops::injury_bank::Plan> {
        std::mem::take(&mut self.plan.injury_bank)
    }

    pub(crate) fn commit_damage(
        self,
        managers: &mut BattleManagers,
        settled_banks: Vec<super::hp_ops::injury_bank::Settlement>,
    ) -> HpExecution {
        let mut commit = managers.commit_hp(self.plan);
        commit.injury_bank = settled_banks;
        managers.finish_hp_execution(commit)
    }
}

#[derive(Clone)]
pub(crate) struct HpBatchStepper {
    parts: VecDeque<BatchPart>,
    active_part: Option<ActiveBatchPart>,
    pending_commands: VecDeque<(HpCommand, usize)>,
    targets_by_team: HashMap<i32, HashSet<i64>>,
}

impl HpBatchStepper {
    pub(crate) fn from_single(command: HpCommand, managers: &BattleManagers) -> Self {
        Self::from_parts(vec![BatchPart::Direct(vec![command])], managers)
    }

    pub(crate) fn from_batch(commands: Vec<HpCommand>, managers: &BattleManagers) -> Self {
        Self::from_parts(vec![BatchPart::Direct(commands)], managers)
    }

    pub(crate) fn from_linked(hits: Vec<LinkedHit>, managers: &BattleManagers) -> Self {
        Self::from_parts(hits.into_iter().map(BatchPart::Linked).collect(), managers)
    }

    fn from_parts(mut parts: Vec<BatchPart>, managers: &BattleManagers) -> Self {
        parts.retain(|part| part.eligible(&managers.hp));
        let targets_by_team = collect_targets_by_team(managers, &parts);
        Self {
            parts: parts.into(),
            active_part: None,
            pending_commands: VecDeque::new(),
            targets_by_team,
        }
    }

    pub(crate) fn has_injury_bank_heals(
        &self,
        managers: &BattleManagers,
    ) -> Result<bool, HpCommandError> {
        let mut probe = self.clone();
        let mut staged = managers.clone();
        let mut shared_values = HashMap::new();
        let mut share_spent = HashMap::new();
        let mut has_heals = false;
        while let Some((command, target_count)) = probe.next_command(&staged) {
            let mut plan = staged.plan_hp(
                command,
                target_count,
                &staged.hp,
                &mut shared_values,
                &mut share_spent,
            )?;
            staged.prepare_damage_state(&mut plan)?;
            has_heals |= plan
                .injury_bank
                .iter()
                .any(super::hp_ops::injury_bank::Plan::has_heals);
            staged.commit_hp_preview(&plan);
        }
        Ok(has_heals)
    }

    pub(crate) fn next_hit(
        &mut self,
        managers: &BattleManagers,
    ) -> Result<Option<PreparedHpHit>, HpCommandError> {
        let Some((command, target_count)) = self.next_command(managers) else {
            return Ok(None);
        };
        let mut shared_values = HashMap::new();
        let mut share_spent = HashMap::new();
        let mut plan = managers.plan_hp(
            command,
            target_count,
            &managers.hp,
            &mut shared_values,
            &mut share_spent,
        )?;
        let mut staged = managers.clone();
        staged.prepare_damage_state(&mut plan)?;
        Ok(Some(PreparedHpHit { plan }))
    }

    fn next_command(&mut self, managers: &BattleManagers) -> Option<(HpCommand, usize)> {
        loop {
            if let Some(next) = self.pending_commands.pop_front() {
                return Some(next);
            }
            if let Some(active) = self.active_part.as_mut() {
                let (is_linked, command) = match active {
                    ActiveBatchPart::Direct(commands) => (false, commands.pop_front()),
                    ActiveBatchPart::Linked(commands) => (true, commands.pop_front()),
                };
                let Some(mut command) = command else {
                    self.active_part = None;
                    continue;
                };
                if is_linked && managers.hp.current(target(command)) <= 0 {
                    continue;
                }
                let target_count = match command {
                    HpCommand::Damage(damage)
                    | HpCommand::MergedDotDamage { damage, .. }
                    | HpCommand::SettleAccumulatedDamage(damage)
                    | HpCommand::PreCappedMultiHitDamage(damage) => managers
                        .entity
                        .team_type(damage.target_uid)
                        .and_then(|team| self.targets_by_team.get(&team))
                        .map_or(1, HashSet::len),
                    _ => 1,
                };
                let redirected =
                    crate::engine::skill::buff_act::absorb_hurt::route(managers, &mut command);
                for command in redirected.into_iter().chain([command]) {
                    self.pending_commands.push_back((command, target_count));
                }
                continue;
            }
            let part = self.parts.pop_front()?;
            if !part.eligible(&managers.hp) {
                continue;
            }
            self.active_part = Some(match part {
                BatchPart::Direct(commands) => ActiveBatchPart::Direct(commands.into()),
                BatchPart::Linked(hit) => ActiveBatchPart::Linked(hit.commands.into()),
            });
        }
    }
}

fn collect_targets_by_team(
    managers: &BattleManagers,
    parts: &[BatchPart],
) -> HashMap<i32, HashSet<i64>> {
    let mut targets_by_team = HashMap::<i32, HashSet<i64>>::new();
    for command in parts.iter().flat_map(BatchPart::commands) {
        if let HpCommand::Damage(damage)
        | HpCommand::MergedDotDamage { damage, .. }
        | HpCommand::SettleAccumulatedDamage(damage)
        | HpCommand::PreCappedMultiHitDamage(damage) = command
            && damage.amount > 0
            && (!matches!(
                command,
                HpCommand::Damage(_)
                    | HpCommand::MergedDotDamage { .. }
                    | HpCommand::PreCappedMultiHitDamage(_)
            ) || crate::engine::skill::buff_act::fixed_hurt::amount(
                &managers.buff,
                &managers.hp,
                damage.target_uid,
            )
            .is_none_or(|amount| amount > 0))
            && let Some(team) = managers.entity.team_type(damage.target_uid)
        {
            targets_by_team
                .entry(team)
                .or_default()
                .insert(damage.target_uid);
        }
    }
    targets_by_team
}

impl BatchPart {
    fn commands(&self) -> &[HpCommand] {
        match self {
            Self::Direct(commands) => commands,
            Self::Linked(hit) => &hit.commands,
        }
    }

    fn eligible(&self, hp: &HpManager) -> bool {
        match self {
            Self::Direct(_) => true,
            Self::Linked(hit) => hp.current(hit.target_uid) > 0,
        }
    }
}

impl BattleManagers {
    #[cfg(test)]
    pub(crate) fn execute_hp_batch(
        &mut self,
        commands: Vec<HpCommand>,
    ) -> Result<Vec<HpChanges>, HpCommandError> {
        self.commit_hp_batch(vec![BatchPart::Direct(commands)])
            .map(|commits| commits.into_iter().map(|commit| commit.changes).collect())
    }

    pub(crate) fn execute_rule_hp_batch(
        &mut self,
        commands: Vec<HpCommand>,
    ) -> Result<Vec<HpExecution>, HpCommandError> {
        self.execute_hp_parts(vec![BatchPart::Direct(commands)])
    }

    pub(crate) fn execute_linked_damage(
        &mut self,
        hits: Vec<LinkedHit>,
    ) -> Result<Vec<HpExecution>, HpCommandError> {
        self.execute_hp_parts(hits.into_iter().map(BatchPart::Linked).collect())
    }

    fn execute_hp_parts(
        &mut self,
        parts: Vec<BatchPart>,
    ) -> Result<Vec<HpExecution>, HpCommandError> {
        let commits = self.commit_hp_batch(parts)?;
        Ok(commits
            .into_iter()
            .map(|commit| self.finish_hp_execution(commit))
            .collect())
    }

    fn commit_hp_batch(
        &mut self,
        mut parts: Vec<BatchPart>,
    ) -> Result<Vec<HpCommit>, HpCommandError> {
        parts.retain(|part| part.eligible(&self.hp));
        let targets_by_team = collect_targets_by_team(self, &parts);
        let mut staged = self.clone();
        let mut shared_values = HashMap::new();
        let mut share_spent = HashMap::new();
        let mut plans = Vec::new();
        for part in parts {
            if !part.eligible(&staged.hp) {
                continue;
            }
            for mut command in part.commands().iter().copied() {
                if matches!(part, BatchPart::Linked(_)) && staged.hp.current(target(command)) <= 0 {
                    continue;
                }
                let target_count = match command {
                    HpCommand::Damage(damage)
                    | HpCommand::MergedDotDamage { damage, .. }
                    | HpCommand::SettleAccumulatedDamage(damage)
                    | HpCommand::PreCappedMultiHitDamage(damage) => self
                        .entity
                        .team_type(damage.target_uid)
                        .and_then(|team| targets_by_team.get(&team))
                        .map_or(1, HashSet::len),
                    _ => 1,
                };
                let redirected =
                    crate::engine::skill::buff_act::absorb_hurt::route(&staged, &mut command);
                for command in redirected.into_iter().chain([command]) {
                    let mut plan = staged.plan_hp(
                        command,
                        target_count,
                        &staged.hp,
                        &mut shared_values,
                        &mut share_spent,
                    )?;
                    staged.prepare_damage_state(&mut plan)?;
                    staged.commit_hp_preview(&plan);
                    plans.push(plan);
                }
            }
        }
        Ok(plans.into_iter().map(|plan| self.commit_hp(plan)).collect())
    }
}

fn target(command: HpCommand) -> i64 {
    match command {
        HpCommand::Damage(value)
        | HpCommand::MergedDotDamage { damage: value, .. }
        | HpCommand::SettleAccumulatedDamage(value)
        | HpCommand::PreCappedMultiHitDamage(value) => value.target_uid,
        HpCommand::Lose(value)
        | HpCommand::MergedDotLoss { loss: value, .. }
        | HpCommand::DeadlyPoisonLoss { loss: value, .. }
        | HpCommand::OriginDamage(value)
        | HpCommand::PayCost(value) => value.target_uid,
        HpCommand::Kill(value) | HpCommand::AttributedKill { kill: value, .. } => value.target_uid,
        HpCommand::Heal(value) => value.target_uid,
        HpCommand::AdjustMax(value)
        | HpCommand::AdjustSharedMax {
            adjustment: value, ..
        }
        | HpCommand::RestoreMax(value)
        | HpCommand::GrantBorrowedMax {
            adjustment: value, ..
        }
        | HpCommand::RemoveReplacedMax(value)
        | HpCommand::AdjustCapacity(value) => value.target_uid,
        HpCommand::SetCurrent(value) => value.target_uid,
        HpCommand::GrantShield(value) => value.target_uid,
    }
}

#[cfg(test)]
mod tests;
