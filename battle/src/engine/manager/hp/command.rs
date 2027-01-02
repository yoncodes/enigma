use super::*;

impl HpManager {
    pub fn sync_entity(&self, entity: &mut FightEntityInfo) {
        let Some(uid) = entity.uid else { return };
        let state = self.get(uid);
        entity.current_hp = Some(state.current);
        if let Some(attr) = entity.attr.as_mut() {
            attr.hp = Some(state.max);
        }
        self.sync_segment(uid, entity);
        entity.shield_value = Some(self.shield(uid));
    }

    #[cfg(test)]
    pub(crate) fn execute_command(
        &mut self,
        command: HpCommand,
    ) -> Result<HpChanges, HpCommandError> {
        self.validate_command(command)?;
        Ok(self.commit_validated_command(command, DamageSettlement::default()))
    }

    /// Damage left for HP after the team-shared shield and the target's own shield absorb theirs.
    pub(crate) fn damage_after_shields(
        &self,
        target_uid: i64,
        amount: i32,
        team_shared: Option<TeamSharedShieldPlan>,
    ) -> i32 {
        let after_team_shared = amount
            - team_shared
                .and_then(|plan| plan.absorption(amount))
                .map_or(0, |change| change.absorbed);
        after_team_shared - after_team_shared.max(0).min(self.shield(target_uid))
    }

