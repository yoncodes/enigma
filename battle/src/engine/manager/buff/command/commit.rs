use super::*;
use crate::engine::{
    event::payload::BuffExpiry,
    skill::{
        behavior::registry::{DIRECT_DISPEL_KEY, FORCE_DISPEL_KEY},
        rule::RuleDomain,
    },
};

impl BuffManager {
    /// Applies a validated `BuffPlan` exactly once without re-resolving its policies.
    pub(crate) fn commit(&mut self, hp: &HpManager, plan: BuffPlan) -> BuffChanges {
        let pre_add_refreshes = plan.pre_add_refreshes();
        let stack_trim_removed = plan.stack_trim_removed();
        let stack_replacement = matches!(
            &plan.action,
            BuffPlanAction::Grant(grant) | BuffPlanAction::Accumulate(grant)
                if grant.transition.is_some()
        );
        let origin = plan.origin;
        let catalog = self.catalog();
        let changes = match plan.action {
            BuffPlanAction::Grant(plan) => {
                let markers = plan.refresh_initial_state_markers();
                let burn = plan.burn_application();
                let refresh = plan.layer_refresh.is_some();
                let replaced_uids = plan.replacement_uids.clone();
                let snapshot_markers = plan.snapshot_markers;
                let discarded_act_info_markers = (plan.action == GrantAction::DiscardWeaker)
                    .then(|| {
                        let buff_uid = plan.uid?.uid;
                        let target_uid = if plan.snapshot_markers {
                            0
                        } else {
                            plan.route.target_uid
                        };
                        Some(
                            plan.initial_act_info_markers
                                .clone()?
                                .into_iter()
                                .filter_map(move |info| {
                                    Some(BuffActInfoMarkerResult {
                                        target_uid,
                                        buff_uid,
                                        act_id: info.act_id?,
                                        params: info.param,
                                        str_param: info.str_param,
                                        team_type: 0,
                                    })
                                })
                                .collect::<Vec<_>>(),
                        )
                    })
                    .flatten()
                    .unwrap_or_default();
                let change = self.commit_grant_plan(hp, *plan);
                let mut changes = BuffChanges::new(catalog, origin, change)
                    .with_refresh_initial_state_markers(markers);
                for marker in discarded_act_info_markers {
                    changes = changes.with_act_info_marker(marker);
                }
                changes.replaced_uids = replaced_uids;
                changes.leading_pre_markers = snapshot_markers
                    && changes
                        .change
                        .added
                        .as_ref()
                        .is_some_and(|added| !added.pre_markers.is_empty());
                if changes.change.rejected.is_none() && (refresh || changes.change.added.is_some())
                {
                    changes.burn_application = burn.map(|application| {
                        let application = application.with_committed_add_layer(&changes.change);
                        if origin.domain == crate::engine::skill::rule::RuleDomain::Behavior
                            && origin.key == crate::engine::skill::behavior::registry::ADD_BUFF_KEY
                        {
                            application.with_partial_overflow(&changes.change)
                        } else {
                            application
                        }
                    });
                }
                changes
            }
            BuffPlanAction::GrantInternalChild(plan) => {
                let change = self.commit_grant_plan(hp, *plan);
                BuffChanges::new(catalog, origin, change).internal()
            }
            BuffPlanAction::Accumulate(plan) => {
                let markers = plan.refresh_initial_state_markers();
                let change = self.commit_grant_plan(hp, *plan);
                BuffChanges::without_refresh_echo(catalog, origin, change)
                    .with_refresh_initial_state_markers(markers)
            }
            BuffPlanAction::Consume(plan) => BuffChanges::without_refresh_echo(
                catalog,
                origin,
                plan.actions.into_iter().fold(
                    BuffReplaceResult::default(),
                    |mut change, action| {
                        let next = self.commit_consume_action(plan.target_uid, action);
                        change.removed.extend(next.removed);
                        change.refreshed.extend(next.refreshed);
                        change
                    },
                ),
            ),
            BuffPlanAction::ConsumeAttackCharge {
                consume,
                diamond_bullet_triggered,
            } => {
                let target_uid = consume.target_uid;
                let result = consume.actions.into_iter().fold(
                    BuffReplaceResult::default(),
                    |mut change, action| {
                        let next = self.commit_consume_action(target_uid, action);
                        change.removed.extend(next.removed);
                        change.refreshed.extend(next.refreshed);
                        change
                    },
                );
                if diamond_bullet_triggered {
                    *self.diamond_bullet_triggers.entry(target_uid).or_default() += 1;
                }
                BuffChanges::without_refresh_echo(catalog, origin, result)
            }
            BuffPlanAction::ConsumeDiamondBulletTrigger { owner_uid, amount } => {
                let triggers = self.diamond_bullet_triggers.entry(owner_uid).or_default();
                *triggers = triggers.saturating_sub(amount);
                *self
                    .diamond_bullet_casts_this_round
                    .entry(owner_uid)
                    .or_default() += 1;
                BuffChanges::new(catalog, origin, BuffReplaceResult::default()).internal()
            }
            BuffPlanAction::ConsumeEffectCount(plan) => {
                for action in plan.actions {
                    self.commit_consume_action(plan.target_uid, action);
                }
                BuffChanges::new(catalog, origin, BuffReplaceResult::default())
            }
            BuffPlanAction::Convert(plan) => {
                let ConvertPlan { consume, grant } = *plan;
                let mut change = consume.actions.into_iter().fold(
                    BuffReplaceResult::default(),
                    |mut change, action| {
                        let next = self.commit_consume_action(consume.target_uid, action);
                        change.removed.extend(next.removed);
                        change.refreshed.extend(next.refreshed);
                        change
                    },
                );
                if let Some(grant) = grant {
                    let granted = self.commit_grant_plan(hp, grant);
                    change.removed.extend(granted.removed);
                    change.refreshed.extend(granted.refreshed);
                    change.added = granted.added;
                    change.rejected = granted.rejected;
                    change.fanout.extend(granted.fanout);
                }
                BuffChanges::new(catalog, origin, change)
            }
            BuffPlanAction::Replace(plan) => {
                BuffChanges::new(catalog, origin, self.commit_replace_plan(hp, *plan))
            }
            BuffPlanAction::Remove(plan) => BuffChanges::new(
                catalog,
                origin,
                BuffReplaceResult {
                    removed: plan
                        .buff_uids
                        .into_iter()
                        .flat_map(|buff_uid| {
                            let Some(index) = self.buffs.iter().position(|active| {
                                active.owner_uid == plan.target_uid
                                    && active.buff.uid == Some(buff_uid)
                            }) else {
                                return Vec::new();
                            };
                            let mut removed = if origin.domain == RuleDomain::Behavior
                                && matches!(origin.key, DIRECT_DISPEL_KEY | FORCE_DISPEL_KEY)
                            {
                                self.dispel_at(index, plan.config_effect)
                            } else {
                                self.remove_at(index, plan.config_effect)
                            };
                            for result in &mut removed {
                                if plan.duration_expired {
                                    result.expiry = BuffExpiry::Forced;
                                }
                                match plan.snapshot {
                                    RemoveSnapshot::Preserve => {}
                                    RemoveSnapshot::ClearAmount => {
                                        result.buff.layer = Some(0);
                                    }
                                    RemoveSnapshot::ClearLayerAndCount => {
                                        result.buff.layer = Some(0);
                                        result.buff.count = Some(0);
                                    }
                                    RemoveSnapshot::ClearCount => {
                                        result.buff.count = Some(0);
                                    }
                                    RemoveSnapshot::ClearDuration => {
                                        result.buff.duration = Some(0);
                                    }
                                    RemoveSnapshot::MarkExpired => {
                                        result.buff.duration = Some(-1);
                                    }
                                }
                            }
                            removed
                        })
                        .collect(),
                    added: None,
                    refreshed: Vec::new(),
                    rejected: None,
                    fanout: Vec::new(),
                },
            ),
            BuffPlanAction::SetAmount(plan) => BuffChanges::set_amount(
                catalog,
                origin,
                BuffReplaceResult {
                    removed: Vec::new(),
                    added: None,
                    refreshed: plan
                        .exists
                        .then(|| {
                            let (layer, count) = match plan.amount {
                                BuffAmount::Layer(value) => (Some(value), None),
                                BuffAmount::Count(value) => (None, Some(value)),
                            };
                            self.update(plan.target_uid, plan.buff_uid, layer, count, None)
                        })
                        .flatten()
                        .into_iter()
                        .collect(),
                    rejected: None,
                    fanout: Vec::new(),
                },
            ),
            BuffPlanAction::SetState(plan) => BuffChanges::new(
                catalog,
                origin,
                BuffReplaceResult {
                    removed: Vec::new(),
                    added: None,

                    refreshed: plan
                        .exists
                        .then(|| {
                            self.set_state(
                                plan.target_uid,
                                plan.buff_uid,
                                plan.ex_info,
                                plan.params,
                                plan.act_info,
                            )
                        })
                        .flatten()
                        .into_iter()
                        .collect(),
                    rejected: None,
                    fanout: Vec::new(),
                },
            ),
            BuffPlanAction::SetInternalState(plan) => BuffChanges::new(
                catalog,
                origin,
                BuffReplaceResult {
                    removed: Vec::new(),
                    added: None,
                    refreshed: plan
                        .exists
                        .then(|| {
                            self.set_state(
                                plan.target_uid,
                                plan.buff_uid,
                                plan.ex_info,
                                plan.params,
                                plan.act_info,
                            )
                        })
                        .flatten()
                        .into_iter()
                        .collect(),
                    rejected: None,
                    fanout: Vec::new(),
                },
            )
            .internal(),
            BuffPlanAction::SetStateSnapshot(plan) => BuffChanges::new(
                catalog,
                origin,
                BuffReplaceResult {
                    removed: Vec::new(),
                    added: None,
                    refreshed: plan
                        .exists
                        .then(|| {
                            self.set_state(
                                plan.target_uid,
                                plan.buff_uid,
                                plan.ex_info,
                                plan.params,
                                plan.act_info,
                            )
                        })
                        .flatten()
                        .into_iter()
                        .collect(),
                    rejected: None,
                    fanout: Vec::new(),
                },
            )
            .with_state_snapshot_wire(catalog),
            BuffPlanAction::SetStateSnapshotWithConfigEffect {
                plan,
                config_effect,
            } => BuffChanges::new(
                catalog,
                origin,
                BuffReplaceResult {
                    removed: Vec::new(),
                    added: None,
                    refreshed: plan
                        .exists
                        .then(|| {
                            self.set_state(
                                plan.target_uid,
                                plan.buff_uid,
                                plan.ex_info,
                                plan.params,
                                plan.act_info,
                            )
                        })
                        .flatten()
                        .into_iter()
                        .collect(),
                    rejected: None,
                    fanout: Vec::new(),
                },
            )
            .with_attributed_state_snapshot_wire(catalog, config_effect),
            BuffPlanAction::AccumulateActValue(update) => {
                self.accumulate_act_value(update.buff_uid, update.act_id, update.delta);
                BuffChanges::new(catalog, origin, BuffReplaceResult::default())
            }
            BuffPlanAction::AccumulateCappedActState(plan) => {
                let changes = BuffChanges::new(
                    catalog,
                    origin,
                    BuffReplaceResult {
                        refreshed: plan
                            .marker
                            .is_some()
                            .then(|| {
                                self.set_state(
                                    plan.state.target_uid,
                                    plan.state.buff_uid,
                                    plan.state.ex_info,
                                    plan.state.params,
                                    plan.state.act_info,
                                )
                            })
                            .flatten()
                            .into_iter()
                            .collect(),
                        ..Default::default()
                    },
                )
                .internal();
                match plan.marker {
                    Some(marker) => changes.with_act_info_marker(marker),
                    None => changes,
                }
            }
            BuffPlanAction::ChangeDuration(plans) => BuffChanges::new(
                catalog,
                origin,
                BuffReplaceResult {
                    refreshed: plans
                        .into_iter()
                        .filter_map(|plan| {
                            self.update(
                                plan.target_uid,
                                plan.buff_uid,
                                None,
                                None,
                                Some(plan.duration),
                            )
                        })
                        .collect(),
                    ..Default::default()
                },
            ),
            BuffPlanAction::AddSpecialCount(plan) => {
                let refreshed =
                    self.add_special_count(plan.target_uid, &plan.marker_ids, plan.count);
                let decryption_key = match (plan.publication, refreshed.is_empty()) {
                    (_, true) | (SpecialCountPublication::CountOnly, false) => None,
                    (SpecialCountPublication::DecryptionKey, false) => {
                        Some(DecryptionKeyReceipt::RoundEnd(plan.target_uid))
                    }
                    (SpecialCountPublication::FieldLevelDecryptionKey, false) => {
                        Some(DecryptionKeyReceipt::FieldLevel(plan.target_uid))
                    }
                    (SpecialCountPublication::AnalysisEntryDecryptionKey { marker_uid }, false) => {
                        refreshed
                            .iter()
                            .any(|refresh| refresh.after.uid == Some(marker_uid))
                            .then_some(DecryptionKeyReceipt::AnalysisEntry(plan.target_uid))
                    }
                };
                let mut changes = BuffChanges::new(
                    catalog,
                    origin,
                    BuffReplaceResult {
                        removed: Vec::new(),
                        added: None,
                        refreshed,
                        rejected: None,
                        fanout: Vec::new(),
                    },
                );
                changes.decryption_key = decryption_key;
                changes
            }
            BuffPlanAction::ReserveChildUids(plan) => {
                for uid in plan.uids {
                    super::uid_policy::commit(self, plan.target_uid, uid);
                }
                BuffChanges::new(catalog, origin, BuffReplaceResult::default())
            }
            BuffPlanAction::ReserveGrantUid(plan) => {
                let uid = super::uid_policy::commit(self, plan.target_uid, plan.uid);
                self.reserve_grant_uid(plan.target_uid, plan.buff_id, uid);
                BuffChanges::new(catalog, origin, BuffReplaceResult::default())
            }
            BuffPlanAction::FanoutEntryHalos(plans) => BuffChanges::new(
                catalog,
                origin,
                BuffReplaceResult {
                    fanout: plans
                        .into_iter()
                        .filter_map(|plan| {
                            let added = self.commit_fanout(
                                hp,
                                Some(plan.carrier_buff_uid),
                                std::slice::from_ref(&plan.fanout),
                            );
                            (!added.is_empty()).then_some(BuffFanoutResult {
                                rule: plan.fanout.spec.rule,
                                emitter_uid: plan.emitter_uid,
                                carrier_buff_uid: plan.carrier_buff_uid,
                                carrier_buff_id: plan.carrier_buff_id,
                                added,
                                refreshed: Vec::new(),
                                allies: Vec::new(),
                            })
                        })
                        .collect(),
                    ..Default::default()
                },
            ),
            BuffPlanAction::AdvanceDuration(plans) => {
                let mut transitions = Vec::new();
                let change =
                    plans
                        .into_iter()
                        .fold(BuffReplaceResult::default(), |mut changes, plan| {
                            if let Some(next) = self.commit_duration_advance(plan) {
                                transitions.extend(
                                    next.removed
                                        .iter()
                                        .cloned()
                                        .map(BuffLifecycleTransition::Removed),
                                );
                                transitions.extend(
                                    next.refreshed
                                        .iter()
                                        .cloned()
                                        .map(BuffLifecycleTransition::Refreshed),
                                );
                                changes.removed.extend(next.removed);
                                changes.refreshed.extend(next.refreshed);
                            }
                            changes
                        });
                BuffChanges::without_refresh_echo(catalog, origin, change)
                    .with_lifecycle_transitions(transitions)
            }
            BuffPlanAction::SyncRoundStartDuration(plans) => BuffChanges::new(
                catalog,
                origin,
                BuffReplaceResult {
                    refreshed: plans
                        .into_iter()
                        .filter_map(|plan| self.commit_round_start_duration_sync(plan))
                        .collect(),
                    ..Default::default()
                },
            ),
        };
        if let Some(owner) = plan.array_owner
            && let Some(added) = changes.change.added.as_ref()
        {
            self.attach_array_owner(added, owner);
        }
        if let Some(added) = changes.change.added.as_ref()
            && let Some(buff_id) = added.buff.buff_id
        {
            self.record_triggered_buff_addition(added.target_uid, buff_id);
        }
        self.reconcile_transition_progress();
        changes
            .with_depletion(plan.depletion)
            .with_pre_add_refreshes(pre_add_refreshes)
            .with_stack_trim_order(stack_trim_removed)
            .with_timed_immunity_order(stack_replacement)
    }

