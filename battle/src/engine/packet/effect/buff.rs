use super::*;
use crate::engine::skill::rule::RuleDomain;

impl EffectPacket {
    pub fn buff_add(change: &BuffApplyResult) -> Vec<ActEffect> {
        let mut effects = Self::buff_add_direct(change);
        for fanout in &change.fanout {
            effects.extend(Self::buff_add(fanout));
        }
        effects
    }

    #[cfg(test)]
    pub fn buff_changes(
        change: &crate::engine::manager::buff::BuffReplaceResult,
    ) -> Vec<ActEffect> {
        if let Some(rejected) = &change.rejected {
            return std::iter::once(Self::buff_reject(rejected, 1))
                .chain(change.removed.iter().flat_map(Self::buff_delete_effects))
                .chain(change.refreshed.iter().map(Self::buff_update))
                .collect();
        }
        let mut effects: Vec<_> = change
            .removed
            .iter()
            .flat_map(Self::buff_delete_effects)
            .collect();
        if let Some(added) = &change.added {
            effects.extend(Self::buff_add(added));
        }
        for refreshed in &change.refreshed {
            if crate::engine::manager::buff::emits_existing_layer_on_refresh(
                refreshed.after.buff_id.unwrap_or_default(),
            ) && refreshed.before.uid == refreshed.after.uid
                && refreshed.before.layer.unwrap_or_default() > 0
            {
                effects.push(Self::buff_update(&BuffUpdateResult {
                    source_uid: refreshed.source_uid,
                    target_uid: refreshed.target_uid,
                    before: refreshed.before.clone(),
                    after: refreshed.before.clone(),
                    added_totals: None,
                }));
            }
            effects.push(Self::buff_update(refreshed));
            if refresh_increases_effect_value(refreshed) {
                effects.extend(
                    marker::refresh_markers(refreshed.after.buff_id.unwrap_or_default())
                        .into_iter()
                        .map(|marker| {
                            Self::buff_marker(&BuffMarkerResult::new(
                                refreshed.target_uid,
                                marker.effect_type,
                                0,
                                0,
                            ))
                        }),
                );
            }
        }
        effects
    }

