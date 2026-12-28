use super::grant_plan::{
    FanoutSpec, GrantAction, LayerRefreshPlan, PlannedFanout, PlannedFanoutRefresh,
};
use super::*;
use crate::engine::fight::rules::Side;
use crate::engine::skill::buff_act::registry::BuffActKind;

#[derive(Clone, Copy)]
struct BuffInsertion {
    uid_owner: i64,
    uid_plan: uid_policy::UidAllocationPlan,
    effective: bool,
}

pub(super) struct GrantActionPlan<'a> {
    pub(super) action: GrantAction,
    pub(super) repeat: i32,
    pub(super) uid: Option<uid_policy::UidAllocationPlan>,
    pub(super) refresh_uids: &'a [uid_policy::UidAllocationPlan],
    pub(super) layer_refresh: Option<LayerRefreshPlan>,
    pub(super) layer_refresh_uid: Option<i64>,
    pub(super) fanout: &'a [PlannedFanout],
}

impl BuffManager {
    #[cfg(test)]
    pub(crate) fn add(
        &mut self,
        hp: &HpManager,
        source_uid: i64,
        target_uid: i64,
        buff_id: i32,
        layer: i32,
    ) -> Option<BuffApplyResult> {
        self.add_unconditional(hp, source_uid, target_uid, buff_id, layer)
    }

    #[cfg(test)]
    fn add_unconditional(
        &mut self,
        hp: &HpManager,
        source_uid: i64,
        target_uid: i64,
        buff_id: i32,
        layer: i32,
    ) -> Option<BuffApplyResult> {
        let request = command::GrantRequest {
            source_uid,
            target_uid,
            buff_id,
            input: command::GrantInput::UnconditionalLayer(layer),
            occurrences: 1,
            child_uid_reservations: 0,
            uid_mode: super::command::GrantUidMode::Configured,
        };
        self.plan_grant(hp, request)
            .ok()
            .and_then(|plan| self.commit_grant_plan(hp, plan).added)
    }

    #[cfg(test)]
    pub(crate) fn add_replacing_excluded(
        &mut self,
        hp: &HpManager,
        source_uid: i64,
        target_uid: i64,
        buff_id: i32,
        layer: i32,
    ) -> BuffReplaceResult {
        self.add_replacing_excluded_with_layer_specified(
            hp, source_uid, target_uid, buff_id, layer, true,
        )
    }

    #[cfg(test)]
    pub(crate) fn add_replacing_excluded_with_layer_specified(
        &mut self,
        hp: &HpManager,
        source_uid: i64,
        target_uid: i64,
        buff_id: i32,
        layer: i32,
        layer_specified: bool,
    ) -> BuffReplaceResult {
        let request = command::GrantRequest {
            source_uid,
            target_uid,
            buff_id,
            input: if layer_specified {
                command::GrantInput::Layer(layer)
            } else {
                command::GrantInput::Default
            },
            occurrences: 1,
            child_uid_reservations: 0,
            uid_mode: super::command::GrantUidMode::Configured,
        };
        self.plan_grant(hp, request)
            .map(|plan| self.commit_grant_plan(hp, plan))
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn add_repeated_replacing_excluded(
        &mut self,
        hp: &HpManager,
        source_uid: i64,
        target_uid: i64,
        buff_id: i32,
        layer: i32,
    ) -> BuffReplaceResult {
        let request = command::GrantRequest {
            source_uid,
            target_uid,
            buff_id,
            input: command::GrantInput::Default,
            occurrences: u32::try_from(layer).unwrap_or_default(),
            child_uid_reservations: 0,
            uid_mode: super::command::GrantUidMode::Configured,
        };
        self.plan_grant(hp, request)
            .map(|plan| self.commit_grant_plan(hp, plan))
            .unwrap_or_default()
    }

    fn add_one_with_uid(
        &mut self,
        hp: &HpManager,
        route: BuffRoute,
        definition: &BuffDefinition,
        args: BuffAddArgs,
        insertion: BuffInsertion,
    ) -> Option<BuffApplyResult> {
        let BuffInsertion {
            uid_owner,
            uid_plan,
            effective,
        } = insertion;
        let layer = self.grant_layer(route, definition, args);
        let BuffRoute {
            source_uid,
            target_uid,
            buff_id,
        } = route;
        let team_type = self.team_type(target_uid).unwrap_or_default();
        let uid = uid_policy::commit(self, uid_owner, uid_plan);
        let count = definition.count(args.count);
        let mut buff = BuffInfo {
            buff_id: Some(buff_id),
            duration: Some(definition.duration),
            uid: Some(uid),
            ex_info: Some(
                definition
                    .features()
                    .iter()
                    .find_map(|feature| {
                        feature.arguments_supported.then(|| {
                            feature
                                .wire?
                                .initial_private_state(&feature.values)
                                .filter(|value| *value > 0)
                        })?
                    })
                    .unwrap_or_default(),
            ),
            from_uid: Some(source_uid),
            count: Some(count),
            layer: Some(layer.max(0)),
            act_common_params: Some(definition.act_common_params.clone()),
            r#type: Some(buff_wire_type(
                self.catalog(),
                buff_id,
                source_uid,
                target_uid,
            )),
            ..Default::default()
        };
        let current_hp = hp.current(target_uid);
        let pre_markers = definition.initial_wire_states(target_uid, uid, team_type, current_hp);
        let pre_effects = definition.pre_add_wire_effects(target_uid);
        buff.act_info = pre_markers
            .iter()
            .map(|marker| BuffActInfo {
                act_id: Some(marker.act_id),
                param: marker.params.clone(),
                str_param: marker.str_param.clone().or_else(|| Some(String::new())),
            })
            .collect();