    pub(in crate::engine::manager::buff) fn commit_grant_plan(
        &mut self,
        hp: &HpManager,
        mut plan: GrantPlan,
    ) -> BuffReplaceResult {
        if let Some(transition) = plan.transition {
            return self.commit_replace_plan(hp, *transition);
        }
        let initial_act_info_markers = plan.initial_act_info_markers.clone().or_else(|| {
            plan.initial_act_info.as_ref().map(|values| {
                values
                    .iter()
                    .filter(|info| {
                        info.act_id.is_some_and(|act_id| {
                            plan.definition.projects_initial_wire_state(act_id)
                        })
                    })
                    .cloned()
                    .collect()
            })
        });
        let records_transaction_stack_progress = plan.definition.is_stackable_type()
            && (matches!(plan.layer_refresh, Some(LayerRefreshPlan::Update { .. }))
                || matches!(plan.action, GrantAction::Reject(reason) if reason != BuffRejection::Resisted));
        let records_capped_stack_attempt = plan.definition.is_stackable_type()
            && matches!(plan.layer_refresh, Some(LayerRefreshPlan::Echo { .. }));
        let mut immunity_change = plan
            .immunity_action
            .map(|(owner_uid, action)| self.commit_consume_action(owner_uid, action))
            .unwrap_or_default();
        let mut planned_removed = plan
            .excluded_uids
            .iter()
            .flat_map(|uid| self.delete(plan.route.target_uid, *uid))
            .map(|mut removed| {
                removed.buff.duration = Some(0);
                removed
            })
            .collect::<Vec<_>>();
        planned_removed.extend(
            plan.replacement_uids
                .iter()
                .flat_map(|uid| self.delete(plan.route.target_uid, *uid))
                .map(|mut removed| {
                    removed.buff.duration = Some(0);
                    removed
                }),
        );
        for fanout in &plan.fanout {
            let Some(uid) = fanout.replacement_uid else {
                continue;
            };
            if fanout.replaces_layered_copy() {
                continue;
            }
            planned_removed.extend(
                self.delete(fanout.spec.route.target_uid, uid)
                    .into_iter()
                    .map(|mut removed| {
                        removed.buff.duration = Some(0);
                        removed
                    }),
            );
        }
        for uid in &plan.capacity_eviction_uids {
            planned_removed.extend(self.delete(plan.route.target_uid, *uid).into_iter().map(
                |mut removed| {
                    if removed.buff.uid == Some(*uid) {
                        removed.delete_reason = Some(BuffDeleteReason::Overflow);
                    }
                    removed
                },
            ));
        }
        planned_removed.append(&mut immunity_change.removed);
        let mut stack_trim = std::mem::take(&mut plan.stack_trim).into_iter().fold(
            BuffReplaceResult::default(),
            |mut changes, action| {
                let next = self.commit_consume_action(plan.route.target_uid, action);
                changes.removed.extend(next.removed);
                changes.refreshed.extend(next.refreshed);
                changes
            },
        );
        let mut copy_trims = self.plan_layer_halo_copy_trims(&stack_trim);
        let replacing_rules = plan
            .fanout
            .iter()
            .filter(|fanout| fanout.replaces_layered_copy())
            .map(|fanout| fanout.spec.rule)
            .collect::<Vec<_>>();
        let (per_ally_fanout, fanout): (Vec<_>, Vec<_>) = plan.fanout.iter().partition(|fanout| {
            copy_trims.owns(fanout.spec.rule) || replacing_rules.contains(&fanout.spec.rule)
        });
        copy_trims.own_copy_replacements(&per_ally_fanout, plan.route.buff_id);
        let fanout = fanout.into_iter().cloned().collect::<Vec<_>>();
        let (per_ally_refreshes, fanout_refreshes): (Vec<_>, Vec<_>) = plan
            .fanout_refreshes
            .iter()
            .partition(|refresh| copy_trims.owns(refresh.spec.rule));
        let fanout_refreshes = fanout_refreshes.into_iter().cloned().collect::<Vec<_>>();
        for uid in &plan.pre_add_uids {
            super::uid_policy::commit(self, plan.route.target_uid, *uid);
        }
        let layer_refresh_uid = plan
            .layer_refresh_uid
            .map(|uid| super::uid_policy::commit(self, plan.route.target_uid, uid));
        for uid in &plan.silent_refresh_uids {
            super::uid_policy::commit(self, plan.route.target_uid, *uid);
        }
        let mut change = self.commit_grant_action(
            hp,
            plan.route,
            &plan.definition,
            plan.args,
            super::super::apply::GrantActionPlan {
                action: plan.action,
                repeat: plan.repeat,
                uid: plan.uid,
                refresh_uids: &plan.refresh_uids,
                layer_refresh: plan.layer_refresh,
                layer_refresh_uid,
                fanout: &fanout,
            },
            planned_removed,
        );
        if let Some(progress) = plan.transition_progress {
            self.transition_progress
                .insert((plan.route.target_uid, plan.route.buff_id), progress);
        }
        change
            .fanout
            .extend(self.commit_fanout_refreshes(&fanout_refreshes));
        if !copy_trims.is_empty() || !per_ally_fanout.is_empty() {
            let carrier_buff_uid = change.added.as_ref().and_then(|added| added.buff.uid);
            change.fanout.extend(self.commit_layer_halo_allies(
                hp,
                carrier_buff_uid,
                &per_ally_fanout,
                &per_ally_refreshes,
                copy_trims,
            ));
        }
        change.removed.splice(0..0, stack_trim.removed.drain(..));
        change
            .refreshed
            .splice(0..0, stack_trim.refreshed.drain(..));
        if records_transaction_stack_progress {
            self.record_transaction_stack_progress(plan.route.buff_id);
        }
        if records_capped_stack_attempt {
            self.record_transaction_capped_stack_attempt(plan.route.target_uid, plan.route.buff_id);
        }
        change.refreshed.splice(0..0, immunity_change.refreshed);
        if (plan.initial_params.is_some() || plan.initial_act_info.is_some())
            && let Some(added) = change.added.as_mut()
            && let Some(update) = self.set_state(
                added.target_uid,
                added.buff.uid.unwrap_or_default(),
                None,
                plan.initial_params,
                plan.initial_act_info,
            )
        {
            added.buff = update.after;
            for marker in &mut added.markers {
                marker.effect_num = plan
                    .definition
                    .marker_effect_num(marker.effect_type, added.buff.act_common_params.as_deref());
            }
        }
        if let (Some(added), Some(act_info)) = (change.added.as_mut(), initial_act_info_markers) {
            let target_uid = if plan.snapshot_markers {
                0
            } else {
                added.target_uid
            };
            let buff_uid = added.buff.uid.unwrap_or_default();
            added
                .pre_markers
                .extend(act_info.into_iter().filter_map(|info| {
                    Some(super::BuffActInfoMarkerResult {
                        target_uid,
                        buff_uid,
                        act_id: info.act_id?,
                        params: info.param,
                        str_param: info.str_param,
                        team_type: 0,
                    })
                }));
        }
        let snapshot_buff_uid = change
            .added
            .as_ref()
            .and_then(|added| added.buff.uid)
            .or_else(|| change.refreshed.first().and_then(|update| update.after.uid));
        if let Some(buff_uid) = snapshot_buff_uid {
            self.commit_grant_snapshots(buff_uid, &plan.dot_snapshots);
            self.commit_grant_values(buff_uid, &plan.grant_values);
            self.commit_attr_snapshots(buff_uid, &plan.attr_snapshots);
        }
        if change.added.is_some() {
            for uid in plan.post_add_uids {
                super::uid_policy::commit(self, plan.route.target_uid, uid);
            }
            if let Some(mut added) = change.added.take() {
                self.commit_control_resilience(
                    hp,
                    plan.route.target_uid,
                    &plan.definition,
                    &mut added,
                    &mut change,
                );
                change.added = Some(added);
            }
        }
        change
    }

