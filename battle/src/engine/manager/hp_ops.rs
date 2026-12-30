use super::*;

pub(crate) mod injury_bank;

pub(super) struct HpPlan {
    command: hp::HpCommand,
    fake_hp: Option<crate::engine::skill::buff_act::lost_hp_to_fake_hp::DamagePlan>,
    team_shared: Option<hp::TeamSharedShieldPlan>,
    team_shared_buff: Option<BuffPlan>,
    shield_break: Option<BuffPlan>,
    share: Option<ShareHurtPlan>,
    leech: Option<LeechPlan>,
    foundation_counter: Option<FoundationCounterPlan>,
    ripple: ripple::Preparation,
    hp_loss_state: Vec<HpLossStatePlan>,
    pub(super) injury_bank: Vec<injury_bank::Plan>,
    shield_counter_credits: Vec<crate::engine::skill::buff_act::shield_counter::Credit>,
}

struct ShareHurtPlan {
    consume: BuffPlan,
    shares: Vec<hp::HpCommand>,
    damage_from: hp::HurtDamageFromType,
}

struct LeechPlan {
    heal: hp::HpHeal,
    leech: hp::HpLeech,
    holder_amount: i32,
}

impl LeechPlan {
    fn pending(&self, damage: i32) -> Option<PendingHitLeech> {
        (damage > 0 && self.leech.rate > 0).then_some(PendingHitLeech {
            heal: self.heal,
            rate: self.leech.rate,
            damage,
        })
    }
}

struct HpLossStatePlan {
    buff: BuffPlan,
    marker: buff::BuffActInfoMarkerResult,
    after_hp: bool,
}

struct FoundationCounterPlan {
    buff: BuffPlan,
    marker: buff::BuffActInfoMarkerResult,
}

impl HpPlan {
    fn commit_damage(&self, hp: &mut HpManager) -> hp::HpChanges {
        hp.commit_validated_command(self.command, self.settlement())
    }

    fn settlement(&self) -> hp::DamageSettlement {
        hp::DamageSettlement {
            team_shared: self.team_shared,
            loss_limit: self.fake_hp.as_ref().and_then(|plan| plan.loss_limit),
            split: self.share.is_some(),
        }
    }
}

impl BattleManagers {
    pub(crate) fn execute_hp(
        &mut self,
        command: hp::HpCommand,
    ) -> Result<hp::HpChanges, hp::HpCommandError> {
        let plan = self.prepare_hp_commit(command, 1)?;
        if !plan.injury_bank.is_empty() {
            return Err(hp::HpCommandError::MissingInjuryBankOutcome);
        }
        let mut commit = self.commit_hp(plan);
        if let Some(pending) = commit.pending_leech.take() {
            commit.changes.leech = self.commit_hit_leech(pending).map(Box::new);
        }
        Ok(commit.changes)
    }

    pub(crate) fn commit_hit_leech(&mut self, pending: PendingHitLeech) -> Option<hp::HpChanges> {
        let efficacy =
            crate::engine::damage::handler::leech_efficacy(self, pending.heal.source_uid);
        let amount = hp::HpLeech {
            rate: pending.rate,
            efficacy,
            hit_amount: pending.damage,
        }
        .amount(pending.damage);
        (amount > 0).then(|| {
            self.hp.commit_validated_command(
                hp::HpCommand::Heal(hp::HpHeal {
                    amount,
                    ..pending.heal
                }),
                hp::DamageSettlement::default(),
            )
        })
    }

    pub(crate) fn execute_rule_hp(
        &mut self,
        command: hp::HpCommand,
    ) -> Result<HpExecution, hp::HpCommandError> {
        let plan = self.prepare_hp_commit(command, 1)?;
        let commit = self.commit_hp(plan);
        Ok(self.finish_hp_execution(commit))
    }

