use super::super::{
    BuffDefinition, BuffFanoutResult, BuffRemoveResult, BuffUpdateResult, count_or_layer,
};
use super::*;

mod immunity;

#[derive(Debug, Clone, PartialEq)]
pub struct BuffChanges {
    pub origin: CommandOrigin,
    depletion: Option<BuffDepletion>,
    pub(crate) burn_application: Option<BurnApplication>,
    pub change: BuffReplaceResult,
    pub lifecycle_transitions: Vec<BuffLifecycleTransition>,
    causing_immunity_charge: Option<BuffLifecycleTransition>,
    pub pre_add_refreshes: usize,
    pub stack_trim_order: Vec<super::super::BuffTrimEntry>,
    pub fanout: Vec<BuffFanoutResult>,
    pub pre_add_markers_before_remove: bool,
    pub refresh_wire: Vec<BuffRefreshWire>,
    pub state_snapshot_wire: Vec<BuffStateSnapshotWire>,
    pub refresh_initial_state_markers: Vec<BuffActInfoMarkerResult>,
    pub shield_removed: Vec<BuffShieldRemoveResult>,
    pub act_info_markers: Vec<BuffActInfoMarkerResult>,
    pub publish_part: BuffPublishPart,
    pub replaced_uids: Vec<i64>,
    pub leading_pre_markers: bool,
    pub decryption_key: Option<DecryptionKeyReceipt>,
    wire_visible: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BuffPublishPart {
    #[default]
    Whole,
    Lead,
    Removal,
    Addition,
}

pub struct BuffReplacementParts {
    pub lead: BuffChanges,
    pub removal: BuffChanges,
    pub addition: BuffChanges,
    pub removed_buff_uids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BuffLifecycleTransition {
    Removed(BuffRemoveResult),
    Refreshed(BuffUpdateResult),
    Rejected(crate::engine::manager::buff::BuffRejectResult),
}

impl BuffLifecycleTransition {
    fn change(&self) -> BuffReplaceResult {
        match self {
            Self::Removed(removed) => BuffReplaceResult {
                removed: vec![removed.clone()],
                ..Default::default()
            },
            Self::Refreshed(refreshed) => BuffReplaceResult {
                refreshed: vec![refreshed.clone()],
                ..Default::default()
            },
            Self::Rejected(rejected) => BuffReplaceResult {
                rejected: Some(rejected.clone()),
                ..Default::default()
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuffRefreshWire {
    pub echo_before: bool,
    pub markers: Vec<BuffMarkerResult>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuffStateSnapshotWire {
    pub refresh_index: usize,
    pub effect_type: i32,
    pub effect_num: i32,
    pub config_effect: i32,
    pub reserve_str: Option<String>,
}

impl BuffChanges {
    pub(super) fn new(
        catalog: crate::catalog::BattleCatalog,
        origin: CommandOrigin,
        change: BuffReplaceResult,
    ) -> Self {
        Self::with_refresh_echo(catalog, origin, change, true)
    }

    pub(super) fn set_amount(
        catalog: crate::catalog::BattleCatalog,
        origin: CommandOrigin,
        change: BuffReplaceResult,
    ) -> Self {
        // Setting the amount of an existing instance is not a reapplication, so no refresh markers follow it.
        let mut changes = Self::without_refresh_echo(catalog, origin, change);
        changes
            .refresh_wire
            .iter_mut()
            .for_each(|wire| wire.markers.clear());
        changes
    }

    pub(super) fn without_refresh_echo(
        catalog: crate::catalog::BattleCatalog,
        origin: CommandOrigin,
        change: BuffReplaceResult,
    ) -> Self {
        Self::with_refresh_echo(catalog, origin, change, false)
    }

    fn with_refresh_echo(
        catalog: crate::catalog::BattleCatalog,
        origin: CommandOrigin,
        mut change: BuffReplaceResult,
        echo_existing_layer: bool,
    ) -> Self {
        let has_add = change.added.is_some();
        let pre_add_markers_before_remove = !change.removed.is_empty()
            && change
                .added
                .as_ref()
                .is_some_and(|added| !added.pre_markers.is_empty());
        let refresh_wire = change
            .refreshed
            .iter()
            .map(|refresh| {
                let definition = BuffDefinition::configured(
                    catalog.game_data(),
                    refresh.after.buff_id.unwrap_or_default(),
                );
                let markers = if !has_add
                    && (refresh_increases_effect_value(refresh)
                        || (refresh.before.layer == refresh.after.layer
                            && refresh.before.layer.unwrap_or_default() > 0
                            && definition.as_ref().is_some_and(|definition| {
                                definition.emits_existing_layer_on_refresh()
                            }))
                        || definition
                            .as_ref()
                            .is_some_and(BuffDefinition::refreshes_unchanged))
                {
                    definition
                        .as_ref()
                        .map(|definition| {
                            let transaction_event = (count_or_layer(&refresh.before)
                                != count_or_layer(&refresh.after))
                            .then_some(crate::engine::event::kind::EventKind::BuffChanged);
                            definition
                                .command_refresh_wire_markers(transaction_event)
                                .into_iter()
                                .map(|effect_type| {
                                    BuffMarkerResult::new(
                                        refresh.target_uid,
                                        effect_type,
                                        definition.marker_effect_num(
                                            effect_type,
                                            refresh.after.act_common_params.as_deref(),
                                        ),
                                        0,
                                    )
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                BuffRefreshWire {
                    echo_before: echo_existing_layer
                        && definition
                            .as_ref()
                            .is_some_and(BuffDefinition::emits_existing_layer_on_refresh)
                        && refresh.before.uid == refresh.after.uid
                        && refresh.before.layer.unwrap_or_default() > 0,
                    markers,
                }
            })
            .collect();
        let mut fanout = std::mem::take(&mut change.fanout);
        fanout.extend(
            change
                .added
                .as_mut()
                .map(|added| {
                    let emitter_uid = added.target_uid;
                    let carrier_buff_uid = added.buff.uid.unwrap_or_default();
                    let carrier_buff_id = added.buff.buff_id.unwrap_or_default();
                    let mut groups = Vec::<BuffFanoutResult>::new();
                    let mut inline_children = Vec::new();
                    for child in std::mem::take(&mut added.fanout) {
                        let Some(rule) = child.derived_by else {
                            inline_children.push(child);
                            continue;
                        };
                        if let Some(group) = groups.iter_mut().find(|group| group.rule == rule) {
                            group.added.push(child);
                        } else {
                            groups.push(BuffFanoutResult {
                                rule,
                                emitter_uid,
                                carrier_buff_uid,
                                carrier_buff_id,
                                added: vec![child],
                                refreshed: Vec::new(),
                                allies: Vec::new(),
                            });
                        }
                    }
                    added.fanout = inline_children;
                    groups
                })
                .unwrap_or_default(),
        );
        Self {
            origin,
            burn_application: None,
            change,
            lifecycle_transitions: Vec::new(),
            causing_immunity_charge: None,
            pre_add_refreshes: 0,
            stack_trim_order: Vec::new(),
            depletion: None,
            fanout,
            pre_add_markers_before_remove,
            refresh_wire,
            state_snapshot_wire: Vec::new(),
            refresh_initial_state_markers: Vec::new(),
            shield_removed: Vec::new(),
            act_info_markers: Vec::new(),
            publish_part: BuffPublishPart::Whole,
            replaced_uids: Vec::new(),
            leading_pre_markers: false,
            decryption_key: None,
            wire_visible: true,
        }
    }

    pub fn replacement_parts(&self) -> Option<BuffReplacementParts> {
        let added = self.change.added.as_ref()?;
        let replacing = !self.change.removed.is_empty()
            && self.change.removed.iter().all(|removed| {
                removed.target_uid == added.target_uid
                    && removed
                        .buff
                        .uid
                        .is_some_and(|uid| self.replaced_uids.contains(&uid))
            });
        if !self.wire_visible
            || self.change.rejected.is_some()
            || !self.lifecycle_transitions.is_empty()
            || !(replacing || self.leading_pre_markers && self.change.removed.is_empty())
        {
            return None;
        }
        let leads_pre_markers = !added.pre_markers.is_empty();
        let part = |publish_part| {
            let mut part = self.clone();
            part.publish_part = publish_part;
            part.pre_add_markers_before_remove = leads_pre_markers;
            part
        };
        Some(BuffReplacementParts {
            lead: part(BuffPublishPart::Lead),
            removal: part(BuffPublishPart::Removal),
            addition: part(BuffPublishPart::Addition),
            removed_buff_uids: self
                .change
                .removed
                .iter()
                .filter_map(|removed| removed.buff.uid)
                .collect(),
        })
    }

    pub(super) fn with_lifecycle_transitions(
        mut self,
        transitions: Vec<BuffLifecycleTransition>,
    ) -> Self {
        self.lifecycle_transitions = transitions;
        self
    }

    pub(super) fn with_depletion(mut self, depletion: Option<BuffDepletion>) -> Self {
        self.depletion = depletion;
        self
    }

    pub(super) fn with_pre_add_refreshes(mut self, count: usize) -> Self {
        self.pre_add_refreshes = count.min(self.change.refreshed.len());
        self
    }

    pub(super) fn with_stack_trim_order(mut self, removed_count: usize) -> Self {
        let removed_count = removed_count.min(self.change.removed.len());
        let refreshed_count = self.pre_add_refreshes.min(self.change.refreshed.len());
        if removed_count == 0 && refreshed_count == 0 {
            return self;
        }
        let mut entries: Vec<(usize, super::super::BuffTrimEntry)> = self.change.removed
            [..removed_count]
            .iter()
            .enumerate()
            .map(|(index, removed)| {
                (
                    super::super::result::java_long_hashmap_bucket(
                        removed.buff.uid.unwrap_or_default(),
                    ),
                    super::super::BuffTrimEntry::Removed(index),
                )
            })
            .chain(
                self.change.refreshed[..refreshed_count]
                    .iter()
                    .enumerate()
                    .map(|(index, update)| {
                        (
                            super::super::result::java_long_hashmap_bucket(
                                update.after.uid.unwrap_or_default(),
                            ),
                            super::super::BuffTrimEntry::Refreshed(index),
                        )
                    }),
            )
            .collect();
        entries.sort_by_key(|(bucket, _)| *bucket);
        self.stack_trim_order = entries.into_iter().map(|(_, entry)| entry).collect();
        self
    }

    pub(super) fn internal(mut self) -> Self {
        self.wire_visible = false;
        self
    }

    pub(super) fn with_act_info_marker(mut self, marker: BuffActInfoMarkerResult) -> Self {
        self.act_info_markers.push(marker);
        self
    }

    pub(super) fn with_refresh_initial_state_markers(
        mut self,
        markers: Vec<BuffActInfoMarkerResult>,
    ) -> Self {
        self.refresh_initial_state_markers = markers;
        self
    }

    pub fn is_wire_visible(&self) -> bool {
        self.wire_visible
    }

    pub(super) fn with_state_snapshot_wire(self, catalog: crate::catalog::BattleCatalog) -> Self {
        self.with_attributed_state_snapshot_wire(catalog, 0)
    }

    pub(super) fn with_attributed_state_snapshot_wire(
        mut self,
        catalog: crate::catalog::BattleCatalog,
        config_effect: i32,
    ) -> Self {
        let origin = self.origin;
        self.state_snapshot_wire = self
            .change
            .refreshed
            .iter()
            .enumerate()
            .flat_map(|(refresh_index, refresh)| {
                BuffDefinition::configured(
                    catalog.game_data(),
                    refresh.after.buff_id.unwrap_or_default(),
                )
                .into_iter()
                .flat_map(move |definition| {
                    let wire_markers = if origin.domain
                        == crate::engine::skill::rule::RuleDomain::BuffAct
                    {
                        definition.state_snapshot_wire_for_buff_act(
                            origin.key,
                            refresh.after.act_common_params.as_deref(),
                        )
                    } else {
                        definition.state_snapshot_wire(refresh.after.act_common_params.as_deref())
                    };
                    wire_markers
                        .into_iter()
                        .map(move |(effect_type, reserve_str)| BuffStateSnapshotWire {
                            refresh_index,
                            effect_type,
                            effect_num: definition.state_snapshot_effect_num(
                                effect_type,
                                refresh.before.act_common_params.as_deref(),
                                refresh.after.act_common_params.as_deref(),
                            ),
                            config_effect,
                            reserve_str,
                        })
                })
            })
            .collect();
        self
    }

    pub fn events(&self) -> Vec<BattleEvent> {
        if !self.wire_visible {
            return Vec::new();
        }
        let mut events = if self.lifecycle_transitions.is_empty() {
            self.change.events(self.pre_add_refreshes, self.depletion)
        } else {
            self.lifecycle_transitions
                .iter()
                .chain(&self.causing_immunity_charge)
                .flat_map(|transition| transition.change().events(0, self.depletion))
                .collect()
        };
        for fanout in &self.fanout {
            for ally in &fanout.allies {
                for change in [
                    BuffReplaceResult {
                        removed: ally.replaced.clone(),
                        ..Default::default()
                    },
                    BuffReplaceResult {
                        removed: ally.trimmed.clone(),
                        refreshed: ally.trim_refreshed.clone(),
                        ..Default::default()
                    },
                    BuffReplaceResult {
                        added: ally.added.clone(),
                        ..Default::default()
                    },
                    BuffReplaceResult {
                        refreshed: ally
                            .refreshed
                            .iter()
                            .map(|refreshed| refreshed.update.clone())
                            .collect(),
                        ..Default::default()
                    },
                ] {
                    events.extend(change.events(0, None));
                }
            }
            for added in &fanout.added {
                events.extend(
                    BuffReplaceResult {
                        added: Some(added.clone()),
                        ..Default::default()
                    }
                    .events(0, None),
                );
            }
            for refreshed in &fanout.refreshed {
                events.extend(
                    BuffReplaceResult {
                        refreshed: vec![refreshed.update.clone()],
                        ..Default::default()
                    }
                    .events(0, None),
                );
            }
        }
        if let Some(replaced_buff_id) = self
            .change
            .removed
            .iter()
            .find(|removed| {
                removed
                    .buff
                    .uid
                    .is_some_and(|uid| self.replaced_uids.contains(&uid))
                    && self
                        .change
                        .added
                        .as_ref()
                        .is_some_and(|added| removed.buff.from_uid == Some(added.source_uid))
            })
            .and_then(|removed| removed.buff.buff_id)
            && let Some(added_uid) = self.change.added.as_ref().and_then(|added| added.buff.uid)
        {
            for event in &mut events {
                if let BattleEvent::BuffAdded(change) = event
                    && change.buff_uid == added_uid
                {
                    change.replaced_buff_id = Some(replaced_buff_id);
                }
            }
        }
        events
    }
}

fn refresh_increases_effect_value(change: &BuffUpdateResult) -> bool {
    change.before.buff_id != change.after.buff_id
        || change.after.layer.unwrap_or_default() > change.before.layer.unwrap_or_default()
        || change.before.act_common_params != change.after.act_common_params
        || change.before.act_info != change.after.act_info
}