    fn commit_control_resilience(
        &mut self,
        hp: &HpManager,
        target_uid: i64,
        added_definition: &BuffDefinition,
        added: &mut super::super::BuffApplyResult,
        change: &mut BuffReplaceResult,
    ) {
        let catalog = self.catalog();
        let Some(resistance_id) = added_definition
            .features()
            .iter()
            .find_map(|feature| catalog.resistance_id_for_act(&feature.act_type))
        else {
            return;
        };
        let resilience = self.control_resilience(target_uid);
        if resilience <= 0 {
            return;
        }
        let duration = catalog.control_resilience_duration();
        let Ok(mut resilience_plan) = self.plan_grant_with_source_attack(
            hp,
            GrantRequest {
                source_uid: target_uid,
                target_uid,
                buff_id: resistance_id,
                input: GrantInput::Default,
                occurrences: 1,
                child_uid_reservations: 0,
                uid_mode: GrantUidMode::Normal,
            },
            GrantInputs::default(),
        ) else {
            return;
        };
        resilience_plan.definition.duration = duration;
        resilience_plan.initial_params = Some(format!("807#{resistance_id}#{resilience}"));
        let resilience_change = self.commit_grant_plan(hp, resilience_plan);
        if let Some(resilience_added) = resilience_change.added {
            added.fanout.push(resilience_added);
        }
        change.removed.extend(resilience_change.removed);
        change.refreshed.extend(resilience_change.refreshed);
    }

