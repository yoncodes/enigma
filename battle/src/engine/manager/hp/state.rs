use super::*;

impl HpManager {
    pub fn seed(&mut self, fight: &Fight) {
        self.states.clear();
        self.stat_max.clear();
        self.shared_max.clear();
        self.revisions.clear();
        self.action_start.clear();
        self.shields.clear();
        self.segments.clear();
        self.damage_taken.clear();
        self.round_damage_taken.clear();
        self.skill_damage_taken.clear();
        self.total_damage_dealt.clear();
        self.total_damage_taken.clear();
        self.total_healing_done.clear();
        self.round_deaths.clear();
        self.previous_round_deaths.clear();
        self.order.clear();
        for entity in entities(fight).chain(
            fight
                .attacker
                .iter()
                .chain(fight.defender.iter())
                .filter_map(|team| team.assist_boss.as_ref()),
        ) {
            self.register(entity);
        }
    }

    pub fn register(&mut self, entity: &FightEntityInfo) {
        let Some(uid) = entity.uid else { return };
        let current = entity.current_hp.unwrap_or_default();
        let max = entity
            .attr
            .as_ref()
            .and_then(|attr| attr.hp)
            .unwrap_or(current);
        self.stat_max.insert(uid, max);
        let replaced = self
            .states
            .insert(
                uid,
                HpState {
                    current,
                    max,
                    base_max: max,
                },
            )
            .is_some();
        self.segments.remove(&uid);
        if let Some((index, count)) = entity.attr.and_then(|attr| {
            let index = attr.multi_hp_idx?;
            let count = attr.multi_hp_num?;
            (count > 1 && (0..count).contains(&index)).then_some((index, count))
        }) {
            self.segments.insert(uid, (index, count));
        }
        let revision = self.revisions.entry(uid).or_default();
        if replaced {
            *revision += 1;
        }
        let shield = self.shields.entry(uid).or_default();
        shield.value = entity.shield_value.unwrap_or_default().max(0);
        shield.original_cap = shield.original_cap.filter(|(carrier_uid, _)| {
            entity
                .buffs
                .iter()
                .any(|buff| buff.uid == Some(*carrier_uid))
        });
        if !self.order.contains(&uid) {
            self.order.push(uid);
        }
    }

    pub(super) fn advance_segment(&mut self, uid: i64) -> bool {
        let Some((index, count)) = self.segments.get_mut(&uid) else {
            return false;
        };
        if *index + 1 >= *count {
            return false;
        }
        let state = self.states.get_mut(&uid).expect("registered HP segment");
        if state.max <= 0 {
            return false;
        }
        *index += 1;
        state.current = state.max;
        *self.revisions.entry(uid).or_default() += 1;
        true
    }

    pub(crate) fn segment(&self, uid: i64) -> Option<i32> {
        self.segments.get(&uid).map(|&(index, _)| index + 1)
    }

    pub(in crate::engine::manager) fn validate_segment_loss(
        &self,
        changes: &HpChanges,
    ) -> Result<(), HpCommandError> {
        let uid = changes.target_uid;
        if changes.death.is_some()
            && self
                .segments
                .get(&uid)
                .is_some_and(|&(index, count)| index + 1 < count)
        {
            return Err(HpCommandError::UnsupportedSegmentLoss {
                target_uid: uid,
                origin: changes.origin,
            });
        }
        Ok(())
    }

    pub(super) fn sync_segment(&self, uid: i64, entity: &mut FightEntityInfo) {
        if let Some(&(index, count)) = self.segments.get(&uid) {
            for attr in entity.attr.iter_mut().chain(entity.base_attr.iter_mut()) {
                attr.multi_hp_idx = Some(index);
                attr.multi_hp_num = Some(count);
            }
        }
    }

    pub fn get(&self, uid: i64) -> HpState {
        self.states.get(&uid).copied().unwrap_or_default()
    }

    pub fn capture_action_start(&mut self, uid: i64, skill_id: i32) {
        self.action_start.insert((uid, skill_id), self.get(uid));
    }

    pub fn action_start(&self, uid: i64, skill_id: i32) -> Option<HpState> {
        self.action_start.get(&(uid, skill_id)).copied()
    }

