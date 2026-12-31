use super::*;
use crate::engine::{
    manager::buff::attribute_amount,
    skill::buff_act::{injury_bank, registry::GrantParams},
};

impl BuffManager {
    pub(in crate::engine::manager::buff::command) fn plan_grant_with_source_attack(
        &self,
        hp: &HpManager,
        request: GrantRequest,
        inputs: GrantInputs,
    ) -> Result<GrantPlan, BuffCommandError> {
        let requested_layer = match request.input {
            GrantInput::Layer(layer)
            | GrantInput::ChildUid { layer, .. }
            | GrantInput::CopiedChildUid { layer, .. }
            | GrantInput::IndependentInstance { layer, .. }
            | GrantInput::ChildInstance { layer, .. }
            | GrantInput::TriggeredChildInstance { layer, .. } => layer,
            #[cfg(test)]
            GrantInput::UnconditionalLayer(layer) => layer,
            GrantInput::Default
            | GrantInput::ConvertedDot { .. }
            | GrantInput::DiscardWeaker
            | GrantInput::StackReplacement => 0,
        };
        if request.buff_id <= 0 || requested_layer < 0 || request.occurrences == 0 {
            return Err(BuffCommandError::InvalidGrant);
        }
        let mut definition =
            BuffDefinition::configured(self.catalog().game_data(), request.buff_id)
                .ok_or(BuffCommandError::MissingDefinition(request.buff_id))?;
        let force_normal_uid = match request.uid_mode {
            GrantUidMode::Configured | GrantUidMode::RelatedChild => false,
            GrantUidMode::Normal => true,
            GrantUidMode::AllyAction => {
                !super::super::super::ally_action_grant::uses_configured_uid(
                    self.uses_shared_uid_lane(),
                    request.source_uid,
                    request.target_uid,
                    &definition,
                )
            }
        };
        let semantic_grant_allowed = definition.features().iter().all(|feature| {
            feature.kind
                != Some(crate::engine::skill::buff_act::registry::BuffActKind::Rouge2AttrToRole)
                || (feature.arguments_supported
                    && crate::engine::skill::buff_act::rouge2_attr_to_role::hp_delta_fits(
                        &feature.values,
                        self,
                        hp,
                        request.target_uid,
                    ))
        });
        if let GrantInput::CopiedChildUid {
            duration: Some(copied_duration),
            ..
        } = request.input
        {
            definition.duration = copied_duration;
        } else {
            let duration_delta =
                self.grant_duration_delta(hp, request.target_uid, definition.status)
                    + self.grant_inflicted_duration_delta(hp, request.source_uid)
                    + self.grant_type_duration_delta(
                        hp,
                        request.source_uid,
                        definition.effective_type_id(),
                    );
            definition.duration = crate::engine::skill::buff_act::buff_round_add::extend_duration(
                definition.duration,
                duration_delta,
            );
        }
        let occurrences = i32::try_from(request.occurrences)
            .map_err(|_| BuffCommandError::UnsupportedOccurrences(request.occurrences))?;
        let args = match request.input {
            GrantInput::ChildUid {
                layer,
                layer_specified,
            }
            | GrantInput::CopiedChildUid {
                layer,
                layer_specified,
                ..
            }
            | GrantInput::IndependentInstance {
                layer,
                layer_specified,
            }
            | GrantInput::ChildInstance {
                layer,
                layer_specified,
            }
            | GrantInput::TriggeredChildInstance {
                layer,
                layer_specified,
            } => {
                if definition.uses_stack_layer() {
                    BuffAddArgs {
                        layer,
                        count: 0,
                        layer_specified,
                    }
                } else if definition.uses_typed_count() && layer_specified {
                    BuffAddArgs::count(layer)
                } else {
                    BuffAddArgs::count(0)
                }
            }
            GrantInput::StackReplacement => BuffAddArgs::layer(0),
            #[cfg(test)]
            GrantInput::UnconditionalLayer(layer) => BuffAddArgs::layer(layer),
            GrantInput::Default
            | GrantInput::ConvertedDot { .. }
            | GrantInput::DiscardWeaker
            | GrantInput::Layer(_) => {
                let base_amount = if let GrantInput::Layer(amount) = request.input {
                    amount
                } else {
                    1
                };
                let amount = base_amount.checked_mul(occurrences).ok_or(
                    BuffCommandError::UnsupportedOccurrences(request.occurrences),
                )?;
                let layer_specified =
                    matches!(request.input, GrantInput::Layer(_)) || request.occurrences > 1;

                BuffAddArgs {
                    layer: if layer_specified { amount } else { 0 },
                    count: 0,
                    layer_specified,
                }
            }
        };
        let route = BuffRoute::new(request.source_uid, request.target_uid, request.buff_id);
        let mut policy = BuffPolicy::configured(self.catalog().game_data(), request.buff_id)
            .map_err(BuffCommandError::InvalidPolicy)?;
        policy.lifetime.duration = definition.duration;
        if matches!(
            request.input,
            GrantInput::Default | GrantInput::ConvertedDot { .. }
        ) && request.occurrences == 1
        {
            policy.apply_single_grant_rule(&definition, self.uses_shared_uid_lane());
        }
        let force_instance = match request.input {
            GrantInput::IndependentInstance { .. }
            | GrantInput::ChildInstance { .. }
            | GrantInput::TriggeredChildInstance { .. }
            | GrantInput::StackReplacement => true,
            #[cfg(test)]
            GrantInput::UnconditionalLayer(_) => true,
            GrantInput::Default
            | GrantInput::ConvertedDot { .. }
            | GrantInput::DiscardWeaker
            | GrantInput::Layer(_)
            | GrantInput::ChildUid { .. }
            | GrantInput::CopiedChildUid { .. } => false,
        };
        let configured_blocker = (!force_instance)
            .then(|| self.blocking_rejection(request.target_uid, &definition))
            .flatten();
        let checks_immunity =
            !force_instance || matches!(request.input, GrantInput::StackReplacement);
        let immunity = (checks_immunity && semantic_grant_allowed && configured_blocker.is_none())
            .then(|| self.immunity_blocker(request.target_uid, definition.status))
            .flatten();
        let blocker =
            configured_blocker.or_else(|| immunity.as_ref().map(|(reason, _, _)| *reason));
        let resisted = !force_instance
            && semantic_grant_allowed
            && blocker.is_none()
            && match self.resistance(request.target_uid, &definition) {
                resistance if resistance >= 1000 => true,
                resistance if resistance > 0 => {
                    inputs.resist_roll
                        == Some(ResistRoll {
                            target_uid: request.target_uid,
                            buff_id: request.buff_id,
                            resisted: true,
                        })
                }
                _ => false,
            };
        let blocked = blocker.is_some() || resisted || !semantic_grant_allowed;
        let applies_exclusions = !matches!(request.input, GrantInput::DiscardWeaker)
            && (!force_instance || matches!(request.input, GrantInput::StackReplacement));
        let excluded_uids = if blocked || !applies_exclusions {
            Vec::new()
        } else {
            self.exclusion_uids(request.target_uid, &policy)
        };
        let stack_layer = self.grant_layer(route, &definition, args);
        let repeated_stack = !self.uses_shared_uid_lane()
            && request.occurrences > 1
            && definition.is_stackable_type()
            && stack_layer > 1
            && !self.has_buff_id(request.target_uid, request.buff_id)
            && !blocked;
        let stack_reserve_before = if repeated_stack {
            stack_layer.saturating_sub(2)
        } else {
            0
        };
        let configured_reserve = if semantic_grant_allowed {
            i32::try_from(request.child_uid_reservations).map_err(|_| {
                BuffCommandError::UnsupportedOccurrences(request.child_uid_reservations)
            })?
        } else {
            0
        };
        let mut reserve_before = configured_reserve
            .checked_add(
                if semantic_grant_allowed
                    && matches!(request.input, GrantInput::TriggeredChildInstance { .. })
                {
                    1
                } else {
                    stack_reserve_before
                },
            )
            .ok_or(BuffCommandError::UnsupportedOccurrences(
                request.child_uid_reservations,
            ))?;
        let repeat = if force_instance {
            0
        } else if matches!(
            request.input,
            GrantInput::ChildUid { .. } | GrantInput::CopiedChildUid { .. }
        ) && args.count > 0
        {
            1
        } else {
            typed_count_repeat(&definition, args.layer, args.layer_specified, args.count)
        };
        let action = if !semantic_grant_allowed
            || (force_instance && definition.shares_timed_stack_cap() && stack_layer <= 0)
        {
            GrantAction::KeepExisting
        } else if let Some(blocker) = blocker {
            GrantAction::Reject(blocker)
        } else if force_instance {
            GrantAction::Add
        } else if resisted {
            GrantAction::Reject(BuffRejection::Resisted)
        } else if matches!(request.input, GrantInput::DiscardWeaker) {
            GrantAction::DiscardWeaker
        } else {
            self.resolve_grant_action(route, &definition, &policy, args, repeat, stack_layer)
        };
        if action == GrantAction::ReplaceExisting {
            definition.duration =
                super::super::super::family_priority::retained_equal_strength_duration(
                    self,
                    route,
                    &definition,
                    &policy,
                );
            policy.lifetime.duration = definition.duration;
        }
        let reapply_uid_reservations = if action == GrantAction::ReplaceExisting {
            definition
                .features()
                .iter()
                .map(|feature| feature.reapply_uid_reservations)
                .max()
                .unwrap_or_default()
        } else {
            0
        };
        let capacity_eviction_uids = if matches!(action, GrantAction::Add) {
            let (limit, mut uids) = if let Some(capacity) = policy.shared_group_capacity {
                (
                    capacity.max_instances,
                    self.buffs
                        .iter()
                        .filter(|active| active.owner_uid == route.target_uid)
                        .filter(|active| {
                            active.definition.as_ref().is_some_and(|resident| {
                                resident
                                    .shared_group_capacity()
                                    .is_some_and(|(group_id, _)| group_id == capacity.group_id)
                            })
                        })
                        .filter_map(|active| active.buff.uid)
                        .collect::<Vec<_>>(),
                )
            } else if let Some(capacity) = policy.same_type_capacity {
                (
                    capacity,
                    self.buffs
                        .iter()
                        .filter(|active| {
                            active.owner_uid == route.target_uid
                                && active.type_id == policy.effective_type_id
                        })
                        .filter_map(|active| active.buff.uid)
                        .collect::<Vec<_>>(),
                )
            } else {
                (0, Vec::new())
            };
            uids.sort_unstable();
            let remove_count = uids.len().saturating_add(1).saturating_sub(limit as usize);
            uids.into_iter().take(remove_count).collect()
        } else {
            Vec::new()
        };
        let readds_prior_instance = action == GrantAction::Add
            && self
                .added_history_for_owner(route.target_uid)
                .contains(&route.buff_id)
            && !self.buffs.iter().any(|active| {
                active.owner_uid == route.target_uid && active.buff.buff_id == Some(route.buff_id)
            });
        if !self.uses_shared_uid_lane()
            && action == GrantAction::Add
            && semantic_grant_allowed
            && args.layer_specified
            && stack_layer > 0
            && !repeated_stack
            && policy.uid.reserve_before_explicit_layer_apply
            && policy.uid.allocation.uses_child_for_apply(args)
            && !super::super::uid_policy::last_was_child(self, route.target_uid)
        {
            reserve_before =
                reserve_before
                    .checked_add(1)
                    .ok_or(BuffCommandError::UnsupportedOccurrences(
                        request.child_uid_reservations,
                    ))?;
        }
        if reserve_before == 0
            && !super::super::uid_policy::last_was_child(self, route.target_uid)
            && (readds_prior_instance || action == GrantAction::ReplaceExisting)
            && policy.uid.reserve_before_reapply
        {
            reserve_before =
                reserve_before
                    .checked_add(1)
                    .ok_or(BuffCommandError::UnsupportedOccurrences(
                        request.child_uid_reservations,
                    ))?;
        }
        let uid_reserve_before = reserve_before;
        let normal_reserve_before = if action == GrantAction::Add {
            if readds_prior_instance && !force_instance {
                policy.uid.normal_reservations_before_reapply
            } else {
                0
            }
        } else if action == GrantAction::ReplaceExisting {
            policy.uid.normal_reservations_before_reapply
        } else if action == GrantAction::KeepExisting && policy.uid.reserve_normal_on_kept_reapply {
            1
        } else {
            0
        };
        let replacement_uids = if action == GrantAction::ReplaceExisting {
            self.buffs
                .iter()
                .filter(|active| policy.matches(active, route))
                .filter_map(|active| active.buff.uid)
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let stack_child = matches!(request.input, GrantInput::StackReplacement)
            && matches!(request.uid_mode, GrantUidMode::RelatedChild);
        let uid = match action {
            GrantAction::Reject(_) => Some(super::super::uid_policy::plan(
                self,
                route,
                &definition,
                stack_child || policy.uid.allocation.uses_child_for_apply(args),
                0,
                uid_reserve_before,
            )),
            GrantAction::RetainEnhancedVariant => Some(super::super::uid_policy::plan(
                self,
                route,
                &definition,
                policy.uid.allocation.uses_child_for_apply(args),
                0,
                0,
            )),
            GrantAction::DiscardWeaker => Some(super::super::uid_policy::plan(
                self,
                route,
                &definition,
                matches!(
                    request.input,
                    GrantInput::ChildUid { .. }
                        | GrantInput::CopiedChildUid { .. }
                        | GrantInput::ChildInstance { .. }
                        | GrantInput::TriggeredChildInstance { .. }
                        | GrantInput::ConvertedDot { .. }
                ) || policy.uid.allocation.uses_child_for_apply(args),
                0,
                0,
            )),
            GrantAction::Add | GrantAction::ReplaceExisting => {
                Some(super::super::uid_policy::plan(
                    self,
                    route,
                    &definition,
                    stack_child
                        || matches!(
                            request.input,
                            GrantInput::ChildUid { .. }
                                | GrantInput::CopiedChildUid { .. }
                                | GrantInput::ChildInstance { .. }
                                | GrantInput::TriggeredChildInstance { .. }
                                | GrantInput::ConvertedDot { .. }
                        )
                        || (!force_normal_uid
                            && (policy.uid.allocation.uses_child_for_apply(args)
                                || super::super::uid_policy::follows_replaced_halo_copies(
                                    self,
                                    &replacement_uids,
                                    route.target_uid,
                                ))),
                    normal_reserve_before,
                    reserve_before,
                ))
            }
            _ => None,
        };
        let pre_add_uids = super::super::uid_policy::reservations(
            self,
            route.target_uid,
            normal_reserve_before,
            uid_reserve_before,
        );
        let fanout_specs = if matches!(action, GrantAction::Add | GrantAction::ReplaceExisting) {
            self.fanout_specs(
                hp,
                route,
                BuffAddArgs {
                    layer: stack_layer,
                    count: definition.count(args.count),
                    layer_specified: true,
                },
                policy.lifetime.duration,
                action == GrantAction::ReplaceExisting,
            )
        } else {
            Vec::new()
        };
        let fanout_uids = uid
            .map(|root| {
                super::super::uid_policy::children_after_sequence(
                    self,
                    route.target_uid,
                    0,
                    pre_add_uids.iter().copied().chain(std::iter::once(root)),
                    fanout_specs.len() as i32,
                )
            })
            .unwrap_or_default();
        let fanout = fanout_specs
            .into_iter()
            .zip(fanout_uids)
            .map(|((spec, replacement_uid), uid)| PlannedFanout {
                spec,
                uid,
                replacement_uid,
            })
            .collect::<Vec<_>>();
        let refresh_uids = match action {
            GrantAction::RefreshCount
                if matches!(
                    request.input,
                    GrantInput::ChildUid { .. }
                        | GrantInput::CopiedChildUid { .. }
                        | GrantInput::ChildInstance { .. }
                        | GrantInput::TriggeredChildInstance { .. }
                ) =>
            {
                super::super::uid_policy::children(self, route.target_uid, repeat.max(1))
            }
            GrantAction::RefreshCount if definition.reserves_normal_uid_on_count_refresh() => {
                super::super::uid_policy::counted_refreshes(self, route.target_uid, repeat.max(1))
            }
            GrantAction::RefreshCount if definition.reserves_child_uid_on_count_refresh() => {
                super::super::uid_policy::children(self, route.target_uid, repeat)
            }
            GrantAction::Add if definition.uses_typed_count() && repeat > 1 => {
                super::super::uid_policy::children_after_sequence(
                    self,
                    route.target_uid,
                    0,
                    pre_add_uids
                        .iter()
                        .copied()
                        .chain(uid)
                        .chain(fanout.iter().map(|plan| plan.uid)),
                    repeat - 1,
                )
            }
            _ => Vec::new(),
        };
        let layer_refresh = (action == GrantAction::RefreshLayer)
            .then(|| self.plan_layer_refresh(route, &definition, &policy, args))
            .flatten();
        let stack_trim = if definition.trims_timed_stack_cap()
            && matches!(action, GrantAction::Add | GrantAction::RefreshLayer)
        {
            let incoming = definition.raw_layer(args.layer, args.layer_specified, args.count);
            let mut overflow =
                self.grant_overflow(route.source_uid, route.target_uid, route.buff_id, incoming);
            self.buffs
                .iter()
                .filter(|active| {
                    active.effective
                        && active.owner_uid == route.target_uid
                        && active.buff.buff_id == Some(route.buff_id)
                        && !(action == GrantAction::RefreshLayer && policy.matches(active, route))
                })
                .filter_map(|active| {
                    if overflow <= 0 {
                        return None;
                    }
                    let amount = overflow.min(super::super::count_or_layer_from(
                        &active.buff,
                        active.definition.as_ref(),
                    ));
                    overflow -= amount;
                    Some(Self::resolve_active_consume_action(
                        active,
                        amount,
                        DepletedBuff::Remove,
                        ConsumeField::Configured,
                    ))
                })
                .collect()
        } else {
            Vec::new()
        };
        let partially_capped_layer_refresh = layer_refresh.is_some_and(|refresh| {
            self.partially_caps_layer_refresh(route, &definition, &policy, args, refresh)
        });
        let halo_refresh = action == GrantAction::RefreshLayer
            && !crate::engine::buff::halo::carriers(self.catalog(), route.buff_id).is_empty();
        let capped_halo_refresh =
            halo_refresh && matches!(layer_refresh, Some(LayerRefreshPlan::NoChange { .. }));
        let layer_refresh_uid = (action == GrantAction::ProlongDuration
            || matches!(
                layer_refresh,
                Some(LayerRefreshPlan::PromoteRestored { .. })
            )
            || (matches!(layer_refresh, Some(LayerRefreshPlan::Update { .. }))
                && (policy.uid.reserve_on_layer_refresh
                    || partially_capped_layer_refresh
                    || halo_refresh
                    || (self.uses_shared_uid_lane()
                        && definition.is_stackable_type()
                        && definition.uses_child_uid())))
            || (action == GrantAction::RefreshLayer
                && matches!(layer_refresh, Some(LayerRefreshPlan::NoChange { .. }))
                && (halo_refresh
                    || definition.is_stackable_type()
                        && (self.uses_shared_uid_lane()
                            || self.transaction_has_stack_progress(route.buff_id))))
            || (self.uses_shared_uid_lane()
                && matches!(layer_refresh, Some(LayerRefreshPlan::Echo { .. }))
                && !self.transaction_has_capped_stack_attempt(route.target_uid, route.buff_id)))
        .then(|| {
            super::super::uid_policy::plan(
                self,
                route,
                &definition,
                policy.uid.allocation.uses_child_for_apply(args),
                0,
                uid_reserve_before,
            )
        });
        let mut fanout_refreshes = match layer_refresh {
            Some(LayerRefreshPlan::Update {
                buff_uid,
                next_layer,
                next_duration,
                ..
            }) => self.fanout_refresh_specs(hp, route, buff_uid, next_layer, next_duration),
            Some(LayerRefreshPlan::PromoteRestored {
                next_layer,
                next_duration,
                ..
            }) => layer_refresh_uid
                .map(|uid| self.fanout_refresh_specs(hp, route, uid.uid, next_layer, next_duration))
                .unwrap_or_default(),
            _ if action == GrantAction::RefreshExisting => self
                .buffs
                .iter()
                .find(|active| {
                    active.owner_uid == route.target_uid
                        && active.buff.buff_id == Some(route.buff_id)
                })
                .and_then(|active| {
                    Some(self.fanout_refresh_specs(
                        hp,
                        route,
                        active.buff.uid?,
                        active.buff.layer.unwrap_or(stack_layer),
                        active.buff.duration.unwrap_or(policy.lifetime.duration),
                    ))
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        if self.uses_shared_uid_lane() && !fanout_refreshes.is_empty() {
            let reservations = super::super::uid_policy::children_after_sequence(
                self,
                route.target_uid,
                0,
                layer_refresh_uid,
                (0..fanout_refreshes.len()).fold(0_i32, |count, _| count.saturating_add(1)),
            );
            for (refresh, reservation) in fanout_refreshes.iter_mut().zip(reservations) {
                refresh.uid_reservation = Some(reservation);
            }
        }
        let silent_refresh_uids = if self.uses_shared_uid_lane() && capped_halo_refresh {
            let count = self
                .buffs
                .iter()
                .find(|active| {
                    active.owner_uid == route.target_uid
                        && active.buff.buff_id == Some(route.buff_id)
                })
                .and_then(|active| {
                    Some(self.fanout_refresh_specs(
                        hp,
                        route,
                        active.buff.uid?,
                        active.buff.layer.unwrap_or(stack_layer),
                        active.buff.duration.unwrap_or(policy.lifetime.duration),
                    ))
                })
                .map_or(0, |refreshes| refreshes.len() as i32);
            super::super::uid_policy::children_after_sequence(
                self,
                route.target_uid,
                0,
                layer_refresh_uid,
                count,
            )
        } else {
            Vec::new()
        };
        let reserve_after_add = repeated_stack
            || (action == GrantAction::Add
                && policy.uid.reserve_after_first_apply
                && stack_layer > 0);
        let post_add_normal_uids = if (action == GrantAction::Add || reapply_uid_reservations > 0)
            && self.uses_shared_uid_lane()
        {
            super::super::uid_policy::normals_after_sequence(
                self,
                route.target_uid,
                pre_add_uids
                    .iter()
                    .copied()
                    .chain(uid)
                    .chain(fanout.iter().map(|plan| plan.uid))
                    .chain(refresh_uids.iter().copied()),
                policy.uid.normal_reservations_after_first_apply + reapply_uid_reservations,
            )
        } else {
            Vec::new()
        };
        let mut post_add_uids = post_add_normal_uids;
        if reserve_after_add {
            let child_uids = super::super::uid_policy::children_after_sequence(
                self,
                route.target_uid,
                0,
                pre_add_uids
                    .iter()
                    .copied()
                    .chain(uid)
                    .chain(fanout.iter().map(|plan| plan.uid))
                    .chain(refresh_uids.iter().copied())
                    .chain(post_add_uids.iter().copied()),
                if repeated_stack { 2 } else { 1 },
            );
            post_add_uids.extend(child_uids);
        }
        let dot_snapshots = match request.input {
            GrantInput::ConvertedDot { dot_stacks } => Self::plan_converted_dot_snapshots(
                &definition,
                route.source_uid,
                inputs.source_attack,
                dot_stacks,
            ),
            _ => Self::plan_grant_snapshots(
                &definition,
                route.source_uid,
                inputs.source_attack,
                inputs.source_max_hp,
                args,
                matches!(action, GrantAction::Add | GrantAction::ReplaceExisting),
            ),
        };
        let grant_values = self.plan_grant_values(&definition, route.source_uid);
        let initial_act_info = definition.initial_planned_act_info(
            inputs.source_attack,
            hp.get(route.target_uid).max,
            &grant_values,
        );
        let initial_params = self
            .plan_grant_params(&definition, route.source_uid)
            .or_else(|| {
                if !matches!(action, GrantAction::Add | GrantAction::ReplaceExisting) {
                    return None;
                }
                let feature = definition.features().iter().find(|feature| {
                    feature.arguments_supported
                        && feature.grant_params == Some(GrantParams::InjuryBankCapacity)
                })?;
                let (&act_id, args_for_act) = feature.values.split_first()?;
                let amount = attribute_amount(
                    &sonettobuf::BuffInfo {
                        layer: Some(stack_layer),
                        count: Some(definition.count(args.count)),
                        ..Default::default()
                    },
                    Some(&definition),
                );
                injury_bank::initial_params(act_id, args_for_act, hp.max(route.target_uid), amount)
            });
        let transition_progress = (policy.storage == BuffStorage::Single
            && !force_instance
            && BuffManager::tracks_single_transition(&definition)
            && matches!(
                action,
                GrantAction::Add | GrantAction::ReplaceExisting | GrantAction::RefreshExisting
            ))
        .then(|| {
            let current = self
                .transition_progress
                .get(&(route.target_uid, route.buff_id))
                .copied()
                .or_else(|| {
                    self.buffs.iter().find_map(|active| {
                        (active.owner_uid == route.target_uid
                            && active.buff.buff_id == Some(route.buff_id))
                        .then(|| {
                            count_or_layer_from(&active.buff, active.definition.as_ref()).max(1)
                        })
                    })
                })
                .unwrap_or_default();
            current.saturating_add(args.layer.max(args.count).max(1))
        });

        let mut plan = GrantPlan {
            route,
            definition,
            args,
            repeat,
            action,
            excluded_uids,
            replacement_uids,
            capacity_eviction_uids,
            stack_trim,
            pre_add_uids,
            uid,
            refresh_uids,
            layer_refresh_uid,
            silent_refresh_uids,
            layer_refresh,
            fanout,
            fanout_refreshes,
            post_add_uids,
            initial_params,
            initial_act_info,
            initial_act_info_markers: None,
            snapshot_markers: false,
            dot_snapshots,
            grant_values,
            attr_snapshots: Vec::new(),
            immunity_action: immunity.map(|(_, owner_uid, action)| (owner_uid, action)),
            transition_progress,
            transition: None,
        };
        if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Buff) {
            eprintln!(
                "buff uid plan source={} target={} buff={} action={:?} pre={:?} visible={:?} refresh={:?} layer_refresh={:?} fanout={:?} post={:?}",
                route.source_uid,
                route.target_uid,
                route.buff_id,
                plan.action,
                plan.pre_add_uids,
                plan.uid,
                plan.refresh_uids,
                plan.layer_refresh_uid,
                plan.fanout
                    .iter()
                    .map(|fanout| (fanout.spec.route, fanout.uid))
                    .collect::<Vec<_>>(),
                plan.post_add_uids,
            );
        }
        if let Some((threshold, replacement_buff_id)) = plan.definition.stack_transition()
            && threshold > 0
            && replacement_buff_id > 0
        {
            let mut projected = self.clone();
            projected.commit_grant_plan(hp, plan.clone());
            let reached = plan.transition_progress.map_or_else(
                || {
                    projected
                        .buffs
                        .iter()
                        .find(|active| {
                            active.owner_uid == route.target_uid
                                && active.buff.buff_id == Some(route.buff_id)
                        })
                        .is_some_and(|active| {
                            super::super::count_or_layer_from(
                                &active.buff,
                                active.definition.as_ref(),
                            ) >= threshold
                        })
                },
                |progress| progress >= threshold,
            );
            if reached {
                plan.transition = Some(Box::new(self.plan_stack_transition(
                    hp,
                    &plan,
                    replacement_buff_id,
                    inputs,
                )?));
            }
        }
        Ok(plan)
    }
}