        self.buffs.push(ActiveBuff {
            owner_uid: target_uid,
            team_type,
            type_id: definition.effective_type_id(),
            definition: Some(definition.clone()),
            fanout_emitter_uid: None,
            fanout_carrier_uid: None,
            array_owner: None,
            effective,
            moxie_field: moxie_field::MoxieField::from_buff(&buff, Some(definition)),
            buff: buff.clone(),
        });
        let added_totals = if effective {
            self.count_added(
                target_uid,
                buff_id,
                count_or_layer_from(&buff, Some(definition)),
            )
        } else {
            None
        };
        let (pre_markers, pre_effects, markers) = if effective {
            let pre_markers = pre_markers
                .into_iter()
                .filter(|marker| definition.projects_initial_wire_state(marker.act_id))
                .collect();
            let markers = definition
                .command_add_wire_markers()
                .into_iter()
                .map(|effect_type| {
                    BuffMarkerResult::new(
                        target_uid,
                        effect_type,
                        definition
                            .marker_effect_num(effect_type, buff.act_common_params.as_deref()),
                        0,
                    )
                })
                .collect();
            (pre_markers, pre_effects, markers)
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };

        Some(BuffApplyResult {
            source_uid,
            target_uid,
            effective,
            added_totals,
            buff,
            pre_markers,
            pre_effects,
            markers,
            fanout: Vec::new(),
            derived_by: None,
        })
    }

    fn add_with_definition_using_uid(
        &mut self,
        hp: &HpManager,
        route: BuffRoute,
        definition: &BuffDefinition,
        args: BuffAddArgs,
        uid: uid_policy::UidAllocationPlan,
        fanout: &[PlannedFanout],
    ) -> Option<BuffApplyResult> {
        let mut applied = self.add_one_with_uid(
            hp,
            route,
            definition,
            args,
            BuffInsertion {
                uid_owner: route.target_uid,
                uid_plan: uid,
                effective: true,
            },
        )?;
        let completes_after_copy = fanout.iter().any(|plan| {
            let spec = &plan.spec;
            spec.route.target_uid == route.target_uid
                && crate::engine::skill::buff_act::registry::kind(
                    spec.rule.opcode,
                    spec.rule.type_name,
                ) == Some(BuffActKind::MasterHalo)
        });
        if !completes_after_copy && applied.added_totals.is_some() {
            self.record_acquisition(route.target_uid, route.buff_id);
        }
        applied.fanout = self.commit_fanout(hp, applied.buff.uid, fanout);
        if completes_after_copy && applied.added_totals.is_some() {
            self.record_acquisition(route.target_uid, route.buff_id);
        }
        Some(applied)
    }

    pub(super) fn commit_grant_action(
        &mut self,
        hp: &HpManager,
        route: BuffRoute,
        definition: &BuffDefinition,
        args: BuffAddArgs,
        plan: GrantActionPlan<'_>,
        removed: Vec<BuffRemoveResult>,
    ) -> BuffReplaceResult {
        let GrantActionPlan {
            action,
            repeat,
            uid,
            refresh_uids,
            layer_refresh,
            layer_refresh_uid,
            fanout,
        } = plan;
        let mut result = BuffReplaceResult::default();
        match action {
            GrantAction::Reject(reason) => {
                result.rejected = Some(self.reject_grant(route, definition, args, reason, uid));
            }
            GrantAction::RefreshCount => {
                result.refreshed = if args.count > 0 && repeat == 1 {
                    self.refresh_typed_count_once_using_uid(
                        route.source_uid,
                        route.target_uid,
                        route.buff_id,
                        definition,
                        args.count,
                        refresh_uids.first().copied(),
                    )
                    .into_iter()
                    .collect()
                } else {
                    self.refresh_typed_count_using_uids(
                        route.source_uid,
                        route.target_uid,
                        route.buff_id,
                        definition,
                        repeat,
                        refresh_uids,
                    )
                };
            }
            GrantAction::RefreshLayer => {
                result.refreshed = match layer_refresh {
                    Some(plan) => self.commit_layer_refresh(
                        route.source_uid,
                        route.target_uid,
                        plan,
                        layer_refresh_uid,
                    ),
                    None => self.refresh_stack_layer(
                        route.source_uid,
                        route.target_uid,
                        route.buff_id,
                        definition,
                        args,
                    ),
                }
                .into_iter()
                .collect();
            }
            GrantAction::RefreshExisting => {
                result.refreshed = self
                    .refresh_existing(route, definition)
                    .into_iter()
                    .collect();
            }
            GrantAction::ProlongDuration => {
                result.refreshed = self
                    .prolong_duration(route, definition)
                    .into_iter()
                    .collect();
            }
            GrantAction::KeepExisting => {}
            GrantAction::DiscardWeaker => {
                if let Some(uid) = uid {
                    uid_policy::commit(self, route.target_uid, uid);
                }
            }
            GrantAction::RetainEnhancedVariant => {
                if let Some(uid) = uid {
                    uid_policy::commit(self, route.target_uid, uid);
                }
            }
            GrantAction::ReplaceExisting => {
                result.added = uid.and_then(|uid| {
                    self.add_with_definition_using_uid(hp, route, definition, args, uid, fanout)
                });
            }
            GrantAction::Add => {
                result.added = uid.and_then(|uid| {
                    self.add_with_definition_using_uid(hp, route, definition, args, uid, fanout)
                });
                if result.added.is_some() && repeat > 1 {
                    result.refreshed = self.refresh_typed_count_using_uids(
                        route.source_uid,
                        route.target_uid,
                        route.buff_id,
                        definition,
                        repeat - 1,
                        refresh_uids,
                    );
                }
            }
        }
        result.removed = removed;
        result
    }

    fn refresh_existing(
        &mut self,
        route: BuffRoute,
        definition: &BuffDefinition,
    ) -> Option<BuffUpdateResult> {
        let active = self.buffs.iter_mut().find(|active| {
            active.owner_uid == route.target_uid && active.buff.buff_id == Some(route.buff_id)
        })?;
        let before = active.buff.clone();
        active.buff.duration = Some(
            active
                .buff
                .duration
                .unwrap_or_default()
                .max(definition.duration),
        );
        Some(BuffUpdateResult {
            source_uid: route.source_uid,
            target_uid: route.target_uid,
            before,
            after: active.buff.clone(),
            added_totals: None,
        })
    }

    // "Can be stacked to prolong the duration": the grant's duration adds to the held copy of
    // its type family, which keeps its own id.
    fn prolong_duration(
        &mut self,
        route: BuffRoute,
        definition: &BuffDefinition,
    ) -> Option<BuffUpdateResult> {
        let type_id = definition.effective_type_id();
        let active = self.buffs.iter_mut().find(|active| {
            active.owner_uid == route.target_uid
                && active.type_id == type_id
                && active
                    .definition
                    .as_ref()
                    .is_some_and(BuffDefinition::prolongs_duration)
        })?;
        let before = active.buff.clone();
        active.buff.duration = Some(
            active
                .buff
                .duration
                .unwrap_or_default()
                .saturating_add(definition.duration),
        );
        Some(BuffUpdateResult {
            source_uid: route.source_uid,
            target_uid: route.target_uid,
            before,
            after: active.buff.clone(),
            added_totals: None,
        })
    }

    fn reject_grant(
        &mut self,
        route: BuffRoute,
        definition: &BuffDefinition,
        args: BuffAddArgs,
        reason: BuffRejection,
        uid: Option<uid_policy::UidAllocationPlan>,
    ) -> BuffRejectResult {
        let uid = uid.unwrap_or_else(|| uid_policy::normal(self, route.target_uid, 0));
        let uid = uid_policy::commit(self, route.target_uid, uid);
        BuffRejectResult {
            target_uid: route.target_uid,
            reason,
            type_id: definition.effective_type_id(),
            buff: BuffInfo {
                buff_id: Some(route.buff_id),
                duration: Some(definition.duration),
                uid: Some(uid),
                ex_info: Some(0),
                from_uid: Some(route.source_uid),
                count: Some(definition.count(args.count)),
                layer: Some(if definition.uses_stack_layer() {
                    definition.layer(args.layer, args.layer_specified, args.count)
                } else {
                    0
                }),
                act_common_params: Some(definition.act_common_params.clone()),
                r#type: Some(buff_wire_type(
                    self.catalog(),
                    route.buff_id,
                    route.source_uid,
                    route.target_uid,
                )),
                ..Default::default()
            },
        }
    }

    pub(super) fn blocking_rejection(
        &self,
        target_uid: i64,
        definition: &BuffDefinition,
    ) -> Option<BuffRejection> {
        self.buffs.iter().find_map(|active| {
            let resident_buff_id = active.buff.buff_id.unwrap_or_default();
            let resident = active.definition.as_ref()?;
            let incoming_blocks_resident = definition.blocks_type(resident.effective_type_id())
                || definition.blocks_status_id(resident.status_id);
            let resident_blocks_incoming = resident.blocks_type(definition.effective_type_id())
                || resident.blocks_status_id(definition.status_id)
                || super::type_rule::refuses(
                    resident.effective_type_id(),
                    definition.effective_type_id(),
                );
            if active.owner_uid != target_uid
                || incoming_blocks_resident
                || !resident_blocks_incoming
            {
                return None;
            }
            Some(Self::rejection_for_blocker(resident_buff_id, resident))
        })
    }

    fn rejection_for_blocker(buff_id: i32, resident: &BuffDefinition) -> BuffRejection {
        if resident.is_visible()
            && let Some(act) = resident.features().iter().find_map(|feature| {
                if feature.kind != Some(BuffActKind::Immunity) {
                    return None;
                }
                let act_id = *feature.values.first()?;
                crate::engine::skill::buff_act::registry::find(act_id, &feature.act_type)
                    .map(|definition| definition.key)
            })
        {
            return BuffRejection::Immunity { buff_id, act };
        }
        BuffRejection::Blocked(buff_id)
    }

    // "A chance to resist that status based on their resistance to the status", in permille;
    // 1000 is the client's full-resistance mark.
    pub(super) fn resistance(&self, target_uid: i64, definition: &BuffDefinition) -> i32 {
        let catalog = self.catalog();
        let base = self
            .entities
            .iter()
            .find(|tracked| tracked.uid == target_uid)
            .and_then(|tracked| catalog.monster_resistances(tracked.model_id))
            .unwrap_or_default();
        definition
            .features()
            .iter()
            .filter_map(|feature| {
                let resistance_id = catalog.resistance_id_for_act(&feature.act_type)?;
                let bonus = AttrId::from_raw(resistance_id)
                    .map(|attr| self.attribute_delta(target_uid, attr))
                    .unwrap_or_default();
                Some(base.by_id(resistance_id).unwrap_or_default() + bonus)
            })
            .max()
            .unwrap_or_default()
    }

    pub(crate) fn buff_resistance(&self, target_uid: i64, buff_id: i32) -> i32 {
        BuffDefinition::configured(self.catalog().game_data(), buff_id)
            .map(|definition| self.resistance(target_uid, &definition))
            .unwrap_or_default()
    }

    pub(super) fn control_resilience(&self, target_uid: i64) -> i32 {
        let catalog = self.catalog();
        let base = self
            .entities
            .iter()
            .find(|tracked| tracked.uid == target_uid)
            .and_then(|tracked| catalog.monster_resistances(tracked.model_id))
            .map(|resistances| resistances.control_resilience)
            .unwrap_or_default();
        base + self.attribute_delta(target_uid, AttrId::ControlResilience)
    }

    pub(super) fn immunity_blocker(
        &self,
        target_uid: i64,
        incoming_status: BuffStatus,
    ) -> Option<(BuffRejection, i64, command::ConsumeAction)> {
        let target_team = self.team_type(target_uid);
        self.buffs.iter().find_map(|active| {
            let definition = active.definition.as_ref()?;
            definition.features().iter().find_map(|feature| {
                let buff_id = active.buff.buff_id.unwrap_or_default();
                let mut reason = BuffRejection::Blocked(buff_id);
                let action = match feature.kind {
                    Some(BuffActKind::Immunity)
                        if active.owner_uid == target_uid
                            && definition.exclude_type_ids().is_empty()
                            && definition.exclude_status_ids().is_empty()
                            && incoming_status.is_bad() =>
                    {
                        reason = Self::rejection_for_blocker(buff_id, definition);
                        command::ConsumeAction::Noop
                    }
                    Some(BuffActKind::ImmunityTimes)
                        if active.owner_uid == target_uid
                            && feature.values.get(1).copied().map(BuffStatus::from_id)
                                == Some(incoming_status)
                            && active.buff.count.unwrap_or_default() > 0 =>
                    {
                        let act_id = *feature.values.first()?;
                        let act = crate::engine::skill::buff_act::registry::find(
                            act_id,
                            &feature.act_type,
                        )?
                        .key;
                        reason = BuffRejection::TimedImmunity {
                            buff_id,
                            carrier_uid: active.buff.uid?,
                            act,
                        };
                        Self::resolve_active_consume_action(
                            active,
                            1,
                            DepletedBuff::Remove,
                            command::ConsumeField::Count,
                        )
                    }
                    Some(BuffActKind::TeamImmunityTimes)
                        if Some(active.team_type) == target_team
                            && feature.values.get(1).copied().map(BuffStatus::from_id)
                                == Some(incoming_status) =>
                    {
                        let act_id = *feature.values.first()?;
                        let mut act_info = active.buff.act_info.clone();
                        let info = act_info
                            .iter_mut()
                            .find(|info| info.act_id == Some(act_id))?;
                        let remaining = info.param.first_mut()?;
                        if *remaining <= 0 {
                            return None;
                        }
                        *remaining -= 1;
                        command::ConsumeAction::SetInternalActInfo {
                            buff_uid: active.buff.uid?,
                            act_info,
                        }
                    }
                    _ => return None,
                };
                Some((reason, active.owner_uid, action))
            })
        })
    }

    fn refresh_typed_count_once_using_uid(
        &mut self,
        source_uid: i64,
        target_uid: i64,
        buff_id: i32,
        definition: &BuffDefinition,
        intent_count: i32,
        planned_uid: Option<uid_policy::UidAllocationPlan>,
    ) -> Option<BuffUpdateResult> {
        if !definition.uses_typed_count() {
            return None;
        }
        let index = self.buffs.iter().position(|active| {
            active.owner_uid == target_uid && active.buff.buff_id == Some(buff_id)
        })?;
        if let Some(plan) = planned_uid {
            uid_policy::commit(self, target_uid, plan);
        }
        let delta = definition.count(intent_count);
        let active = &mut self.buffs[index];
        let before = active.buff.clone();
        active.buff.count = Some(before.count.unwrap_or_default() + delta);
        active.buff.duration = Some(before.duration.unwrap_or_default().max(definition.duration));
        let after = active.buff.clone();
        let added_totals = self.record_added(target_uid, buff_id, delta);
        Some(BuffUpdateResult {
            source_uid,
            target_uid,
            before,
            after,
            added_totals,
        })
    }

    fn refresh_typed_count_using_uids(
        &mut self,
        source_uid: i64,
        target_uid: i64,
        buff_id: i32,
        definition: &BuffDefinition,
        repeat: i32,
        planned_uids: &[uid_policy::UidAllocationPlan],
    ) -> Vec<BuffUpdateResult> {
        if !definition.uses_typed_count() || repeat <= 0 {
            return Vec::new();
        }

        let Some(index) = self.buffs.iter().position(|active| {
            active.owner_uid == target_uid && active.buff.buff_id == Some(buff_id)
        }) else {
            return Vec::new();
        };
        let mut updates = Vec::with_capacity(repeat as usize);
        for iteration in 0..repeat {
            if let Some(plan) = planned_uids.get(iteration as usize) {
                uid_policy::commit(self, target_uid, *plan);
            }
            let active = &mut self.buffs[index];
            let before = active.buff.clone();
            active.buff.count = Some(before.count.unwrap_or_default() + definition.count(0));
            active.buff.duration =
                Some(before.duration.unwrap_or_default().max(definition.duration));
            let after = active.buff.clone();
            let added_totals = self.record_added(target_uid, buff_id, definition.count(0));
            updates.push(BuffUpdateResult {
                source_uid,
                target_uid,
                before,
                after,
                added_totals,
            });
        }
        updates
    }

    fn refresh_stack_layer(
        &mut self,
        source_uid: i64,
        target_uid: i64,
        buff_id: i32,
        definition: &BuffDefinition,
        args: BuffAddArgs,
    ) -> Option<BuffUpdateResult> {
        if !definition.uses_stack_layer() {
            return None;
        }
        let route = BuffRoute::new(source_uid, target_uid, buff_id);
        let policy = BuffPolicy::configured(self.catalog().game_data(), buff_id).ok()?;
        let plan = self.plan_layer_refresh(route, definition, &policy, args)?;
        let promoted_uid = matches!(plan, LayerRefreshPlan::PromoteRestored { .. }).then(|| {
            let planned = uid_policy::plan(
                self,
                route,
                definition,
                policy.uid.allocation.uses_child_for_apply(args),
                0,
                0,
            );
            uid_policy::commit(self, target_uid, planned)
        });
        self.commit_layer_refresh(source_uid, target_uid, plan, promoted_uid)
    }

    fn commit_layer_refresh(
        &mut self,
        source_uid: i64,
        target_uid: i64,
        plan: LayerRefreshPlan,
        promoted_uid: Option<i64>,
    ) -> Option<BuffUpdateResult> {
        let (index, next_layer, next_duration, requested_added) = match plan {
            LayerRefreshPlan::NoChange { acquisition } => {
                if let Some(buff_id) = acquisition {
                    self.record_acquisition(target_uid, buff_id);
                }
                return None;
            }
            LayerRefreshPlan::Echo { buff_uid } => {
                let active = self.buffs.iter().find(|active| {
                    active.owner_uid == target_uid && active.buff.uid == Some(buff_uid)
                })?;
                return Some(BuffUpdateResult {
                    source_uid,
                    target_uid,
                    before: active.buff.clone(),
                    after: active.buff.clone(),
                    added_totals: None,
                });
            }
            LayerRefreshPlan::PromoteRestored {
                buff_id,
                next_layer,
                next_duration,
                requested_added,
            } => {
                let index = self.buffs.iter().position(|active| {
                    active.owner_uid == target_uid
                        && active.buff.buff_id == Some(buff_id)
                        && active.buff.uid.is_none()
                })?;
                (index, next_layer, next_duration, requested_added)
            }
            LayerRefreshPlan::Update {
                buff_uid,
                next_layer,
                next_duration,
                requested_added,
            } => {
                let index = self.buffs.iter().position(|active| {
                    active.owner_uid == target_uid && active.buff.uid == Some(buff_uid)
                })?;
                (index, next_layer, next_duration, requested_added)
            }
        };
        let active = &mut self.buffs[index];
        let before = active.buff.clone();
        if active.buff.uid.is_none() {
            active.buff.uid = Some(promoted_uid?);
        }
        active.buff.layer = Some(next_layer);
        active.buff.duration = Some(next_duration);
        let after = active.buff.clone();
        let added =
            requested_added.max(after.layer.unwrap_or_default() - before.layer.unwrap_or_default());
        let added_totals = self.record_added(target_uid, after.buff_id.unwrap_or_default(), added);
        Some(BuffUpdateResult {
            source_uid,
            target_uid,
            before,
            after,
            added_totals,
        })
    }

    pub(in crate::engine::manager::buff) fn commit_fanout(
        &mut self,
        hp: &HpManager,
        carrier_buff_uid: Option<i64>,
        plans: &[PlannedFanout],
    ) -> Vec<BuffApplyResult> {
        plans
            .iter()
            .filter_map(|plan| self.commit_fanout_one(hp, carrier_buff_uid, &plan.spec, plan.uid))
            .collect()
    }

    pub(in crate::engine::manager::buff) fn commit_fanout_one(
        &mut self,
        hp: &HpManager,
        carrier_buff_uid: Option<i64>,
        spec: &FanoutSpec,
        uid: uid_policy::UidAllocationPlan,
    ) -> Option<BuffApplyResult> {
        let kind =
            crate::engine::skill::buff_act::registry::kind(spec.rule.opcode, spec.rule.type_name);
        let effective = kind == Some(BuffActKind::LayerMasterHalo)
            || !self.buffs.iter().any(|active| {
                active.effective
                    && active.owner_uid == spec.route.target_uid
                    && active.buff.buff_id == Some(spec.route.buff_id)
                    && active.buff.from_uid == Some(spec.route.source_uid)
            });
        let grant_values = self.plan_grant_values(&spec.definition, spec.route.source_uid);
        let mut initial_act_info = spec
            .definition
            .initial_planned_act_info(
                spec.source_attack,
                hp.get(spec.route.target_uid).max,
                &grant_values,
            )
            .unwrap_or_default();
        initial_act_info.extend(spec.initial_act_info.iter().cloned());
        let mut child = self.add_one_with_uid(
            hp,
            spec.route,
            &spec.definition,
            spec.args,
            BuffInsertion {
                uid_owner: spec.route.source_uid,
                uid_plan: uid,
                effective,
            },
        )?;
        if let Some(active) = self.buffs.iter_mut().find(|active| {
            active.owner_uid == child.target_uid && active.buff.uid == child.buff.uid
        }) {
            active.fanout_emitter_uid = Some(spec.emitter_uid);
            active.fanout_carrier_uid = carrier_buff_uid;
        }
        if !initial_act_info.is_empty() {
            child.buff.act_info.extend(initial_act_info);
            if let Some(active) = self.buffs.iter_mut().find(|active| {
                active.owner_uid == child.target_uid && active.buff.uid == child.buff.uid
            }) {
                active.buff.act_info = child.buff.act_info.clone();
            }
        }
        if let Some(buff_uid) = child.buff.uid {
            self.commit_grant_values(buff_uid, &grant_values);
            if spec.snapshot_markers {
                child
                    .pre_markers
                    .extend(spec.initial_act_info.iter().filter_map(|info| {
                        Some(BuffActInfoMarkerResult {
                            target_uid: 0,
                            buff_uid,
                            act_id: info.act_id?,
                            params: info.param.clone(),
                            str_param: info.str_param.clone(),
                            team_type: 0,
                        })
                    }));
            }
        }
        let untimed_slave = spec.definition.duration == 0
            && spec.definition.features().iter().any(|feature| {
                feature.arguments_supported && feature.kind == Some(BuffActKind::SlaveHalo)
            });
        let duration = if kind == Some(BuffActKind::MasterHalo) && untimed_slave {
            0
        } else {
            spec.duration
        };
        child.buff.duration = Some(duration);
        if let Some(active) = self.buffs.iter_mut().find(|active| {
            active.owner_uid == child.target_uid && active.buff.uid == child.buff.uid
        }) {
            active.buff.duration = Some(duration);
        }
        if effective {
            child.markers = halo::fanout_markers(self.catalog(), spec.route.buff_id)
                .into_iter()
                .map(|marker| {
                    BuffMarkerResult::new(
                        spec.route.target_uid,
                        marker.effect_type as i32,
                        spec.definition.marker_effect_num(
                            marker.effect_type as i32,
                            child.buff.act_common_params.as_deref(),
                        ),
                        0,
                    )
                })
                .collect();
            child.markers.extend(
                spec.definition
                    .fanout_wire_markers(crate::engine::skill::buff_act::wire::WirePhase::Add)
                    .into_iter()
                    .map(|effect_type| {
                        BuffMarkerResult::new(
                            spec.route.target_uid,
                            effect_type,
                            spec.definition.marker_effect_num(
                                effect_type,
                                child.buff.act_common_params.as_deref(),
                            ),
                            0,
                        )
                    }),
            );
        }
        child.derived_by = Some(spec.rule);
        if child.added_totals.is_some() {
            self.record_acquisition(spec.route.target_uid, spec.route.buff_id);
        }
        Some(child)
    }

    pub(in crate::engine::manager::buff) fn commit_fanout_refreshes(
        &mut self,
        plans: &[PlannedFanoutRefresh],
    ) -> Vec<BuffFanoutResult> {
        let mut groups = Vec::<BuffFanoutResult>::new();
        for plan in plans {
            let Some(refreshed) = self.commit_fanout_refresh_one(plan) else {
                continue;
            };
            if let Some(group) = groups.iter_mut().find(|group| {
                group.rule == plan.spec.rule && group.carrier_buff_uid == plan.carrier_buff_uid
            }) {
                group.refreshed.push(refreshed);
            } else {
                groups.push(BuffFanoutResult {
                    rule: plan.spec.rule,
                    emitter_uid: plan.spec.emitter_uid,
                    carrier_buff_uid: plan.carrier_buff_uid,
                    carrier_buff_id: plan.carrier_buff_id,
                    added: Vec::new(),
                    refreshed: vec![refreshed],
                    allies: Vec::new(),
                });
            }
        }
        groups
    }

    pub(in crate::engine::manager::buff) fn commit_fanout_refresh_one(
        &mut self,
        plan: &PlannedFanoutRefresh,
    ) -> Option<BuffFanoutUpdateResult> {
        if let Some(reservation) = plan.uid_reservation {
            uid_policy::commit(self, plan.spec.route.target_uid, reservation);
        }
        let update = self.update(
            plan.spec.route.target_uid,
            plan.buff_uid,
            Some(plan.spec.args.layer),
            None,
            Some(plan.spec.duration),
        )?;
        if let Some(copy) = self.buffs.iter_mut().find(|active| {
            active.owner_uid == plan.spec.route.target_uid && active.buff.uid == Some(plan.buff_uid)
        }) {
            copy.fanout_carrier_uid = Some(plan.carrier_buff_uid);
        }
        let mut markers = halo::fanout_markers(self.catalog(), plan.spec.route.buff_id)
            .into_iter()
            .map(|marker| {
                BuffMarkerResult::new(
                    plan.spec.route.target_uid,
                    marker.effect_type as i32,
                    plan.spec.definition.marker_effect_num(
                        marker.effect_type as i32,
                        update.after.act_common_params.as_deref(),
                    ),
                    0,
                )
            })
            .collect::<Vec<_>>();
        markers.extend(
            plan.spec
                .definition
                .fanout_wire_markers(crate::engine::skill::buff_act::wire::WirePhase::Refresh)
                .into_iter()
                .map(|effect_type| {
                    BuffMarkerResult::new(
                        plan.spec.route.target_uid,
                        effect_type,
                        plan.spec.definition.marker_effect_num(
                            effect_type,
                            update.after.act_common_params.as_deref(),
                        ),
                        0,
                    )
                }),
        );
        Some(BuffFanoutUpdateResult { update, markers })
    }

    pub(super) fn allocator_for(&mut self, team_type: i32) -> &mut BuffUidAllocator {
        if self.uses_shared_uid_lane() {
            &mut self.attacker
        } else if Side::Defender.is(team_type) {
            &mut self.defender
        } else {
            &mut self.attacker
        }
    }
}