    pub fn current(&self, uid: i64) -> i32 {
        self.get(uid).current
    }

    pub(crate) fn is_current_death(&self, death: PendingDeath) -> bool {
        self.current(death.transition.target_uid) == 0
            && self
                .revisions
                .get(&death.transition.target_uid)
                .copied()
                .unwrap_or_default()
                == death.revision
    }

    pub(crate) fn shared_max(&self, buff_uid: i64, uid: i64) -> i32 {
        self.shared_max
            .get(&(buff_uid, uid))
            .copied()
            .unwrap_or_default()
    }

    pub fn max(&self, uid: i64) -> i32 {
        self.get(uid).max
    }

    pub(crate) fn max_without_capacity(&self, uid: i64) -> i32 {
        self.stat_max
            .get(&uid)
            .copied()
            .unwrap_or_else(|| self.max(uid))
    }

    pub(crate) fn seed_capacity(&mut self, uid: i64, capacity: i64) {
        if capacity != 0 {
            self.stat_max
                .insert(uid, (i64::from(self.max(uid)) - capacity).max(0) as i32);
        }
    }

    pub(super) fn adjust_capacity(&mut self, uid: i64, delta: i32) -> HpState {
        let stat = self.max_without_capacity(uid);
        self.stat_max.insert(uid, stat);
        self.adjust_combat_max(uid, delta, delta.max(0))
    }

    pub fn base_max(&self, uid: i64) -> i32 {
        let state = self.get(uid);
        if state.base_max > 0 {
            state.base_max
        } else {
            state.max
        }
    }

    pub(crate) fn resync_current(&mut self, uid: i64, current: i32) {
        if let Some(state) = self.states.get_mut(&uid) {
            let before = state.current;
            state.current = current.clamp(0, state.max);
            if before != state.current {
                *self.revisions.entry(uid).or_default() += 1;
            }
        }
    }

    pub fn shield(&self, uid: i64) -> i32 {
        self.shields.get(&uid).map_or(0, |shield| shield.value)
    }

    pub fn set_shield(&mut self, uid: i64, value: i32) {
        self.shields.insert(
            uid,
            PersonalShield {
                value: value.max(0),
                original_cap: None,
            },
        );
    }

    pub(in crate::engine::manager) fn original_shield_cap(
        &self,
        uid: i64,
        carrier_uid: i64,
    ) -> Option<i32> {
        let (recorded_carrier, cap) = self.shields.get(&uid)?.original_cap?;
        (recorded_carrier == carrier_uid).then_some(cap)
    }

    pub(super) fn commit_shield_grant(&mut self, grant: ShieldGrant) -> ShieldGain {
        if let Some(carrier_uid) = grant.new_carrier_uid {
            self.shields
                .entry(grant.target_uid)
                .or_default()
                .original_cap = Some((carrier_uid, grant.max.max(0)));
        }
        self.add_shield(grant.target_uid, grant.amount, grant.max)
    }

    pub fn add_shield(&mut self, uid: i64, amount: i32, max: i32) -> ShieldGain {
        let shield = &mut self.shields.entry(uid).or_default().value;
        let before = *shield;
        *shield = before
            .saturating_add(amount.max(0))
            .min(max.max(before).max(0));
        ShieldGain {
            target_uid: uid,
            before,
            added: *shield - before,
            after: *shield,
        }
    }

    pub fn absorb_shield(&mut self, uid: i64, damage: i32) -> Option<ShieldChange> {
        let shield = &mut self.shields.entry(uid).or_default().value;
        let before = *shield;
        let absorbed = damage.max(0).min(before);
        if absorbed == 0 {
            return None;
        }
        *shield -= absorbed;
        *self.damage_taken.entry(uid).or_default() += absorbed;
        Some(ShieldChange {
            target_uid: uid,
            buff_uid: 0,
            before,
            absorbed,
            after: *shield,
        })
    }

    pub(super) fn absorb_team_shared_shield(
        &mut self,
        plan: TeamSharedShieldPlan,
        target_uid: i64,
        damage: i32,
    ) -> Option<TeamSharedShieldAbsorption> {
        let absorption = plan.absorption(damage)?;
        *self.damage_taken.entry(target_uid).or_default() += absorption.absorbed;
        Some(absorption)
    }