    pub(super) fn finish_hp_execution(&mut self, commit: HpCommit) -> HpExecution {
        let indicator = self
            .record_damage_indicator(commit.changes.target_uid, commit.changes.applied_damage());
        HpExecution {
            redirected: None,
            changes: commit.changes,
            resolved_heal: commit.resolved_heal,
            injury_bank: commit.injury_bank,
            before_hp_markers: commit.before_hp_markers,
            after_hp_markers: commit.after_hp_markers,
            parent_after_hp_markers: commit.parent_after_hp_markers,
            shield_counter_credits: commit.shield_counter_credits,
            indicator,
            pending_leech: commit.pending_leech,
        }
    }

    fn prepare_hp_commit(
        &self,
        command: hp::HpCommand,
        target_count: usize,
    ) -> Result<HpPlan, hp::HpCommandError> {
        let mut plan = self.plan_hp(
            command,
            target_count,
            &self.hp,
            &mut HashMap::new(),
            &mut HashMap::new(),
        )?;
        let mut staged = self.clone();
        staged.prepare_damage_state(&mut plan)?;
        Ok(plan)
    }

    pub(super) fn plan_hp(
        &self,
        command: hp::HpCommand,
        target_count: usize,
        hp: &HpManager,
        shared_values: &mut HashMap<i64, i32>,
        share_spent: &mut HashMap<i64, i32>,
    ) -> Result<HpPlan, hp::HpCommandError> {
        if let hp::HpCommand::MergedDotDamage {
            damage,
            merge_group,
        } = command
            && hp.is_merged_dot_group_terminated(merge_group, damage.target_uid)
        {
            hp.validate_command(command)?;
            return Ok(HpPlan {
                command,
                fake_hp: None,
                team_shared: None,
                team_shared_buff: None,
                shield_break: None,
                share: None,
                leech: None,
                foundation_counter: None,
                ripple: ripple::Preparation::Unchanged,
                hp_loss_state: Vec::new(),
                injury_bank: Vec::new(),
                shield_counter_credits: Vec::new(),
            });
        }
        let mut command =
            crate::engine::skill::buff_act::fixed_hurt::resolve_command(&self.buff, hp, command);
        let ripple = ripple::prepare(
            self,
            hp,
            target_count,
            shared_values,
            share_spent,
            &mut command,
        )?;
        let split = match &mut command {
            hp::HpCommand::Damage(damage)
            | hp::HpCommand::MergedDotDamage { damage, .. }
            | hp::HpCommand::SettleAccumulatedDamage(damage)
            | hp::HpCommand::PreCappedMultiHitDamage(damage) => {
                let split = crate::engine::skill::buff_act::share_hurt::plan(
                    &self.buff,
                    hp,
                    &self.entity,
                    damage,
                    share_spent,
                );
                if let Some(split) = &split {
                    damage.amount = split.holder_amount;
                }
                split
            }
            hp::HpCommand::Lose(loss)
            | hp::HpCommand::MergedDotLoss { loss, .. }
            | hp::HpCommand::DeadlyPoisonLoss { loss, .. } => {
                let split = crate::engine::skill::buff_act::share_hurt::plan_loss(
                    &self.buff,
                    hp,
                    &self.entity,
                    loss,
                    share_spent,
                );
                if let Some(split) = &split {
                    loss.amount = split.holder_amount;
                    if let Some(hurt) = loss.hurt.as_mut()
                        && hurt.display_amount.is_some()
                    {
                        hurt.display_amount = Some(split.holder_amount);
                    }
                }
                split
            }
            _ => None,
        };
        let share_merge_group = match command {
            hp::HpCommand::MergedDotDamage { merge_group, .. }
            | hp::HpCommand::MergedDotLoss { merge_group, .. } => Some(merge_group),
            _ => None,
        };
        let share = if let Some(split) = split {
            *share_spent.entry(split.buff_uid).or_default() += 1;
            let shares = split
                .shares
                .into_iter()
                .map(|loss| match share_merge_group {
                    Some(merge_group) => hp::HpCommand::MergedDotLoss { loss, merge_group },
                    None => hp::HpCommand::Lose(loss),
                })
                .collect::<Vec<_>>();
            for share in &shares {
                hp.validate_command(*share)?;
            }
            Some(ShareHurtPlan {
                consume: self
                    .plan_buff(split.consume, None)
                    .map_err(|_| hp::HpCommandError::InvalidShareHurtState)?,
                shares,
                damage_from: split.damage_from,
            })
        } else {
            None
        };
        let mut leech = match command {
            hp::HpCommand::Damage(damage) | hp::HpCommand::PreCappedMultiHitDamage(damage) => {
                damage.leech.map(|leech| (leech, damage))
            }
            _ => None,
        }
        .map(|(leech, damage)| {
            let heal = hp::HpHeal {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                    key: crate::engine::skill::rule::DefinitionKey::new(0, "HitLeech"),
                },
                source_uid: damage.source_uid,
                target_uid: damage.source_uid,
                amount: 1,
                config_effect: 0,
                kind: hp::HpHealKind::Bloodlust,
            };
            hp.validate_command(hp::HpCommand::Heal(heal))?;
            Ok(LeechPlan {
                heal,
                leech,
                // An unshared hit leeches on the hit as the skill resolved it; a shared one per piece.
                holder_amount: if share.is_some() {
                    damage.amount
                } else {
                    leech.hit_amount
                },
            })
        })
        .transpose()?;
        let damage_cap = match &command {
            hp::HpCommand::Damage(damage)
            | hp::HpCommand::MergedDotDamage { damage, .. }
            | hp::HpCommand::SettleAccumulatedDamage(damage) => {
                self.damage_cap(hp, damage.target_uid)
            }
            hp::HpCommand::OriginDamage(loss) => self.damage_cap(hp, loss.target_uid),
            _ => None,
        };
        if let Some(cap) = damage_cap {
            if let Some(leech) = leech.as_mut() {
                leech.holder_amount = leech.holder_amount.min(cap);
            }
            match &mut command {
                hp::HpCommand::Damage(damage)
                | hp::HpCommand::MergedDotDamage { damage, .. }
                | hp::HpCommand::SettleAccumulatedDamage(damage) => {
                    damage.amount = damage.amount.min(cap);
                }
                hp::HpCommand::OriginDamage(loss) => {
                    loss.amount = loss.amount.min(cap);
                    if let Some(hurt) = loss.hurt.as_mut()
                        && let Some(display) = hurt.display_amount.as_mut()
                    {
                        *display = (*display).min(cap);
                    }
                }
                _ => {}
            }
        }
        let mut foundation_counter = None;
        if let hp::HpCommand::Damage(damage) | hp::HpCommand::PreCappedMultiHitDamage(damage) =
            &mut command
            && matches!(
                damage.effect_kind,
                hp::DamageEffectKind::Normal | hp::DamageEffectKind::Critical
            )
            && let Some(mitigation) = crate::engine::skill::buff_act::foundation::mitigate(
                self,
                damage.target_uid,
                damage.amount,
            )
            .map_err(|_| hp::HpCommandError::InvalidFoundationState)?
        {
            let unsupported = share.is_some()
                || damage_cap.is_some()
                || self.damage_cap(hp, damage.target_uid).is_some()
                || crate::engine::skill::buff_act::lock_hp::max_loss(
                    &self.buff,
                    hp,
                    damage.target_uid,
                )
                .is_some()
                || crate::engine::skill::buff_act::lost_hp_to_fake_hp::held(
                    &self.buff,
                    damage.target_uid,
                )
                || !self
                    .team_shared_shield_plans(hp, damage.target_uid, target_count)
                    .is_empty();
            if unsupported {
                return Err(hp::HpCommandError::UnsupportedFoundationInteraction);
            }
            foundation_counter = crate::engine::skill::buff_act::foundation_counter::update(
                self,
                mitigation.source_uid,
                mitigation.prevented,
            )
            .map_err(|_| hp::HpCommandError::InvalidFoundationCounterState)?
            .map(|update| {
                Ok(FoundationCounterPlan {
                    buff: self
                        .plan_buff(update.command, None)
                        .map_err(|_| hp::HpCommandError::InvalidFoundationCounterState)?,
                    marker: update.marker,
                })
            })
            .transpose()?;
            damage.amount = mitigation.damage;
        }
        match &mut command {
            hp::HpCommand::Damage(damage)
            | hp::HpCommand::MergedDotDamage { damage, .. }
            | hp::HpCommand::SettleAccumulatedDamage(damage)
            | hp::HpCommand::PreCappedMultiHitDamage(damage) => {
                if let Some(cap) = crate::engine::skill::buff_act::lock_hp::max_loss(
                    &self.buff,
                    hp,
                    damage.target_uid,
                ) {
                    damage.amount = damage.amount.min(cap);
                }
            }
            hp::HpCommand::Lose(loss)
            | hp::HpCommand::MergedDotLoss { loss, .. }
            | hp::HpCommand::DeadlyPoisonLoss { loss, .. }
            | hp::HpCommand::OriginDamage(loss)
            | hp::HpCommand::PayCost(loss) => {
                if let Some(cap) = crate::engine::skill::buff_act::lock_hp::max_loss(
                    &self.buff,
                    hp,
                    loss.target_uid,
                ) {
                    loss.amount = loss.amount.min(cap);
                }
            }
            _ => {}
        }
        hp.validate_command(command)?;
        let team_shared = match command {
            hp::HpCommand::Damage(damage)
            | hp::HpCommand::MergedDotDamage { damage, .. }
            | hp::HpCommand::SettleAccumulatedDamage(damage)
            | hp::HpCommand::PreCappedMultiHitDamage(damage)
                if damage.amount > 0 =>
            {
                self.team_shared_shield_for_hit(hp, damage.target_uid, target_count, shared_values)
                    .inspect(|plan| {
                        shared_values.entry(plan.buff_uid).or_insert(plan.current);
                    })
            }
            _ => None,
        };
        let fake_hp = match command {
            hp::HpCommand::Damage(damage)
            | hp::HpCommand::MergedDotDamage { damage, .. }
            | hp::HpCommand::SettleAccumulatedDamage(damage)
            | hp::HpCommand::PreCappedMultiHitDamage(damage)
                if damage.amount > 0 && damage.effect_kind != hp::DamageEffectKind::Avoided =>
            {
                crate::engine::skill::buff_act::lost_hp_to_fake_hp::plan_damage(
                    self,
                    damage.target_uid,
                    hp.damage_after_shields(damage.target_uid, damage.amount, team_shared),
                )
                .map_err(|_| hp::HpCommandError::InvalidHpLossState)?
            }
            _ => None,
        };
        let team_shared_buff = if let hp::HpCommand::Damage(damage)
        | hp::HpCommand::MergedDotDamage { damage, .. }
        | hp::HpCommand::SettleAccumulatedDamage(damage)
        | hp::HpCommand::PreCappedMultiHitDamage(damage) = command
            && let Some(absorption) = team_shared.and_then(|plan| plan.absorption(damage.amount))
        {
            let plan = self.plan_team_shared_shield_absorption(absorption, damage.origin)?;
            shared_values.insert(absorption.buff_uid, absorption.after);
            plan
        } else {
            None
        };
        Ok(HpPlan {
            command,
            fake_hp,
            team_shared,
            team_shared_buff,
            shield_break: None,
            share,
            leech,
            foundation_counter,
            ripple,
            hp_loss_state: Vec::new(),
            injury_bank: Vec::new(),
            shield_counter_credits: Vec::new(),
        })
    }

    pub(super) fn prepare_damage_state(
        &mut self,
        plan: &mut HpPlan,
    ) -> Result<(), hp::HpCommandError> {
        let injury_bank::Projection {
            shares,
            mut changes,
            banks,
        } = injury_bank::settle(self, plan)?;
        self.apply_ripple_immune_shield(&plan.ripple, plan.command, &mut changes);
        plan.injury_bank = banks;
        let mut losses: Vec<_> = shares
            .into_iter()
            .map(|(uid, amount)| (uid, amount, None))
            .collect();
        losses.push((
            changes.target_uid,
            hp_loss(&changes).map_or(0, |(_, amount)| amount),
            plan.fake_hp.as_mut().and_then(|plan| plan.update.take()),
        ));
        plan.shield_counter_credits =
            crate::engine::skill::buff_act::shield_counter::credits(self, &changes);
        for (target_uid, amount, resolved) in losses {
            let updates = crate::engine::skill::buff_act::hp_loss_state_updates(
                self, target_uid, amount, resolved,
            )
            .ok_or(hp::HpCommandError::InvalidHpLossState)?;
            for update in updates {
                let buff = self
                    .plan_buff(update.command, None)
                    .map_err(|_| hp::HpCommandError::InvalidHpLossState)?;
                self.commit_buff(buff.clone());
                plan.hp_loss_state.push(HpLossStatePlan {
                    buff,
                    marker: update.marker,
                    after_hp: update.after_hp,
                });
            }
        }
        plan.shield_break = shield::plan_break(self, &changes)?;
        Ok(())
    }

    fn apply_ripple_immune_shield(
        &self,
        ripple: &ripple::Preparation,
        command: hp::HpCommand,
        changes: &mut hp::HpChanges,
    ) {
        if !matches!(ripple, ripple::Preparation::Immune) {
            return;
        }
        changes.damage_immunity = Some(hp::DamageImmunity::RippleBalance);
        self.record_zero_absorbed_shield(command, changes);
    }

    fn record_zero_absorbed_shield(&self, command: hp::HpCommand, changes: &mut hp::HpChanges) {
        if changes.shield_absorbed.is_none()
            && matches!(
                command,
                hp::HpCommand::Damage(_)
                    | hp::HpCommand::MergedDotDamage { .. }
                    | hp::HpCommand::PreCappedMultiHitDamage(_)
            )
            && let Some(buff_uid) = self.buff.shield_carrier_uid(changes.target_uid)
        {
            let before = self.hp.shield(changes.target_uid);
            if before > 0 {
                changes.shield_absorbed = Some(hp::ShieldChange {
                    target_uid: changes.target_uid,
                    buff_uid,
                    before,
                    after: before,
                    absorbed: 0,
                });
            }
        }
    }

    pub(super) fn commit_hp_preview(&mut self, plan: &HpPlan) {
        for bank in &plan.injury_bank {
            bank.project_heals(&mut self.hp);
        }
        if let Some(state) = &plan.foundation_counter {
            self.commit_buff(state.buff.clone());
        }
        if let ripple::Preparation::ConsumeSkill(ripple)
        | ripple::Preparation::ConsumeBuffLoss(ripple) = &plan.ripple
        {
            self.commit_buff(ripple.reset.clone());
        }
        for share in plan.share.iter().flat_map(|share| &share.shares) {
            self.hp
                .commit_validated_command(*share, hp::DamageSettlement::default());
        }
        plan.commit_damage(&mut self.hp);
        if let Some(shield_break) = &plan.shield_break {
            self.commit_buff(shield_break.clone());
        }
        if let ripple::Preparation::ConsumeSkill(ripple)
        | ripple::Preparation::ConsumeBuffLoss(ripple) = &plan.ripple
        {
            self.commit_buff(ripple.remove.clone());
        }
    }

    pub(super) fn commit_hp(&mut self, plan: HpPlan) -> HpCommit {
        let settlement = plan.settlement();
        let mut before_hp_markers = Vec::new();
        let mut parent_after_hp_markers = Vec::new();
        let immune = matches!(plan.ripple, ripple::Preparation::Immune);
        let ripple_expiry = match plan.ripple {
            ripple::Preparation::ConsumeSkill(ripple) => {
                self.commit_buff(ripple.reset);
                before_hp_markers.push(ripple.marker);
                Some(ripple.remove)
            }
            ripple::Preparation::ConsumeBuffLoss(ripple) => {
                self.commit_buff(ripple.reset);
                parent_after_hp_markers.push(ripple.marker);
                Some(ripple.remove)
            }
            ripple::Preparation::Unchanged | ripple::Preparation::Immune => None,
        };
        if let Some(state) = plan.foundation_counter {
            self.commit_buff(state.buff);
            before_hp_markers.push(state.marker);
        }
        let mut after_hp_markers = Vec::new();
        for state in plan.hp_loss_state {
            self.commit_buff(state.buff);
            if state.after_hp {
                after_hp_markers.push(state.marker);
            } else {
                before_hp_markers.push(state.marker);
            }
        }
        let injury_bank = plan
            .injury_bank
            .into_iter()
            .map(|bank| bank.commit(self))
            .collect();
        let shared_hurt = plan.share.map(|share| {
            let consumed = self.commit_buff(share.consume);
            let shares = share
                .shares
                .into_iter()
                .map(|share| {
                    let mut changes = self
                        .hp
                        .commit_validated_command(share, hp::DamageSettlement::default());
                    crate::engine::damage::export::settlement(share, &changes, &self.hp, None);
                    if let (Some(leech), hp::HpCommand::Lose(loss)) = (&plan.leech, share)
                        && let Some(pending) = leech.pending(loss.amount)
                    {
                        changes.leech = self.commit_hit_leech(pending).map(Box::new);
                    }
                    changes
                })
                .collect();
            Box::new(hp::SharedHurt {
                consumed,
                shares,
                damage_from: share.damage_from,
            })
        });
        let skip_terminated_merged_dot = matches!(
            plan.command,
            hp::HpCommand::MergedDotDamage {
                damage,
                merge_group,
            } if self
                .hp
                .is_merged_dot_group_terminated(merge_group, damage.target_uid)
        );
        let toughness = if skip_terminated_merged_dot {
            None
        } else {
            match plan.command {
                hp::HpCommand::Damage(damage)
                | hp::HpCommand::MergedDotDamage { damage, .. }
                | hp::HpCommand::SettleAccumulatedDamage(damage)
                | hp::HpCommand::PreCappedMultiHitDamage(damage)
                    if matches!(
                        damage.effect_kind,
                        hp::DamageEffectKind::Normal | hp::DamageEffectKind::Critical
                    ) && matches!(
                        damage.hurt.damage_from,
                        hp::HurtDamageFromType::Skill
                            | hp::HurtDamageFromType::Additional
                            | hp::HurtDamageFromType::SkillEffect
                    ) =>
                {
                    self.toughness.reduce_with_limit(
                        damage.target_uid,
                        damage.amount,
                        damage.hurt.career_restraint || self.conduit.is_running(damage.source_uid),
                        crate::engine::skill::buff_act::toughness::limits_point_loss(
                            &self.buff,
                            damage.target_uid,
                        ),
                    )
                }
                _ => None,
            }
        };
        if let Some(crossing) = toughness
            && crossing.point_delta > 0
            && crate::engine::skill::buff_act::toughness::records_overflow(
                &self.buff,
                crossing.target_uid,
            )
        {
            self.toughness.record_crossing(crossing);
        }
        let team_shared_shield_removed = plan.team_shared_buff.map(|plan| self.commit_buff(plan));
        let command = plan.command;
        let mut changes = self.hp.commit_validated_command(command, settlement);
        if immune
            && changes.damage.is_none()
            && changes.hp.is_none()
            && let hp::HpCommand::Lose(loss)
            | hp::HpCommand::MergedDotLoss { loss, .. }
            | hp::HpCommand::DeadlyPoisonLoss { loss, .. } = command
            && let Some(hurt) = loss.hurt
        {
            changes.damage = Some(hp::DamageRecord {
                amount: 0,
                config_effect: loss.config_effect,
                effect_kind: hp::DamageEffectKind::Genesis,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt,
                hurt_merge_flag: 0,
            });
        }
        changes.damage_immunity = immune.then_some(hp::DamageImmunity::RippleBalance);
        changes.fake_hp_consumed = plan.fake_hp.map(|plan| plan.consumption);
        changes.toughness = toughness;
        changes.team_shared_shield_removed = team_shared_shield_removed;
        changes.shared_hurt = shared_hurt;
        if let Some(shield) = &mut changes.shield_absorbed {
            shield.buff_uid = self
                .buff
                .shield_carrier_uid(changes.target_uid)
                .unwrap_or_default();
        } else if immune {
            self.apply_ripple_immune_shield(&ripple::Preparation::Immune, command, &mut changes);
        } else if matches!(
            command,
            hp::HpCommand::Damage(damage) if damage.effect_kind == hp::DamageEffectKind::Avoided
        ) {
            self.record_zero_absorbed_shield(command, &mut changes);
        }
        if let (Some(shield_break), Some(absorption)) = (plan.shield_break, changes.shield_absorbed)
        {
            changes.shield_broken = shield::commit_break(self, shield_break, absorption);
        }
        changes.post_damage_expiry = ripple_expiry.map(|remove| Box::new(self.commit_buff(remove)));
        if changes.next_segment.is_some() {
            let entity = self
                .entity_snapshot(changes.target_uid)
                .expect("a settled HP segment must have a registered entity");
            changes.next_segment = Some(hp::HpSegmentAdvance::Snapshot(Box::new(entity)));
        }
        let pending_leech = plan.leech.as_ref().and_then(|leech| {
            let amount = if immune || changes.hp.is_none() {
                0
            } else {
                leech
                    .holder_amount
                    .saturating_sub(
                        changes
                            .team_shared_shield_absorbed
                            .map(|change| change.absorbed)
                            .unwrap_or_default(),
                    )
                    .saturating_sub(
                        changes
                            .shield_absorbed
                            .map(|change| change.absorbed)
                            .unwrap_or_default(),
                    )
            };
            leech.pending(amount)
        });
        crate::engine::damage::export::settlement(
            command,
            &changes,
            &self.hp,
            settlement.loss_limit,
        );
        HpCommit {
            changes,
            resolved_heal: hp::healing::resolved_heal(command),
            injury_bank,
            shield_counter_credits: plan.shield_counter_credits,
            before_hp_markers,
            after_hp_markers,
            parent_after_hp_markers,
            pending_leech,
        }
    }

    pub(crate) fn damage_cap(&self, hp: &HpManager, target_uid: i64) -> Option<i32> {
        self.buff
            .active_features(hp)
            .iter()
            .filter(|feature| feature.owner_uid == target_uid)
            .filter_map(|feature| {
                crate::engine::skill::buff_act::damage_not_more_than::cap(feature, hp)
            })
            .min()
    }

    pub(super) fn team_shared_shield_for_hit(
        &self,
        hp: &HpManager,
        target_uid: i64,
        target_count: usize,
        shared_values: &HashMap<i64, i32>,
    ) -> Option<hp::TeamSharedShieldPlan> {
        self.team_shared_shield_plans(hp, target_uid, target_count)
            .into_iter()
            .find_map(|mut plan| {
                if let Some(balance) = shared_values.get(&plan.buff_uid) {
                    plan.current = *balance;
                }
                (plan.current > 0).then_some(plan)
            })
    }

    fn team_shared_shield_plans(
        &self,
        hp: &HpManager,
        target_uid: i64,
        target_count: usize,
    ) -> Vec<hp::TeamSharedShieldPlan> {
        let Some(team) = self.entity.team_type(target_uid) else {
            return Vec::new();
        };
        let mut plans = self
            .buff
            .active_features(hp)
            .into_iter()
            .filter(|feature| feature.team_type == team && feature.owner_alive)
            .filter_map(|feature| {
                let block_rate =
                    crate::engine::skill::buff_act::team_share_shield::feature_block_rate(
                        &feature,
                        target_count,
                    )?;
                let buff_act_id = feature.act_id()?;
                let current = self
                    .buff
                    .snapshot(feature.owner_uid, feature.buff_uid)?
                    .act_info
                    .iter()
                    .find(|info| info.act_id == Some(buff_act_id))?
                    .param
                    .first()
                    .copied()?;
                (current > 0).then_some(hp::TeamSharedShieldPlan {
                    buff_uid: feature.buff_uid,
                    owner_uid: feature.owner_uid,
                    buff_act_id,
                    current,
                    block_rate,
                })
            })
            .collect::<Vec<_>>();
        plans.sort_by_key(|plan| plan.buff_uid);
        plans
    }

    fn plan_team_shared_shield_absorption(
        &self,
        absorption: hp::TeamSharedShieldAbsorption,
        origin: crate::engine::skill::rule::CommandOrigin,
    ) -> Result<Option<BuffPlan>, hp::HpCommandError> {
        if absorption.after == 0 {
            return self
                .plan_buff(
                    BuffCommand::Remove(BuffRemove {
                        origin,
                        target_uid: absorption.owner_uid,
                        selector: BuffRemoveSelector::Uid(absorption.buff_uid),
                    }),
                    None,
                )
                .map(Some)
                .map_err(|_| hp::HpCommandError::InvalidTeamSharedState);
        }
        let mut buff = self
            .buff
            .snapshot(absorption.owner_uid, absorption.buff_uid)
            .ok_or(hp::HpCommandError::InvalidTeamSharedState)?;
        let info = buff
            .act_info
            .iter_mut()
            .find(|info| info.act_id == Some(absorption.buff_act_id))
            .ok_or(hp::HpCommandError::InvalidTeamSharedState)?;
        info.param = vec![absorption.after];
        info.str_param = Some(String::new());
        self.plan_buff(
            BuffCommand::SetInternalState(BuffSetState {
                origin,
                target_uid: absorption.owner_uid,
                buff_uid: absorption.buff_uid,
                ex_info: None,
                params: None,
                act_info: Some(buff.act_info),
            }),
            None,
        )
        .map(Some)
        .map_err(|_| hp::HpCommandError::InvalidTeamSharedState)
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    use super::*;
    use crate::engine::{
        damage::handler::resolve_avoided_attack_command,
        fight::versions::{AbsorbHurtMapLayout, FightVersion, WireProfile},
        packet::timeline::project,
        runtime::{
            change::BattleChange,
            record::{FrameItem, FrameOwner, SemanticFrame},
        },
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    fn fight_with_shield(shield_value: i32, shield_buff_uid: Option<i64>) -> Fight {
        let buffs = shield_buff_uid
            .map(|uid| {
                vec![BuffInfo {
                    uid: Some(uid),
                    buff_id: Some(303052140),
                    from_uid: Some(-3),
                    duration: Some(2),
                    ..Default::default()
                }]
            })
            .unwrap_or_default();
        Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-3),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    shield_value: Some(shield_value),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn avoided_attack_records_zero_absorbed_shield_carrier_in_v7_hurt_info() {
        crate::test_support::init_config();
        let origin = CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(0, "SkillDamage"),
        };

        let shielded_fight = fight_with_shield(1328, Some(1143));
        let mut managers = BattleManagers::seeded(&shielded_fight);
        let changes = managers
            .execute_hp(resolve_avoided_attack_command(10, -3, origin))
            .expect("avoided attack on shielded target");
        assert_eq!(
            changes.shield_absorbed,
            Some(hp::ShieldChange {
                target_uid: -3,
                buff_uid: 1143,
                before: 1328,
                after: 1328,
                absorbed: 0,
            })
        );
        assert_eq!(managers.hp.shield(-3), 1328);

        let frame = SemanticFrame {
            owner: FrameOwner::Skill {
                source_uid: 10,
                skill_id: 30941121,
                card_index: 1,
                target_uid: Some(-3),
            },
            trigger: crate::engine::runtime::record::FrameTrigger::Active,
            items: vec![FrameItem::Change(Box::new(BattleChange::Hp(Box::new(
                changes,
            ))))],
        };
        let wire = WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::ThreeMaps,
            ..WireProfile::default()
        };
        let steps = project(&[frame], wire).expect("project v7 miss");
        let hurt = steps[0].act_effect[0]
            .hurt_info
            .as_ref()
            .expect("miss hurt_info");
        assert_eq!(
            hurt.absorb_hurt_param.as_deref(),
            Some(
                r#"{"consumeFakeHpBuffMap":"","reduceTeamShareShieldBuffMap":"","reduceShieldBuffMap":"1143#0"}"#
            )
        );

        let unshielded_fight = fight_with_shield(0, None);
        let mut unshielded = BattleManagers::seeded(&unshielded_fight);
        let unshielded_changes = unshielded
            .execute_hp(resolve_avoided_attack_command(10, -3, origin))
            .expect("avoided attack on unshielded target");
        assert_eq!(unshielded_changes.shield_absorbed, None);
    }
}
