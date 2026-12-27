use super::*;
use crate::engine::skill::buff_act::registry::{DEADLY_POISON_KEY, POWERFUL_POISON_KEY};
use crate::engine::skill::rule::{ConfiguredRuleKey, DefinitionKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ProgressRule {
    Definition(DefinitionKey),
    Configured(ConfiguredRuleKey),
}

impl From<DefinitionKey> for ProgressRule {
    fn from(key: DefinitionKey) -> Self {
        Self::Definition(key)
    }
}

impl BattleManagers {
    pub(crate) fn passives_disabled(&self, owner_uid: i64) -> bool {
        self.buff.blocks_passive_rules(owner_uid)
    }

    pub(crate) fn can_fire_rule(
        &self,
        owner_uid: i64,
        skill_id: i32,
        limit_owner: crate::engine::skill::effect::RuleLimitOwner,
        limit: i32,
        round_limit: i32,
    ) -> bool {
        let key = (owner_uid, skill_id, limit_owner);
        (limit <= 0 || self.rule_fires.get(&key).copied().unwrap_or_default() < limit)
            && (round_limit <= 0
                || self.round_rule_fires.get(&key).copied().unwrap_or_default() < round_limit)
    }

    pub(crate) fn remaining_round_rule_fires(
        &self,
        owner_uid: i64,
        skill_id: i32,
        limit_owner: crate::engine::skill::effect::RuleLimitOwner,
        round_limit: i32,
    ) -> Option<i32> {
        if round_limit <= 0 {
            return None;
        }
        let key = (owner_uid, skill_id, limit_owner);
        let used = self.round_rule_fires.get(&key).copied().unwrap_or_default();
        Some((round_limit - used).max(0))
    }

    #[cfg(test)]
    pub(crate) fn mark_rule_fired(
        &mut self,
        owner_uid: i64,
        skill_id: i32,
        limit_owner: crate::engine::skill::effect::RuleLimitOwner,
    ) {
        self.mark_rule_fired_times(owner_uid, skill_id, limit_owner, 1);
    }

    pub(crate) fn mark_rule_fired_times(
        &mut self,
        owner_uid: i64,
        skill_id: i32,
        limit_owner: crate::engine::skill::effect::RuleLimitOwner,
        times: i32,
    ) {
        let times = times.max(0);
        if times == 0 {
            return;
        }
        let key = (owner_uid, skill_id, limit_owner);
        *self.rule_fires.entry(key).or_default() += times;
        *self.round_rule_fires.entry(key).or_default() += times;
    }

    pub fn can_fire_buff_act(
        &self,
        owner_uid: i64,
        buff_uid: i64,
        key: crate::engine::skill::rule::DefinitionKey,
        limit: i32,
    ) -> bool {
        self.buff_act_fires
            .get(&(owner_uid, buff_uid, key))
            .copied()
            .unwrap_or_default()
            < limit
    }

    pub fn mark_buff_act_fired(
        &mut self,
        owner_uid: i64,
        buff_uid: i64,
        key: crate::engine::skill::rule::DefinitionKey,
    ) {
        *self
            .buff_act_fires
            .entry((owner_uid, buff_uid, key))
            .or_default() += 1;
    }

    pub fn begin_round(&mut self) {
        self.begin_reaction_round();
        self.begin_action_round();
    }

    pub(crate) fn begin_reaction_round(&mut self) {
        self.round_rule_fires.clear();
        self.buff_act_fires.clear();
        self.battle_trigger.begin_round();
        self.buff.clear_act_values(DEADLY_POISON_KEY);
        self.buff.advance_active_act_values(POWERFUL_POISON_KEY);
        self.buff.clear_triggered_buff_additions();
        self.configured_rule_progress.begin_round_start();
        self.ex_point.clear_round_ultimate_spend();
        self.hp.begin_round();
    }

    pub(crate) fn begin_action_round(&mut self) {
        self.configured_rule_progress.begin_action_round();
        self.action_order.begin_round();
        self.card.begin_round();
        self.gauge.begin_combat_round();
        self.field.begin_round();
        self.conduit.begin_round();
        self.buff.clear_triggered_buff_additions();
    }

    pub(crate) fn begin_cloth_sequence(&mut self) {
        self.configured_rule_progress.begin_cloth_sequence();
    }

    pub fn advance_configured_rule_progress_until_cast(
        &mut self,
        owner_uid: i64,
        key: crate::engine::skill::rule::ConfiguredRuleKey,
        threshold: i32,
        delta: i32,
    ) -> bool {
        self.configured_rule_progress
            .advance_until_cast(owner_uid, key, threshold, delta)
    }

    pub fn release_held_rule_progress(
        &mut self,
        owner_uid: i64,
        key: crate::engine::skill::rule::ConfiguredRuleKey,
    ) {
        self.configured_rule_progress.release(owner_uid, key);
    }

    pub(crate) fn rule_progress_is_held(
        &self,
        owner_uid: i64,
        key: crate::engine::skill::rule::ConfiguredRuleKey,
    ) -> bool {
        self.configured_rule_progress.is_held(owner_uid, key)
    }

    pub(crate) fn rule_progress(
        &self,
        owner_uid: i64,
        instance_uid: i64,
        key: impl Into<ProgressRule>,
        threshold: i32,
    ) -> i32 {
        if threshold <= 0 {
            return 0;
        }
        self.rule_progress
            .get(&(owner_uid, instance_uid, key.into(), threshold))
            .copied()
            .unwrap_or_default()
    }

    pub(crate) fn bank_rule_progress(
        &mut self,
        owner_uid: i64,
        instance_uid: i64,
        key: impl Into<ProgressRule>,
        threshold: i32,
        delta: i32,
    ) {
        if threshold <= 0 || delta <= 0 {
            return;
        }
        let key = key.into();
        let progress = self
            .rule_progress
            .entry((owner_uid, instance_uid, key, threshold))
            .or_default();
        let before = *progress;
        *progress = progress.saturating_add(delta);
        if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Gauge) {
            eprintln!(
                "rule progress bank owner={owner_uid} key={key:?} delta={delta} threshold={threshold} progress={before}->{}",
                *progress,
            );
        }
    }

    pub(crate) fn advance_rule_progress(
        &mut self,
        owner_uid: i64,
        instance_uid: i64,
        key: impl Into<ProgressRule>,
        threshold: i32,
        delta: i32,
    ) -> i32 {
        if threshold <= 0 || delta < 0 {
            return 0;
        }
        let key = key.into();
        let progress = self
            .rule_progress
            .entry((owner_uid, instance_uid, key, threshold))
            .or_default();
        let before = *progress;
        *progress = progress.saturating_add(delta);
        if *progress < threshold {
            return 0;
        }
        let repeats = *progress / threshold;
        *progress %= threshold;
        if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Gauge) {
            eprintln!(
                "rule progress owner={owner_uid} key={key:?} delta={delta} threshold={threshold} progress={before}->{} repeats={repeats}",
                *progress,
            );
        }
        repeats
    }
}