    pub fn recorded_buff_changes(
        changes: &crate::engine::manager::buff::BuffChanges,
    ) -> Vec<ActEffect> {
        if !changes.is_wire_visible() {
            return Vec::new();
        }
        let reject = |rejected: &BuffRejectResult| {
            let config_effect = match changes.origin.domain {
                RuleDomain::Behavior if rejected.reason != BuffRejection::Resisted => {
                    changes.origin.key.opcode
                }
                _ if matches!(rejected.reason, BuffRejection::Immunity { .. }) => 0,
                _ => 1,
            };
            Self::buff_reject(rejected, config_effect)
        };
        if !changes.lifecycle_transitions.is_empty() {
            return changes
                .lifecycle_transitions
                .iter()
                .flat_map(|transition| match transition {
                    crate::engine::manager::buff::BuffLifecycleTransition::Removed(removed) => {
                        let mut effects = Self::buff_delete_effects(removed);
                        if let Some(shield) = changes
                            .shield_removed
                            .iter()
                            .find(|shield| shield.buff_uid == removed.buff.uid.unwrap_or_default())
                        {
                            effects.push(Self::shield_delete(shield.target_uid, shield.value));
                        }
                        effects
                    }
                    crate::engine::manager::buff::BuffLifecycleTransition::Refreshed(refreshed) => {
                        vec![Self::buff_update(refreshed)]
                    }
                    crate::engine::manager::buff::BuffLifecycleTransition::Rejected(rejected) => {
                        vec![reject(rejected)]
                    }
                })
                .collect();
        }
        let change = &changes.change;
        if let Some(rejected) = &change.rejected {
            return std::iter::once(reject(rejected))
                .chain(change.removed.iter().flat_map(Self::buff_delete_effects))
                .chain(change.refreshed.iter().map(Self::buff_update))
                .collect();
        }
        use crate::engine::manager::buff::BuffPublishPart;
        let part = changes.publish_part;
        let leads = matches!(part, BuffPublishPart::Whole | BuffPublishPart::Lead);
        let removes = matches!(part, BuffPublishPart::Whole | BuffPublishPart::Removal);
        let adds = matches!(part, BuffPublishPart::Whole | BuffPublishPart::Addition);
        let mut effects = Vec::new();
        if leads
            && changes.pre_add_markers_before_remove
            && let Some(added) = &change.added
        {
            effects.extend(Self::buff_add_pre_markers(added));
        }
        let push_removed = |effects: &mut Vec<ActEffect>, removed: &BuffRemoveResult| {
            if let Some(reason) = Self::buff_delete_reason(removed) {
                effects.push(reason);
            }
            let shield = changes
                .shield_removed
                .iter()
                .find(|shield| shield.buff_uid == removed.buff.uid.unwrap_or_default());
            if change.added.is_some()
                && let Some(shield) = shield
            {
                effects.push(Self::shield_delete(shield.target_uid, shield.value));
            }
            effects.push(Self::buff_delete(removed));
            if change.added.is_none()
                && let Some(shield) = shield
            {
                effects.push(Self::shield_delete(shield.target_uid, shield.value));
            }
        };
        if removes && adds && !changes.stack_trim_order.is_empty() {
            let mut emitted_removed = vec![false; change.removed.len()];
            let mut emitted_refreshed = vec![false; changes.pre_add_refreshes];
            for &entry in &changes.stack_trim_order {
                match entry {
                    crate::engine::manager::buff::BuffTrimEntry::Removed(index) => {
                        if let Some(removed) = change.removed.get(index) {
                            emitted_removed[index] = true;
                            push_removed(&mut effects, removed);
                        }
                    }
                    crate::engine::manager::buff::BuffTrimEntry::Refreshed(index) => {
                        if index < changes.pre_add_refreshes {
                            emitted_refreshed[index] = true;
                            effects
                                .extend(Self::recorded_buff_refreshes(changes, index..index + 1));
                        }
                    }
                }
            }
            for (index, removed) in change.removed.iter().enumerate() {
                if !emitted_removed[index] {
                    push_removed(&mut effects, removed);
                }
            }
            for (index, emitted) in emitted_refreshed.iter().enumerate() {
                if !emitted {
                    effects.extend(Self::recorded_buff_refreshes(changes, index..index + 1));
                }
            }
        } else {
            for removed in change.removed.iter().filter(|_| removes) {
                push_removed(&mut effects, removed);
            }
            if !adds {
                return effects;
            }
            effects.extend(Self::recorded_buff_refreshes(
                changes,
                0..changes.pre_add_refreshes,
            ));
        }
        if let Some(added) = &change.added {
            effects.extend(if changes.pre_add_markers_before_remove {
                Self::buff_add_body(added)
            } else {
                Self::buff_add(added)
            });
        }
        effects.extend(
            changes
                .refresh_initial_state_markers
                .iter()
                .map(Self::buff_act_info_marker),
        );
        effects.extend(Self::recorded_buff_refreshes(
            changes,
            changes.pre_add_refreshes..change.refreshed.len(),
        ));
        if let Some(receipt) = changes.decryption_key {
            effects.push(Self::buff_marker(&BuffMarkerResult::new(
                receipt.target_uid(),
                EffectType::Getsecretkey as i32,
                0,
                0,
            )));
        }
        effects
    }

    fn recorded_buff_refreshes(
        changes: &crate::engine::manager::buff::BuffChanges,
        range: std::ops::Range<usize>,
    ) -> Vec<ActEffect> {
        let mut effects = Vec::new();
        for index in range {
            let refreshed = &changes.change.refreshed[index];
            let snapshot_markers = changes
                .state_snapshot_wire
                .iter()
                .filter(|wire| wire.refresh_index == index)
                .collect::<Vec<_>>();
            if !snapshot_markers.is_empty() {
                effects.extend(snapshot_markers.into_iter().map(|wire| {
                    Self::buff_snapshot_marker(
                        refreshed.target_uid,
                        wire.effect_type,
                        wire.effect_num,
                        wire.config_effect,
                        refreshed.after.clone(),
                        wire.reserve_str.clone(),
                    )
                }));
                continue;
            }
            let wire = changes.refresh_wire.get(index);
            if wire.is_some_and(|wire| wire.echo_before) {
                let mut echoed = refreshed.before.clone();
                echoed.duration = refreshed.after.duration;
                effects.push(Self::buff_update(&BuffUpdateResult {
                    source_uid: refreshed.source_uid,
                    target_uid: refreshed.target_uid,
                    before: echoed.clone(),
                    after: echoed,
                    added_totals: None,
                }));
            }
            effects.push(Self::buff_update(refreshed));
            if let Some(wire) = wire {
                effects.extend(wire.markers.iter().map(Self::buff_marker));
            }
        }
        effects
    }