    pub(in crate::engine::manager) fn commit_validated_command(
        &mut self,
        command: HpCommand,
        settlement: DamageSettlement,
    ) -> HpChanges {
        debug_assert!(self.validate_command(command).is_ok());
        let DamageSettlement {
            team_shared,
            loss_limit,
            split,
        } = settlement;
        let (origin, source_uid, target_uid, _) = Self::command_context(command);
        let before = self.current(target_uid);
        let mut changes = HpChanges {
            origin,
            source_uid,
            target_uid,
            damage: None,
            damage_immunity: None,
            publishes_hit: !matches!(command, HpCommand::SettleAccumulatedDamage(_)),
            fake_hp_consumed: None,
            team_shared_shield_present: team_shared.is_some(),
            team_shared_shield_absorbed: None,
            team_shared_shield_removed: None,
            shared_hurt: None,
            shield_absorbed: None,
            shield_broken: None,
            post_damage_expiry: None,
            shield_granted: None,
            max_hp: None,
            hp: None,
            requested_loss: None,
            toughness: None,
            kill: None,
            death: None,
            next_segment: None,
            leech: None,
        };
        match command {
            HpCommand::Damage(value)
            | HpCommand::MergedDotDamage { damage: value, .. }
            | HpCommand::SettleAccumulatedDamage(value)
            | HpCommand::PreCappedMultiHitDamage(value) => {
                let skip_dead_buff_dot = before <= 0
                    && matches!(
                        command,
                        HpCommand::MergedDotDamage { .. }
                            | HpCommand::Damage(_)
                                if value.hurt.damage_from == HurtDamageFromType::Buff
                    );
                let skip_terminated_merge_group = matches!(
                    command,
                    HpCommand::MergedDotDamage { merge_group, .. }
                        if self.is_merged_dot_group_terminated(merge_group, target_uid)
                );
                if !skip_dead_buff_dot && !skip_terminated_merge_group {
                    let hurt_merge_flag = match command {
                        HpCommand::MergedDotDamage { merge_group, .. } => {
                            self.hurt_merge_flag_for_group(merge_group)
                        }
                        _ => 0,
                    };
                    changes.damage = Some(DamageRecord {
                        amount: value.amount,
                        config_effect: value.config_effect,
                        effect_kind: value.effect_kind,
                        typed_attack: value.typed_attack,
                        assassinate: value.assassinate,
                        ignore_riposte: value.ignore_riposte,
                        hurt: value.hurt,
                        hurt_merge_flag,
                    });
                    let remaining =
                        self.damage_after_shields(target_uid, value.amount, team_shared);
                    changes.team_shared_shield_absorbed = team_shared.and_then(|plan| {
                        self.absorb_team_shared_shield(plan, target_uid, value.amount)
                    });
                    let after_team_shared = value.amount
                        - changes
                            .team_shared_shield_absorbed
                            .map(|change| change.absorbed)
                            .unwrap_or_default();
                    changes.shield_absorbed = self.absorb_shield(target_uid, after_team_shared);
                    let loss = loss_limit.map_or(remaining, |limit| remaining.min(limit));
                    if loss > 0 {
                        let mut hurt = value.hurt;
                        hurt.from_uid = source_uid;
                        hurt.is_crit |= value.effect_kind == DamageEffectKind::Critical;
                        if loss < remaining {
                            hurt.display_amount.get_or_insert(remaining);
                        }
                        changes.hp = self.lose(target_uid, loss, value.config_effect, Some(hurt));
                        if let Some(change) = &mut changes.hp {
                            change.assassinate = value.assassinate;
                            change.hurt_merge_flag = hurt_merge_flag;
                        }
                    }
                    if value.hurt.damage_from == HurtDamageFromType::Skill {
                        *self
                            .skill_damage_taken
                            .entry((source_uid, target_uid))
                            .or_default() += changes.applied_damage();
                    }
                }
            }
            HpCommand::Lose(value)
            | HpCommand::MergedDotLoss { loss: value, .. }
            | HpCommand::DeadlyPoisonLoss { loss: value, .. }
            | HpCommand::OriginDamage(value)
            | HpCommand::PayCost(value) => {
                let merge_group = match command {
                    HpCommand::MergedDotLoss { merge_group, .. } => Some(merge_group),
                    _ => None,
                };
                let deadly_poison = match command {
                    HpCommand::DeadlyPoisonLoss { settlement, .. } => Some(settlement),
                    _ => None,
                };
                if before > 0 {
                    changes.requested_loss = Some(value.amount);
                    changes.hp =
                        self.lose(target_uid, value.amount, value.config_effect, value.hurt);
                    if let Some(change) = &mut changes.hp {
                        if let Some(group) = merge_group {
                            change.hurt_merge_flag = self.hurt_merge_flag_for_group(group);
                        }
                        change.deadly_poison = deadly_poison;
                    }
                }
            }
            HpCommand::Kill(value) => {
                changes.hp = self.lose(target_uid, before, value.config_effect, None);
                changes.kill = Some(value.config_effect);
            }
            HpCommand::AttributedKill { kill, hurt } => {
                changes.hp = self.lose(target_uid, before, kill.config_effect, Some(hurt));
                changes.kill = Some(kill.config_effect);
            }
            HpCommand::Heal(value) => {
                changes.hp = self.heal(target_uid, value.amount, value.config_effect);
                if let Some(change) = &mut changes.hp {
                    change.effect_type = match value.kind {
                        HpHealKind::Normal | HpHealKind::DamageHeal => 0,
                        HpHealKind::Critical => {
                            sonettobuf::effect_type_enum::EffectType::Healcrit as i32
                        }
                        HpHealKind::Bloodlust => {
                            sonettobuf::effect_type_enum::EffectType::Bloodlust as i32
                        }
                        HpHealKind::Revive => sonettobuf::effect_type_enum::EffectType::Cure as i32,
                        HpHealKind::InjuryBank => {
                            sonettobuf::effect_type_enum::EffectType::Injurybankheal as i32
                        }
                    };
                }
            }
            HpCommand::SetCurrent(value) => {
                changes.hp =
                    self.apply_delta(target_uid, value.value - before, value.config_effect, None);
                if let Some(change) = &mut changes.hp {
                    change.effect_type = value.effect_type;
                    change.display_amount = Some(change.after);
                    if change.delta < 0
                        && !change.is_loss()
                        && let Some(taken) = self.damage_taken.get_mut(&target_uid)
                    {
                        *taken += change.delta;
                    }
                }
            }
            HpCommand::GrantShield(value) => {
                let gain = self.commit_shield_grant(value);
                changes.shield_granted = (gain.added != 0).then_some(gain);
            }
            HpCommand::AdjustMax(value)
            | HpCommand::AdjustSharedMax {
                adjustment: value, ..
            }
            | HpCommand::RestoreMax(value)
            | HpCommand::GrantBorrowedMax {
                adjustment: value, ..
            }
            | HpCommand::RemoveReplacedMax(value)
            | HpCommand::AdjustCapacity(value) => {
                let before = self.get(target_uid);
                let after = match command {
                    HpCommand::AdjustCapacity(_) => self.adjust_capacity(target_uid, value.delta),
                    HpCommand::AdjustSharedMax { buff_uid, .. } => {
                        let key = (buff_uid, target_uid);
                        let previous = self.shared_max(buff_uid, target_uid);
                        let delta = value.delta.clamp(-previous, i32::MAX - before.max);
                        let after = self.add_max_snapshot(target_uid, delta);
                        let total = previous + (after.max - before.max);
                        if total == 0 {
                            self.shared_max.remove(&key);
                        } else {
                            self.shared_max.insert(key, total);
                        }
                        after
                    }
                    HpCommand::RestoreMax(_)
                    | HpCommand::RemoveReplacedMax(_)
                    | HpCommand::GrantBorrowedMax {
                        restore_current: true,
                        ..
                    } => self.change_max_snapshot(target_uid, value.delta, 0),
                    _ => self.add_max_snapshot(target_uid, value.delta),
                };
                if crate::engine::diagnostics::enabled(
                    crate::engine::diagnostics::TraceArea::Damage,
                ) {
                    eprintln!(
                        "max-hp source={} target={target_uid} requested={} before={}/{} after={}/{} origin={origin:?}",
                        source_uid,
                        value.delta,
                        before.current,
                        before.max,
                        after.current,
                        after.max,
                    );
                }
                changes.max_hp = Some(MaxHpChange {
                    target_uid,
                    before_current: before.current,
                    before_max: before.max,
                    delta: after.max - before.max,
                    after_current: after.current,
                    after_max: after.max,
                    replaced_removal: matches!(command, HpCommand::RemoveReplacedMax(_)),
                    source_max_hp: (matches!(command, HpCommand::GrantBorrowedMax { .. })
                        && self.current(source_uid) > 0)
                        .then(|| self.max(source_uid)),
                });
            }
        }
        let after = self.current(target_uid);
        if before > 0 && after == 0 {
            let damage = match command {
                HpCommand::Damage(hit) | HpCommand::PreCappedMultiHitDamage(hit) => {
                    hit.hurt.damage_from == HurtDamageFromType::Skill
                }
                HpCommand::OriginDamage(_) => true,
                _ => false,
            };
            if damage && self.advance_segment(target_uid) {
                changes.next_segment = Some(HpSegmentAdvance::Settled);
            } else {
                self.round_deaths.push(target_uid);
                changes.death = Some(PendingDeath {
                    transition: DeathTransition {
                        source_uid,
                        target_uid,
                    },
                    revision: self.revisions.get(&target_uid).copied().unwrap_or_default(),
                });
                if let HpCommand::MergedDotDamage { merge_group, .. } = command {
                    self.terminated_merge_groups
                        .insert((merge_group, target_uid));
                }
            }
        } else if before == 0
            && after > 0
            && let Some(pos) = self.round_deaths.iter().rposition(|&uid| uid == target_uid)
        {
            self.round_deaths.remove(pos);
        }

        let applied_damage = i64::from(changes.applied_damage());
        if applied_damage > 0 {
            *self.total_damage_taken.entry(target_uid).or_default() += applied_damage;
            *self.round_damage_taken.entry(target_uid).or_default() += applied_damage;
            if source_uid != target_uid
                && (changes.damage.is_some() || changes.hp.and_then(|change| change.hurt).is_some())
            {
                let credited_damage = match command {
                    HpCommand::Damage(hit)
                    | HpCommand::MergedDotDamage { damage: hit, .. }
                    | HpCommand::PreCappedMultiHitDamage(hit)
                        if !split && loss_limit.is_none() && changes.caused_death() =>
                    {
                        i64::from(hit.amount)
                    }
                    _ => applied_damage,
                };
                *self.total_damage_dealt.entry(source_uid).or_default() += credited_damage;
            }
        }
        if matches!(command, HpCommand::Heal(_))
            && let Some(healed) = changes.hp.filter(|change| change.delta > 0)
        {
            *self.total_healing_done.entry(source_uid).or_default() += i64::from(healed.delta);
        }
        changes
    }

