use super::*;

impl BuffManager {
    pub(super) fn plan_stack_transition(
        &self,
        hp: &HpManager,
        source: &GrantPlan,
        replacement_buff_id: i32,
        inputs: GrantInputs,
    ) -> Result<ReplacePlan, BuffCommandError> {
        let BuffRoute {
            source_uid,
            target_uid,
            buff_id: source_buff_id,
        } = source.route;
        let mut replacement_state;
        let prior_uids = if self.uses_shared_uid_lane()
            && source.transition_progress.is_some()
            && source.action == GrantAction::ReplaceExisting
        {
            source
                .pre_add_uids
                .iter()
                .chain(&source.uid)
                .copied()
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let planner = if prior_uids.is_empty() {
            self
        } else {
            replacement_state = self.clone();
            for uid in &prior_uids {
                uid_policy::commit(&mut replacement_state, target_uid, *uid);
            }
            &replacement_state
        };
        let mut grant = planner.plan_grant_with_source_attack(
            hp,
            GrantRequest {
                source_uid,
                target_uid,
                buff_id: replacement_buff_id,
                input: GrantInput::StackReplacement,
                occurrences: 1,
                child_uid_reservations: 0,
                uid_mode: if prior_uids.is_empty() {
                    GrantUidMode::Configured
                } else {
                    GrantUidMode::RelatedChild
                },
            },
            inputs,
        )?;
        grant.pre_add_uids.splice(0..0, prior_uids);
        let removed_uids = self
            .buffs
            .iter()
            .filter(|active| {
                active.owner_uid == target_uid && active.buff.buff_id == Some(source_buff_id)
            })
            .filter_map(|active| active.buff.uid)
            .collect();
        Ok(ReplacePlan {
            target_uid,
            removed_uids,
            grant,
            expire_removed: false,
        })
    }

    pub(super) fn plan_consume(
        &self,
        consume: BuffConsume,
        coalesced: bool,
        field: ConsumeField,
    ) -> Result<ConsumePlan, BuffCommandError> {
        let selector = consume.selector;
        let selector_valid = match selector {
            BuffSelector::IdOrType(value) => value > 0,
            BuffSelector::ExactId(value) => value > 0,
            BuffSelector::TypeId(value) => value > 0,
            BuffSelector::Uid(value) => value > 0,
        };
        if !selector_valid || consume.amount < 0 {
            return Err(BuffCommandError::InvalidConsume);
        }
        let actions = if coalesced {
            let mut remaining = consume.amount;
            self.buffs
                .iter()
                .filter(|active| {
                    active.owner_uid == consume.target_uid
                        && Self::matches_selector(active, selector)
                })
                .filter_map(|active| {
                    if remaining <= 0 {
                        return None;
                    }
                    let consumed = remaining.min(
                        super::super::count_or_layer_from(&active.buff, active.definition.as_ref())
                            .max(0),
                    );
                    if consumed <= 0 {
                        return None;
                    }
                    remaining -= consumed;
                    Some(Self::resolve_active_consume_action(
                        active,
                        consumed,
                        consume.depleted,
                        field,
                    ))
                })
                .collect()
        } else {
            vec![self.resolve_consume_action(
                consume.target_uid,
                selector,
                consume.amount,
                consume.depleted,
                field,
            )]
        };
        Ok(ConsumePlan {
            target_uid: consume.target_uid,
            actions,
        })
    }

    pub(super) fn plan_replace(
        &self,
        hp: &HpManager,
        replace: BuffReplace,
        inputs: GrantInputs,
    ) -> Result<ReplacePlan, BuffCommandError> {
        let source_ids_or_types = replace
            .sources
            .into_iter()
            .map(|source| match source {
                BuffSelector::IdOrType(source_id_or_type) => Ok(source_id_or_type),
                _ => Err(BuffCommandError::InvalidReplace),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let source_uid = replace.source_uid;
        let target_uid = replace.target_uid;
        let replacement_id_or_type = replace.replacement_id_or_type;
        if target_uid == 0
            || source_ids_or_types.is_empty()
            || source_ids_or_types.iter().any(|source| *source <= 0)
            || replacement_id_or_type <= 0
        {
            return Err(BuffCommandError::InvalidReplace);
        }
        let source_buff_ids = source_ids_or_types
            .iter()
            .filter_map(|source_id_or_type| {
                self.buffs
                    .iter()
                    .find(|active| {
                        active.owner_uid == target_uid
                            && (active.type_id == *source_id_or_type
                                || active.buff.buff_id == Some(*source_id_or_type))
                    })
                    .and_then(|active| active.buff.buff_id)
            })
            .collect::<Vec<_>>();
        if source_buff_ids.is_empty() {
            return Err(BuffCommandError::InvalidReplace);
        }
        let removed_uids = self
            .buffs
            .iter()
            .filter(|active| {
                active.owner_uid == target_uid
                    && active
                        .buff
                        .buff_id
                        .is_some_and(|buff_id| source_buff_ids.contains(&buff_id))
            })
            .filter_map(|active| active.buff.uid)
            .collect::<Vec<_>>();
        let policy = BuffPolicy::configured(self.catalog().game_data(), replacement_id_or_type)
            .map_err(BuffCommandError::InvalidPolicy)?;
        let excluded_uids = self.exclusion_uids(target_uid, &policy);
        let child_uid_reservations = excluded_uids
            .len()
            .try_into()
            .map_err(|_| BuffCommandError::InvalidReplace)?;
        let mut replacement_state = self.clone();
        for buff_uid in &removed_uids {
            replacement_state.delete(target_uid, *buff_uid);
        }
        let mut grant = replacement_state.plan_grant_with_source_attack(
            hp,
            GrantRequest {
                source_uid,
                target_uid,
                buff_id: replacement_id_or_type,
                input: GrantInput::ChildInstance {
                    layer: 0,
                    layer_specified: true,
                },
                occurrences: 1,
                child_uid_reservations,
                uid_mode: GrantUidMode::Configured,
            },
            inputs,
        )?;
        grant.excluded_uids = excluded_uids;
        Ok(ReplacePlan {
            target_uid,
            removed_uids,
            grant,
            expire_removed: false,
        })
    }

    pub(crate) fn is_no_op_exclusion_carrier(&self, target_uid: i64, buff_id: i32) -> bool {
        let game = self.catalog().game_data();
        let Some(definition) = BuffDefinition::configured(game, buff_id) else {
            return false;
        };
        if !definition.is_pure_exclusion_carrier() {
            return false;
        }
        let Ok(policy) = BuffPolicy::configured(game, buff_id) else {
            return false;
        };
        self.exclusion_uids(target_uid, &policy).is_empty()
    }

    pub(super) fn exclusion_uids(&self, target_uid: i64, policy: &BuffPolicy) -> Vec<i64> {
        let mut uids = policy
            .exclusions
            .remove_on_grant
            .iter()
            .flat_map(|excluded_id| {
                self.buffs.iter().filter_map(|active| {
                    (active.owner_uid == target_uid && active.type_id == *excluded_id)
                        .then_some(active.buff.uid.unwrap_or_default())
                })
            })
            .chain(self.buffs.iter().filter_map(|active| {
                (active.owner_uid == target_uid
                    && active.definition.as_ref().is_some_and(|resident| {
                        !resident.cannot_remove
                            && policy
                                .exclusions
                                .remove_statuses_on_grant
                                .contains(&resident.status_id)
                    }))
                .then_some(active.buff.uid.unwrap_or_default())
            }))
            .collect::<Vec<_>>();
        uids.sort_unstable();
        uids.dedup();
        uids
    }

    pub(super) fn plan_remove(
        &self,
        remove: BuffRemove,
        config_effect: i32,
        duration_expired: bool,
        snapshot: RemoveSnapshot,
    ) -> Result<RemovePlan, BuffCommandError> {
        let valid = match remove.selector {
            BuffRemoveSelector::Uid(buff_uid) => buff_uid > 0,
            BuffRemoveSelector::ExactId(buff_id) => buff_id > 0,
            BuffRemoveSelector::IdOrType(id) => id > 0,
        };
        if !valid {
            return Err(BuffCommandError::InvalidRemove);
        }
        let buff_uids = self
            .buffs
            .iter()
            .filter(|active| {
                active.owner_uid == remove.target_uid
                    && match remove.selector {
                        BuffRemoveSelector::Uid(buff_uid) => active.buff.uid == Some(buff_uid),
                        BuffRemoveSelector::ExactId(buff_id) => {
                            active.buff.buff_id == Some(buff_id)
                        }
                        BuffRemoveSelector::IdOrType(id) => {
                            active.buff.buff_id == Some(id) || active.type_id == id
                        }
                    }
            })
            .filter_map(|active| active.buff.uid)
            .collect();
        Ok(RemovePlan {
            target_uid: remove.target_uid,
            buff_uids,
            config_effect,
            duration_expired,
            snapshot,
        })
    }

    pub(super) fn plan_dispel(&self, dispel: BuffDispel) -> Result<RemovePlan, BuffCommandError> {
        if dispel.target_uid == 0
            || dispel.count < 0
            || dispel.statuses.is_empty()
            || dispel.statuses.contains(&super::super::BuffStatus::Unknown)
        {
            return Err(BuffCommandError::InvalidRemove);
        }
        let limit = if dispel.count == 0 {
            usize::MAX
        } else {
            dispel.count as usize
        };
        let mut candidates: Vec<_> = self
            .buffs
            .iter()
            .filter_map(|active| {
                let definition = active.definition.as_ref()?;
                if active.owner_uid != dispel.target_uid
                    || definition.cannot_remove
                    || dispel
                        .excluded_ids_or_types
                        .iter()
                        .any(|id| active.buff.buff_id == Some(*id) || active.type_id == *id)
                {
                    return None;
                }
                let status_index = dispel
                    .statuses
                    .iter()
                    .position(|status| *status == definition.status)?;
                Some((status_index, active.type_id, active.buff.uid?))
            })
            .collect();
        if dispel.order == DispelOrder::ConfiguredStatus {
            candidates.sort_by_key(|(status_index, _, _)| *status_index);
        }
        let buff_uids = if limit == usize::MAX {
            candidates.into_iter().map(|(_, _, uid)| uid).collect()
        } else {
            let mut selected_types = Vec::with_capacity(limit);
            candidates
                .into_iter()
                .filter_map(|(_, type_id, uid)| {
                    if selected_types.contains(&type_id) {
                        Some(uid)
                    } else if selected_types.len() < limit {
                        selected_types.push(type_id);
                        Some(uid)
                    } else {
                        None
                    }
                })
                .collect()
        };
        Ok(RemovePlan {
            target_uid: dispel.target_uid,
            buff_uids,
            config_effect: dispel.origin.key.opcode,
            duration_expired: false,
            snapshot: RemoveSnapshot::Preserve,
        })
    }

    pub(in crate::engine::manager::buff) fn resolve_consume_action(
        &self,
        target_uid: i64,
        selector: BuffSelector,
        amount: i32,
        depleted: DepletedBuff,
        field: ConsumeField,
    ) -> ConsumeAction {
        let Some(active) = self.buffs.iter().find(|active| {
            active.owner_uid == target_uid && Self::matches_selector(active, selector)
        }) else {
            return ConsumeAction::Noop;
        };
        Self::resolve_active_consume_action(active, amount, depleted, field)
    }

    pub(super) fn matches_selector(
        active: &super::super::ActiveBuff,
        selector: BuffSelector,
    ) -> bool {
        match selector {
            BuffSelector::IdOrType(value) => {
                active.type_id == value || active.buff.buff_id == Some(value)
            }
            BuffSelector::ExactId(value) => active.buff.buff_id == Some(value),
            BuffSelector::TypeId(value) => active.type_id == value,
            BuffSelector::Uid(value) => active.buff.uid == Some(value),
        }
    }

    pub(in crate::engine::manager::buff) fn resolve_active_consume_action(
        active: &super::super::ActiveBuff,
        amount: i32,
        depleted: DepletedBuff,
        field: ConsumeField,
    ) -> ConsumeAction {
        if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Buff) {
            eprintln!(
                "buff consume owner={} buff={:?} uid={:?} count={:?} layer={:?} amount={} field={:?} depleted={:?}",
                active.owner_uid,
                active.buff.buff_id,
                active.buff.uid,
                active.buff.count,
                active.buff.layer,
                amount,
                field,
                depleted,
            );
        }
        if amount == 0 {
            return ConsumeAction::Update {
                buff_uid: active.buff.uid.unwrap_or_default(),
                layer: active.buff.layer,
                count: active.buff.count,
            };
        }
        let uses_stack_layer = active
            .definition
            .as_ref()
            .is_some_and(BuffDefinition::uses_stack_layer);
        let uses_typed_count = active
            .definition
            .as_ref()
            .is_some_and(BuffDefinition::uses_typed_count);
        let mut layer = None;
        let mut count = None;
        let consume_count = field == ConsumeField::Count
            || (!uses_stack_layer && active.buff.count.unwrap_or_default() > 0);
        let next_amount = if !consume_count {
            let next = active
                .buff
                .layer
                .unwrap_or_default()
                .saturating_sub(amount.max(0))
                .max(0);
            layer = Some(next);
            next
        } else {
            let next = active
                .buff
                .count
                .unwrap_or_default()
                .saturating_sub(amount.max(0));
            count = Some(next);
            next
        };
        let buff_uid = active.buff.uid.unwrap_or_default();
        if next_amount <= 0
            && matches!(
                depleted,
                DepletedBuff::Remove | DepletedBuff::RemoveWithZeroLayer
            )
            && (consume_count
                || uses_stack_layer
                || uses_typed_count
                || (active
                    .definition
                    .as_ref()
                    .is_some_and(|definition| !definition.has_effect_count())
                    && active.buff.count.unwrap_or_default() <= 0
                    && active.buff.layer.unwrap_or_default() <= 0))
        {
            ConsumeAction::Remove {
                buff_uid,
                layer: if matches!(depleted, DepletedBuff::RemoveWithZeroLayer) {
                    layer
                } else {
                    layer.filter(|_| {
                        active.definition.as_ref().is_some_and(|definition| {
                            definition.clears_layer_on_depletion(active.buff.layer)
                        })
                    })
                },
                count,
            }
        } else {
            ConsumeAction::Update {
                buff_uid,
                layer,
                count,
            }
        }
    }
}