    pub fn lose(
        &mut self,
        uid: i64,
        amount: i32,
        config_effect: i32,
        hurt: Option<HurtInfoData>,
    ) -> Option<HpChange> {
        if amount <= 0 {
            return None;
        }

        self.apply_delta(uid, -amount, config_effect, hurt)
    }

    pub fn heal(&mut self, uid: i64, amount: i32, config_effect: i32) -> Option<HpChange> {
        if amount <= 0 {
            return None;
        }

        self.apply_delta(uid, amount, config_effect, None)
    }

    pub(crate) fn clear_for_survival_victory(&mut self, uid: i64) -> bool {
        let Some(state) = self.states.get_mut(&uid) else {
            return false;
        };
        if state.current <= 0 {
            return false;
        }
        state.current = 0;
        *self.revisions.entry(uid).or_default() += 1;
        true
    }

    pub fn take_damage_taken(&mut self) -> Vec<(i64, i32)> {
        self.take_damage_taken_for(|_| true)
    }

    pub fn take_damage_taken_for(
        &mut self,
        mut include: impl FnMut(i64) -> bool,
    ) -> Vec<(i64, i32)> {
        self.order
            .iter()
            .copied()
            .filter(|&uid| include(uid))
            .filter_map(|uid| self.damage_taken.remove(&uid).map(|amount| (uid, amount)))
            .collect()
    }

    pub fn begin_round(&mut self) {
        self.round_damage_taken.clear();
        self.skill_damage_taken.clear();
        self.previous_round_deaths = std::mem::take(&mut self.round_deaths);
    }

    pub(crate) fn previous_round_deaths(&self) -> &[i64] {
        &self.previous_round_deaths
    }

    pub fn round_damage_taken(&self, uid: i64) -> i64 {
        self.round_damage_taken
            .get(&uid)
            .copied()
            .unwrap_or_default()
    }

    pub fn skill_damage_from_sources(&self, target_uid: i64, source_uids: &[i64]) -> i32 {
        source_uids
            .iter()
            .map(|source_uid| {
                self.skill_damage_taken
                    .get(&(*source_uid, target_uid))
                    .copied()
                    .unwrap_or_default()
            })
            .sum()
    }

    pub fn total_damage_dealt(&self, uid: i64) -> i64 {
        self.total_damage_dealt
            .get(&uid)
            .copied()
            .unwrap_or_default()
    }

    pub fn total_damage_taken(&self, uid: i64) -> i64 {
        self.total_damage_taken
            .get(&uid)
            .copied()
            .unwrap_or_default()
    }

    pub fn total_healing_done(&self, uid: i64) -> i64 {
        self.total_healing_done
            .get(&uid)
            .copied()
            .unwrap_or_default()
    }

    pub fn set_max(&mut self, uid: i64, max: i32) {
        self.stat_max.insert(uid, max.max(0));
        let state = self.states.entry(uid).or_default();
        let before = state.current;
        if state.base_max == 0 {
            state.base_max = max.max(0);
        }
        state.max = max.max(0);
        state.current = state.current.min(state.max);
        if before != state.current {
            *self.revisions.entry(uid).or_default() += 1;
        }
    }

    pub fn add_max_snapshot(&mut self, uid: i64, delta: i32) -> HpState {
        self.change_max_snapshot(uid, delta, delta.max(0))
    }

    pub(in crate::engine::manager) fn change_max_snapshot(
        &mut self,
        uid: i64,
        delta: i32,
        current_delta: i32,
    ) -> HpState {
        let stat = self.max_without_capacity(uid).saturating_add(delta).max(0);
        self.stat_max.insert(uid, stat);
        self.adjust_combat_max(uid, delta, current_delta)
    }

    fn adjust_combat_max(&mut self, uid: i64, delta: i32, current_delta: i32) -> HpState {
        let state = self.states.entry(uid).or_default();
        let before = state.current;
        if state.base_max == 0 {
            state.base_max = state.max;
        }
        state.max = (state.max + delta).max(0);
        state.current = (state.current + current_delta).min(state.max);
        if before != state.current {
            *self.revisions.entry(uid).or_default() += 1;
        }
        *state
    }
}