    fn command_context(command: HpCommand) -> (CommandOrigin, i64, i64, bool) {
        match command {
            HpCommand::Damage(value)
            | HpCommand::MergedDotDamage { damage: value, .. }
            | HpCommand::SettleAccumulatedDamage(value)
            | HpCommand::PreCappedMultiHitDamage(value) => (
                value.origin,
                value.source_uid,
                value.target_uid,
                value.amount >= 0,
            ),
            HpCommand::Lose(value)
            | HpCommand::MergedDotLoss { loss: value, .. }
            | HpCommand::DeadlyPoisonLoss { loss: value, .. }
            | HpCommand::OriginDamage(value) => (
                value.origin,
                value.source_uid,
                value.target_uid,
                value.amount > 0 || (value.amount == 0 && value.hurt.is_some()),
            ),
            HpCommand::PayCost(value) => (
                value.origin,
                value.source_uid,
                value.target_uid,
                value.amount > 0,
            ),
            HpCommand::Kill(value) | HpCommand::AttributedKill { kill: value, .. } => (
                value.origin,
                value.source_uid,
                value.target_uid,
                value.config_effect > 0,
            ),
            HpCommand::Heal(value) => (
                value.origin,
                value.source_uid,
                value.target_uid,
                value.amount > 0,
            ),
            HpCommand::SetCurrent(value) => (
                value.origin,
                value.source_uid,
                value.target_uid,
                value.value >= 0 && value.effect_type != 0,
            ),
            HpCommand::GrantShield(value) => (
                value.origin,
                value.source_uid,
                value.target_uid,
                value.amount > 0 && value.max > 0,
            ),
            HpCommand::AdjustMax(value)
            | HpCommand::AdjustSharedMax {
                adjustment: value, ..
            }
            | HpCommand::AdjustCapacity(value) => (
                value.origin,
                value.source_uid,
                value.target_uid,
                value.delta != 0,
            ),
            HpCommand::RemoveReplacedMax(value) => {
                (value.origin, value.source_uid, value.target_uid, true)
            }
            HpCommand::RestoreMax(value)
            | HpCommand::GrantBorrowedMax {
                adjustment: value, ..
            } => (
                value.origin,
                value.source_uid,
                value.target_uid,
                value.delta > 0,
            ),
        }
    }