    pub fn buff_add_direct(change: &BuffApplyResult) -> Vec<ActEffect> {
        let mut effects = Self::buff_add_pre_markers(change);
        effects.extend(Self::buff_add_body(change));
        effects
    }

    pub fn buff_add_pre_markers(change: &BuffApplyResult) -> Vec<ActEffect> {
        change
            .pre_markers
            .iter()
            .map(Self::buff_act_info_marker)
            .collect()
    }

    fn buff_act_info_marker(marker: &BuffActInfoMarkerResult) -> ActEffect {
        Self::buff_act_info(
            marker.target_uid,
            marker.buff_uid,
            marker.act_id,
            marker.params.clone(),
            marker.str_param.clone().unwrap_or_default(),
            marker.team_type,
        )
    }

    pub fn buff_add_body(change: &BuffApplyResult) -> Vec<ActEffect> {
        let mut effects = change
            .pre_effects
            .iter()
            .map(|effect| ActEffect {
                target_id: Some(effect.target_uid),
                effect_type: Some(effect.effect_type),
                effect_num: Some(effect.effect_num),
                effect_num1: Some(effect.effect_num1),
                config_effect: Some(0),
                ..Default::default()
            })
            .collect::<Vec<_>>();

        effects.push(ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(if change.effective {
                EffectType::Buffadd as i32
            } else {
                EffectType::Buffaddnoeffect as i32
            }),
            effect_num: Some(if change.effective {
                change.buff.buff_id.unwrap_or_default()
            } else {
                0
            }),
            buff: Some(change.buff.clone()),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        });

        effects.extend(change.markers.iter().map(Self::buff_marker));
        effects
    }

    pub fn buff_update(change: &BuffUpdateResult) -> ActEffect {
        ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(EffectType::Buffupdate as i32),
            effect_num: Some(0),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            buff: Some(change.after.clone()),
            ..Default::default()
        }
    }

    fn buff_reject(change: &BuffRejectResult, config_effect: i32) -> ActEffect {
        let (effect, act_id) = match change.reason {
            BuffRejection::Blocked(_) => (EffectType::Buffreject, 0),
            BuffRejection::Immunity { act, .. } | BuffRejection::TimedImmunity { act, .. } => {
                (EffectType::Immunity, act.opcode)
            }
            BuffRejection::Resisted => (EffectType::Resistances, 0),
        };
        ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(effect as i32),
            effect_num: Some(change.blocker_buff_id()),
            buff: Some(change.buff.clone()),
            config_effect: Some(config_effect),
            buff_act_id: Some(act_id),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn buff_delete(change: &BuffRemoveResult) -> ActEffect {
        ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(if change.effective {
                EffectType::Buffdel as i32
            } else {
                EffectType::Buffdelnoeffect as i32
            }),
            effect_num: Some(0),
            config_effect: Some(change.config_effect),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            buff: Some(change.buff.clone()),
            ..Default::default()
        }
    }

    fn buff_delete_effects(change: &BuffRemoveResult) -> Vec<ActEffect> {
        Self::buff_delete_reason(change)
            .into_iter()
            .chain(std::iter::once(Self::buff_delete(change)))
            .collect()
    }

    fn buff_delete_reason(change: &BuffRemoveResult) -> Option<ActEffect> {
        Some(ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(EffectType::Buffdelreason as i32),
            effect_num: Some(change.delete_reason? as i32),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: change.buff.uid,
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        })
    }

    pub fn buff_marker(change: &BuffMarkerResult) -> ActEffect {
        ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(change.effect_type),
            effect_num: Some(change.effect_num),
            config_effect: Some(0),
            buff_act_id: Some(change.buff_act_id),
            reserve_id: Some(0),
            team_type: Some(change.team_type),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn buff_act_trigger(
        change: crate::engine::manager::buff::BuffActTriggerResult,
    ) -> ActEffect {
        ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(EffectType::Trigger as i32),
            effect_num: Some(change.buff_id),
            config_effect: Some(-1),
            buff_act_id: Some(change.buff_act_id),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn buff_snapshot_marker(
        target_uid: i64,
        effect_type: i32,
        effect_num: i32,
        config_effect: i32,
        buff: BuffInfo,
        reserve_str: Option<String>,
    ) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(effect_type),

            effect_num: Some(effect_num),
            config_effect: Some(config_effect),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            buff: Some(buff),
            reserve_str,
            ..Default::default()
        }
    }
}