    fn commit_replace_plan(&mut self, hp: &HpManager, plan: ReplacePlan) -> BuffReplaceResult {
        let mut removed = Vec::new();
        for buff_uid in plan.removed_uids {
            if plan.expire_removed
                && let Some(active) = self.buffs.iter_mut().find(|active| {
                    active.owner_uid == plan.target_uid && active.buff.uid == Some(buff_uid)
                })
            {
                active.buff.duration = Some(0);
            }
            removed.extend(self.delete(plan.target_uid, buff_uid));
        }
        let mut change = self.commit_grant_plan(hp, plan.grant);
        change.removed.splice(0..0, removed);
        change
    }

    pub(in crate::engine::manager::buff) fn commit_consume_action(
        &mut self,
        target_uid: i64,
        action: ConsumeAction,
    ) -> BuffReplaceResult {
        let mut change = BuffReplaceResult {
            removed: Vec::new(),
            added: None,
            refreshed: Vec::new(),
            rejected: None,
            fanout: Vec::new(),
        };
        match action {
            ConsumeAction::Noop => {}
            ConsumeAction::SetInternalActInfo { buff_uid, act_info } => {
                self.set_state(target_uid, buff_uid, None, None, Some(act_info));
            }
            ConsumeAction::Update {
                buff_uid,
                layer,
                count,
            } => {
                change
                    .refreshed
                    .extend(self.update(target_uid, buff_uid, layer, count, None));
            }
            ConsumeAction::Remove {
                buff_uid,
                layer,
                count,
            } => {
                change.removed = self.delete(target_uid, buff_uid);

                if let Some(removed) = change
                    .removed
                    .iter_mut()
                    .find(|removed| removed.buff.uid == Some(buff_uid))
                {
                    removed.depleted = true;
                    if let Some(layer) = layer {
                        removed.buff.layer = Some(layer);
                    }
                    if let Some(count) = count {
                        removed.buff.count = Some(count);
                    }
                }
            }
        }
        change
    }

    #[cfg(test)]
    pub(crate) fn execute(
        &mut self,
        hp: &HpManager,
        command: BuffCommand,
    ) -> Result<BuffChanges, BuffCommandError> {
        let plan = self.plan(hp, command)?;
        Ok(self.commit(hp, plan))
    }
}