    pub(crate) fn validate_command(&self, command: HpCommand) -> Result<(), HpCommandError> {
        let (_, _, target_uid, valid) = Self::command_context(command);
        if target_uid == 0 || !valid {
            return Err(HpCommandError::InvalidCommand);
        }
        if !self.states.contains_key(&target_uid) {
            return Err(HpCommandError::MissingTarget(target_uid));
        }
        Ok(())
    }

    pub(super) fn apply_delta(
        &mut self,
        uid: i64,
        delta: i32,
        config_effect: i32,
        mut hurt: Option<HurtInfoData>,
    ) -> Option<HpChange> {
        if delta < 0
            && let Some(hurt) = &mut hurt
            && hurt.display_amount.is_none()
        {
            hurt.display_amount = Some(delta.saturating_abs());
        }
        let state = self.states.entry(uid).or_default();
        let before = state.current;
        let after = (before + delta).clamp(0, state.max.max(0));
        let applied = after - before;
        state.current = after;
        if before != after {
            *self.revisions.entry(uid).or_default() += 1;
        }
        if applied < 0 {
            *self.damage_taken.entry(uid).or_default() += -applied;
            if let Some(hurt) = &mut hurt {
                // The client uses damage for the floating number and reduce_hp
                // for the health-bar delta. Keep the latter tied to the amount
                // the HP manager actually committed, including overkill.
                hurt.reduce_hp = applied;
            }
        }

        Some(HpChange {
            target_uid: uid,
            before,
            delta: applied,
            after,
            max: state.max,
            config_effect,
            hurt,
            assassinate: false,
            effect_type: 0,
            display_amount: Some(delta.saturating_abs()),
            hurt_merge_flag: 0,
            deadly_poison: None,
        })
    }
}
