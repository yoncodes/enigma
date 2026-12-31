use super::*;

impl BuffManager {
    /// Builds a complete mutation plan without changing active state or consuming UIDs.
    /// Cross-manager workflows may validate the plan before committing any state.
    pub(crate) fn plan_with_source_attack(
        &self,
        hp: &HpManager,
        command: BuffCommand,
        inputs: GrantInputs,
    ) -> Result<BuffPlan, BuffCommandError> {
        let array_owner = match &command {
            BuffCommand::GrantArray { owner, .. } => Some(*owner),
            _ => None,
        };
        let depletion = match &command {
            BuffCommand::ConsumeCount(consume) => Some(BuffDepletion::Count(consume.origin)),
            BuffCommand::ConsumeAttackCharge(_) => Some(BuffDepletion::AttackCharge),
            _ => None,
        };
        let (origin, action) = match command {
            BuffCommand::Grant(grant) | BuffCommand::GrantConverted(grant) => (
                grant.origin,
                BuffPlanAction::Grant(Box::new(self.plan_grant_with_source_attack(
                    hp,
                    (&grant).into(),
                    inputs,
                )?)),
            ),
            BuffCommand::GrantConvertedDot { grant, dot_stacks } => (
                grant.origin,
                BuffPlanAction::Grant(Box::new(self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest {
                        source_uid: grant.source_uid,
                        target_uid: grant.target_uid,
                        buff_id: grant.buff_id,
                        input: GrantInput::ConvertedDot { dot_stacks },
                        occurrences: grant.occurrences,
                        child_uid_reservations: grant.child_uid_reservations,
                        uid_mode: GrantUidMode::Configured,
                    },
                    inputs,
                )?)),
            ),
            BuffCommand::GrantOnDeath(grant) => {
                let mut request = GrantRequest::from(&grant);
                let mut plan = self.plan_grant_with_source_attack(hp, request, inputs)?;
                if plan.action == GrantAction::KeepExisting {
                    request.child_uid_reservations = request
                        .child_uid_reservations
                        .checked_add(1)
                        .ok_or(BuffCommandError::UnsupportedOccurrences(
                            request.child_uid_reservations,
                        ))?;
                    plan = self.plan_grant_with_source_attack(hp, request, inputs)?;
                }
                (grant.origin, BuffPlanAction::Grant(Box::new(plan)))
            }
            BuffCommand::GrantRelated(related) => {
                let grant = related.grant;
                (
                    grant.origin,
                    BuffPlanAction::Grant(Box::new(self.plan_grant_with_source_attack(
                        hp,
                        GrantRequest::related(&grant, Some(related.relation)),
                        inputs,
                    )?)),
                )
            }
            BuffCommand::GrantIndependent(grant) => (
                grant.origin,
                BuffPlanAction::Grant(Box::new(self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest {
                        source_uid: grant.source_uid,
                        target_uid: grant.target_uid,
                        buff_id: grant.buff_id,
                        input: GrantInput::IndependentInstance {
                            layer: grant.amount.unwrap_or_default(),
                            layer_specified: grant.amount.is_some(),
                        },
                        occurrences: grant.occurrences,
                        child_uid_reservations: grant.child_uid_reservations,
                        uid_mode: GrantUidMode::Configured,
                    },
                    inputs,
                )?)),
            ),
            BuffCommand::Accumulate(grant) => {
                let mut plan = self.plan_grant_with_source_attack(hp, (&grant).into(), inputs)?;
                plan.layer_refresh_uid = None;
                (grant.origin, BuffPlanAction::Accumulate(Box::new(plan)))
            }
            BuffCommand::GrantStateful(grant) => {
                let mut plan = self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest {
                        source_uid: grant.source_uid,
                        target_uid: grant.target_uid,
                        buff_id: grant.buff_id,
                        input: grant.amount.map_or(GrantInput::Default, GrantInput::Layer),
                        occurrences: 1,
                        child_uid_reservations: 0,
                        uid_mode: GrantUidMode::Configured,
                    },
                    inputs,
                )?;
                if grant.params.is_some() {
                    plan.initial_params = grant.params;
                }
                if let Some(act_info) = grant.act_info {
                    plan.initial_act_info_markers = Some(act_info.clone());
                    plan.initial_act_info = Some(act_info);
                }
                (grant.origin, BuffPlanAction::Grant(Box::new(plan)))
            }
            BuffCommand::GrantSourceRelative(stateful) => {
                let grant = stateful.grant;
                let mut plan = self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest::related(&grant, stateful.relation),
                    inputs,
                )?;
                plan.initial_act_info_markers = Some(stateful.act_info.clone());
                plan.initial_act_info = Some(stateful.act_info);
                plan.snapshot_markers = true;
                (grant.origin, BuffPlanAction::Grant(Box::new(plan)))
            }
            BuffCommand::GrantSharedAttribute(shared) => {
                let grant = shared.grant;
                let mut plan = self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest::related(&grant, shared.relation),
                    inputs,
                )?;
                plan.attr_snapshots = shared.attr_snapshots;
                (grant.origin, BuffPlanAction::Grant(Box::new(plan)))
            }
            BuffCommand::GrantUsingChildUid(grant) => (
                grant.origin,
                BuffPlanAction::Grant(Box::new(self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest {
                        source_uid: grant.source_uid,
                        target_uid: grant.target_uid,
                        buff_id: grant.buff_id,
                        input: GrantInput::ChildUid {
                            layer: grant.amount.unwrap_or_default(),
                            layer_specified: grant.amount.is_some(),
                        },
                        occurrences: grant.occurrences,
                        child_uid_reservations: grant.child_uid_reservations,
                        uid_mode: GrantUidMode::Configured,
                    },
                    inputs,
                )?)),
            ),
            BuffCommand::CopyUsingChildUid(copy) => (
                copy.grant.origin,
                BuffPlanAction::Grant(Box::new(self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest {
                        source_uid: copy.grant.source_uid,
                        target_uid: copy.grant.target_uid,
                        buff_id: copy.grant.buff_id,
                        input: GrantInput::CopiedChildUid {
                            layer: copy.grant.amount.unwrap_or_default(),
                            layer_specified: copy.grant.amount.is_some(),
                            duration: copy.duration,
                        },
                        occurrences: copy.grant.occurrences,
                        child_uid_reservations: copy.grant.child_uid_reservations,
                        uid_mode: GrantUidMode::Configured,
                    },
                    inputs,
                )?)),
            ),
            BuffCommand::GrantUsingNormalUid(grant) => (
                grant.origin,
                BuffPlanAction::Grant(Box::new(self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest {
                        source_uid: grant.source_uid,
                        target_uid: grant.target_uid,
                        buff_id: grant.buff_id,
                        input: grant.amount.map_or(GrantInput::Default, GrantInput::Layer),
                        occurrences: grant.occurrences,
                        child_uid_reservations: grant.child_uid_reservations,
                        uid_mode: GrantUidMode::Normal,
                    },
                    inputs,
                )?)),
            ),
            BuffCommand::DiscardWeaker(grant) => (
                grant.origin,
                BuffPlanAction::Grant(Box::new(self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest {
                        source_uid: grant.source_uid,
                        target_uid: grant.target_uid,
                        buff_id: grant.buff_id,
                        input: GrantInput::DiscardWeaker,
                        occurrences: grant.occurrences,
                        child_uid_reservations: grant.child_uid_reservations,
                        uid_mode: GrantUidMode::Configured,
                    },
                    inputs,
                )?)),
            ),
            command @ (BuffCommand::GrantChild(_)
            | BuffCommand::GrantArray { .. }
            | BuffCommand::GrantInternalChild(_)
            | BuffCommand::RenewTimedChild(_)) => {
                let internal = matches!(&command, BuffCommand::GrantInternalChild(_));
                let renew = matches!(&command, BuffCommand::RenewTimedChild(_));
                let grant = match command {
                    BuffCommand::GrantChild(grant)
                    | BuffCommand::GrantArray { grant, .. }
                    | BuffCommand::GrantInternalChild(grant)
                    | BuffCommand::RenewTimedChild(grant) => grant,
                    _ => unreachable!(),
                };
                let triggered = grant.origin.domain == RuleDomain::BuffAct
                    && crate::engine::skill::buff_act::registry::reserves_trigger_child_uid(
                        grant.origin.key,
                    );
                let mut plan = self.plan_grant_with_source_attack(
                    hp,
                    GrantRequest {
                        source_uid: grant.source_uid,
                        target_uid: grant.target_uid,
                        buff_id: grant.buff_id,
                        input: if triggered {
                            GrantInput::TriggeredChildInstance {
                                layer: grant.amount.unwrap_or_default(),
                                layer_specified: grant.amount.is_some(),
                            }
                        } else {
                            GrantInput::ChildInstance {
                                layer: grant.amount.unwrap_or_default(),
                                layer_specified: grant.amount.is_some(),
                            }
                        },
                        occurrences: 1,
                        child_uid_reservations: 0,
                        uid_mode: GrantUidMode::Configured,
                    },
                    inputs,
                )?;
                if grant.params.is_some() {
                    plan.initial_params = grant.params;
                }
                if let Some(act_info) = grant.act_info {
                    if !renew
                        && plan.action == GrantAction::Add
                        && let Ok(policy) =
                            BuffPolicy::configured(self.catalog().game_data(), plan.route.buff_id)
                        && super::super::super::family_priority::retains_stronger_for_act_info(
                            self,
                            plan.route,
                            &plan.definition,
                            &policy,
                            &act_info,
                        )
                    {
                        plan.action = GrantAction::DiscardWeaker;
                    }
                    plan.initial_act_info_markers = Some(act_info.clone());
                    plan.initial_act_info = Some(act_info);
                }
                let action = if renew {
                    let removed_uids = self
                        .buffs
                        .iter()
                        .filter(|active| {
                            active.owner_uid == grant.target_uid
                                && active.buff.buff_id == Some(grant.buff_id)
                        })
                        .filter_map(|active| active.buff.uid)
                        .collect();
                    BuffPlanAction::Replace(Box::new(ReplacePlan {
                        target_uid: grant.target_uid,
                        removed_uids,
                        grant: plan,
                        expire_removed: true,
                    }))
                } else if internal {
                    BuffPlanAction::GrantInternalChild(Box::new(plan))
                } else {
                    BuffPlanAction::Grant(Box::new(plan))
                };
                (grant.origin, action)
            }
            BuffCommand::Consume(consume) => (
                consume.origin,
                BuffPlanAction::Consume(self.plan_consume(
                    consume,
                    false,
                    ConsumeField::Configured,
                )?),
            ),
            BuffCommand::ConsumeCount(consume) => (
                consume.origin,
                BuffPlanAction::Consume(self.plan_consume(consume, false, ConsumeField::Count)?),
            ),
            BuffCommand::ConsumeAttackCharge(consume) => {
                let origin = consume.origin;
                let diamond_bullet_triggered = matches!(
                    consume.selector,
                    BuffSelector::Uid(buff_uid)
                        if self.buff_has_act(
                            consume.target_uid,
                            buff_uid,
                            crate::engine::skill::buff_act::registry::BuffActKind::DiamondBullet,
                        )
                );
                (
                    origin,
                    BuffPlanAction::ConsumeAttackCharge {
                        consume: self.plan_attack_charge(consume)?,
                        diamond_bullet_triggered,
                    },
                )
            }
            BuffCommand::ConsumeDiamondBulletTrigger {
                origin,
                owner_uid,
                amount,
            } => {
                if owner_uid == 0 || amount <= 0 {
                    return Err(BuffCommandError::InvalidConsume);
                }
                (
                    origin,
                    BuffPlanAction::ConsumeDiamondBulletTrigger { owner_uid, amount },
                )
            }
            BuffCommand::ConsumeEffectCount(consume) => (
                consume.origin,
                BuffPlanAction::ConsumeEffectCount(self.plan_consume(
                    consume,
                    false,
                    ConsumeField::Count,
                )?),
            ),
            BuffCommand::ConsumeCoalesced(consume) => (
                consume.origin,
                BuffPlanAction::Consume(self.plan_consume(
                    consume,
                    true,
                    ConsumeField::Configured,
                )?),
            ),
            BuffCommand::Convert(convert) => {
                if convert.source_uid == 0
                    || convert.target_uid == 0
                    || convert.source_buff_id <= 0
                    || convert.output_buff_id <= 0
                {
                    return Err(BuffCommandError::InvalidConsume);
                }
                let consume = self.plan_consume(
                    BuffConsume {
                        origin: convert.origin,
                        target_uid: convert.source_uid,
                        selector: BuffSelector::ExactId(convert.source_buff_id),
                        amount: 1,
                        depleted: DepletedBuff::Remove,
                    },
                    false,
                    ConsumeField::Configured,
                )?;
                let has_source = consume
                    .actions
                    .iter()
                    .any(|action| !matches!(action, ConsumeAction::Noop));
                let grant = has_source
                    .then(|| {
                        self.plan_grant_with_source_attack(
                            hp,
                            GrantRequest {
                                source_uid: convert.source_uid,
                                target_uid: convert.target_uid,
                                buff_id: convert.output_buff_id,
                                input: GrantInput::Default,
                                occurrences: 1,
                                child_uid_reservations: 0,
                                uid_mode: GrantUidMode::Configured,
                            },
                            inputs,
                        )
                    })
                    .transpose()?;
                (
                    convert.origin,
                    BuffPlanAction::Convert(Box::new(ConvertPlan { consume, grant })),
                )
            }
            BuffCommand::Replace(replace) => (
                replace.origin,
                BuffPlanAction::Replace(Box::new(self.plan_replace(hp, replace, inputs)?)),
            ),
            BuffCommand::ReplaceAndResetDuration(replace) => {
                let origin = replace.origin;
                let mut plan = self.plan_replace(hp, replace, inputs)?;
                plan.expire_removed = true;
                (origin, BuffPlanAction::Replace(Box::new(plan)))
            }
            BuffCommand::Remove(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    remove.origin.key.opcode,
                    false,
                    RemoveSnapshot::Preserve,
                )?),
            ),
            BuffCommand::RemoveDetonated(remove)
            | BuffCommand::RemoveConsumedRiposte(remove)
            | BuffCommand::RemoveConsumedPoison(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    false,
                    RemoveSnapshot::ClearDuration,
                )?),
            ),
            BuffCommand::ForceExpire(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    remove.origin.key.opcode,
                    true,
                    RemoveSnapshot::Preserve,
                )?),
            ),
            BuffCommand::RemoveAfterTrigger(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    false,
                    RemoveSnapshot::Preserve,
                )?),
            ),
            BuffCommand::ExpireArrayBuff(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    true,
                    RemoveSnapshot::ClearDuration,
                )?),
            ),
            BuffCommand::BreakShield(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    false,
                    RemoveSnapshot::ClearDuration,
                )?),
            ),
            BuffCommand::LoseStack(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    false,
                    RemoveSnapshot::MarkExpired,
                )?),
            ),
            BuffCommand::EndChannel(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    false,
                    RemoveSnapshot::ClearDuration,
                )?),
            ),
            BuffCommand::EndChannelIfBuffAbsent {
                remove,
                required_buff_id,
            } => {
                if required_buff_id <= 0 {
                    return Err(BuffCommandError::InvalidRemove);
                }
                let target_uid = remove.target_uid;
                let mut plan = self.plan_remove(remove, 0, false, RemoveSnapshot::ClearDuration)?;
                if self.buff_id_amount(target_uid, required_buff_id) > 0 {
                    plan.buff_uids.clear();
                }
                (remove.origin, BuffPlanAction::Remove(plan))
            }
            BuffCommand::CompleteSelection(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    false,
                    RemoveSnapshot::ClearDuration,
                )?),
            ),
            BuffCommand::Deactivate(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    false,
                    RemoveSnapshot::ClearAmount,
                )?),
            ),
            BuffCommand::DeactivateCastLocalDamage(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    false,
                    RemoveSnapshot::ClearLayerAndCount,
                )?),
            ),
            BuffCommand::ExpireAction(remove) => (
                remove.origin,
                BuffPlanAction::Remove(self.plan_remove(
                    remove,
                    0,
                    false,
                    RemoveSnapshot::ClearCount,
                )?),
            ),
            BuffCommand::Dispel(dispel) => (
                dispel.origin,
                BuffPlanAction::Remove(self.plan_dispel(dispel)?),
            ),
            BuffCommand::SetAmount(update) => (
                update.origin,
                BuffPlanAction::SetAmount(self.plan_set_amount(update)?),
            ),
            BuffCommand::SetState(update) => (
                update.origin,
                BuffPlanAction::SetState(self.plan_set_state(update)?),
            ),
            BuffCommand::SetInternalState(update) => (
                update.origin,
                BuffPlanAction::SetInternalState(self.plan_set_state(update)?),
            ),
            BuffCommand::SetStateSnapshot(update) => (
                update.origin,
                BuffPlanAction::SetStateSnapshot(self.plan_set_state(update)?),
            ),
            BuffCommand::SetStateSnapshotWithConfigEffect {
                update,
                config_effect,
            } => (
                update.origin,
                BuffPlanAction::SetStateSnapshotWithConfigEffect {
                    plan: self.plan_set_state(update)?,
                    config_effect,
                },
            ),
            BuffCommand::BankExPointOverflow(update) => (
                update.origin,
                BuffPlanAction::SetStateSnapshot(self.plan_ex_point_overflow(update)?),
            ),
            BuffCommand::AccumulateActValue(update) => {
                if update.target_uid == 0
                    || update.buff_uid == 0
                    || update.act_id <= 0
                    || update.delta == 0
                    || self.snapshot(update.target_uid, update.buff_uid).is_none()
                {
                    return Err(BuffCommandError::InvalidSetState);
                }
                (update.origin, BuffPlanAction::AccumulateActValue(update))
            }
            BuffCommand::AccumulateCappedActState(update) => (
                update.origin,
                BuffPlanAction::AccumulateCappedActState(
                    self.plan_accumulate_capped_act_state(update)?,
                ),
            ),
            BuffCommand::AccrueAttackAttribute(update) => (
                update.origin,
                BuffPlanAction::AccumulateCappedActState(
                    self.plan_accrue_attack_attribute(update)?,
                ),
            ),
            BuffCommand::ChangeDuration(update) => {
                let selector_valid = match update.selector {
                    BuffDurationSelector::Buff(
                        BuffSelector::IdOrType(value)
                        | BuffSelector::ExactId(value)
                        | BuffSelector::TypeId(value),
                    ) => value > 0,
                    BuffDurationSelector::Buff(BuffSelector::Uid(value)) => value > 0,
                    BuffDurationSelector::Status(status) => status != BuffStatus::Unknown,
                };
                if update.target_uid == 0 || !selector_valid || update.delta == 0 {
                    return Err(BuffCommandError::InvalidDurationChange);
                }
                let plans = self
                    .buffs
                    .iter()
                    .filter(|active| {
                        active.owner_uid == update.target_uid
                            && match update.selector {
                                BuffDurationSelector::Buff(selector) => {
                                    Self::matches_selector(active, selector)
                                }
                                BuffDurationSelector::Status(status) => active
                                    .definition
                                    .as_ref()
                                    .is_some_and(|definition| definition.status == status),
                            }
                    })
                    .filter_map(|active| {
                        Some(DurationChangePlan {
                            target_uid: update.target_uid,
                            buff_uid: active.buff.uid?,
                            duration: active
                                .buff
                                .duration
                                .unwrap_or_default()
                                .saturating_add(update.delta)
                                .max(0),
                        })
                    })
                    .collect();
                (update.origin, BuffPlanAction::ChangeDuration(plans))
            }
            BuffCommand::RefreshDuration(update) => {
                if update.target_uid == 0 || update.buff_uid == 0 || update.minimum_duration <= 0 {
                    return Err(BuffCommandError::InvalidDurationChange);
                }
                let active = self
                    .buffs
                    .iter()
                    .find(|active| {
                        active.owner_uid == update.target_uid
                            && active.buff.uid == Some(update.buff_uid)
                    })
                    .ok_or(BuffCommandError::InvalidDurationChange)?;
                let current_duration = active.buff.duration.unwrap_or_default();
                let plans = (current_duration < update.minimum_duration)
                    .then_some(DurationChangePlan {
                        target_uid: update.target_uid,
                        buff_uid: update.buff_uid,
                        duration: update.minimum_duration,
                    })
                    .into_iter()
                    .collect();
                (update.origin, BuffPlanAction::ChangeDuration(plans))
            }
            BuffCommand::RefreshDurationBySelector(update) => {
                let selector_valid = match update.selector {
                    BuffSelector::IdOrType(value)
                    | BuffSelector::ExactId(value)
                    | BuffSelector::TypeId(value) => value > 0,
                    BuffSelector::Uid(value) => value > 0,
                };
                if update.target_uid == 0 || !selector_valid || update.minimum_duration <= 0 {
                    return Err(BuffCommandError::InvalidDurationChange);
                }
                let plans = self
                    .buffs
                    .iter()
                    .filter(|active| {
                        active.owner_uid == update.target_uid
                            && Self::matches_selector(active, update.selector)
                    })
                    .filter_map(|active| {
                        let duration = active.buff.duration.unwrap_or_default();
                        if duration <= 0 {
                            return None;
                        }
                        Some(DurationChangePlan {
                            target_uid: update.target_uid,
                            buff_uid: active.buff.uid?,
                            duration: duration.max(update.minimum_duration),
                        })
                    })
                    .collect();
                (update.origin, BuffPlanAction::ChangeDuration(plans))
            }
            BuffCommand::AddSpecialCount(update) => {
                if update.target_uid == 0
                    || update.count <= 0
                    || !update.marker_ids.iter().any(|id| *id > 0)
                {
                    return Err(BuffCommandError::InvalidSpecialCount);
                }
                (
                    update.origin,
                    BuffPlanAction::AddSpecialCount(SpecialCountPlan {
                        target_uid: update.target_uid,
                        marker_ids: update.marker_ids,
                        count: update.count,
                        publication: update.publication,
                    }),
                )
            }
            BuffCommand::ReserveChildUids(reservation) => {
                if reservation.target_uid == 0 || reservation.count <= 0 {
                    return Err(BuffCommandError::InvalidUidReservation);
                }
                (
                    reservation.origin,
                    BuffPlanAction::ReserveChildUids(UidReservationPlan {
                        target_uid: reservation.target_uid,
                        uids: super::super::uid_policy::children(
                            self,
                            reservation.target_uid,
                            reservation.count,
                        ),
                    }),
                )
            }
            BuffCommand::ReserveGrantUid(reservation) => {
                if reservation.target_uid == 0 || reservation.buff_id <= 0 {
                    return Err(BuffCommandError::InvalidUidReservation);
                }
                BuffDefinition::configured(self.catalog().game_data(), reservation.buff_id)
                    .ok_or(BuffCommandError::MissingDefinition(reservation.buff_id))?;
                let uid = super::super::uid_policy::children(self, reservation.target_uid, 1)[0];
                (
                    reservation.origin,
                    BuffPlanAction::ReserveGrantUid(GrantUidReservationPlan {
                        target_uid: reservation.target_uid,
                        buff_id: reservation.buff_id,
                        uid,
                    }),
                )
            }
            BuffCommand::FanoutEntryHalos(fanout) => {
                if fanout.origin.domain != RuleDomain::Lifecycle
                    || fanout.origin.key != ENTITY_ENTRY_HALO_KEY
                    || fanout.target_uids.is_empty()
                    || fanout.target_uids.contains(&0)
                {
                    return Err(BuffCommandError::InvalidLifecycle);
                }
                (
                    fanout.origin,
                    BuffPlanAction::FanoutEntryHalos(
                        self.entry_halo_fanout_plans(hp, &fanout.target_uids),
                    ),
                )
            }
            BuffCommand::AdvanceDuration(advance) => {
                if advance.origin.domain != RuleDomain::EffectTime
                    || advance.origin.key.opcode != advance.take_stage
                {
                    return Err(BuffCommandError::InvalidDurationAdvance);
                }
                let plans = self.plan_duration_advances_matching(
                    advance.take_stage,
                    &advance.owner_uids,
                    advance.buff_uids.as_deref(),
                    advance.non_attack_phase,
                );
                (advance.origin, BuffPlanAction::AdvanceDuration(plans))
            }
            BuffCommand::SyncRoundStartDuration(sync) => {
                if sync.origin.domain != RuleDomain::Lifecycle
                    || sync.origin.key != ROUND_START_DURATION_SYNC_KEY
                {
                    return Err(BuffCommandError::InvalidLifecycle);
                }
                (
                    sync.origin,
                    BuffPlanAction::SyncRoundStartDuration(
                        self.plan_round_start_duration_sync(&sync.owner_uids),
                    ),
                )
            }
        };
        Ok(BuffPlan {
            origin,
            depletion,
            action,
            array_owner,
        })
    }

    fn plan_attack_charge(&self, consume: BuffConsume) -> Result<ConsumePlan, BuffCommandError> {
        if let BuffSelector::Uid(buff_uid) = consume.selector
            && consume.amount == 1
            && crate::engine::skill::buff_act::bullet::retains_final_charge(
                self,
                consume.target_uid,
                buff_uid,
            )
        {
            return Ok(ConsumePlan {
                target_uid: consume.target_uid,
                actions: Vec::new(),
            });
        }
        self.plan_consume(consume, false, ConsumeField::Configured)
    }
}
