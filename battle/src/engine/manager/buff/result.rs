use sonettobuf::BuffInfo;

use crate::engine::{
    event::payload::{
        BattleEvent, BuffAddedTotals, BuffChangeEvent, BuffDepletion, BuffExpiry,
        BuffRejectedEvent, BuffStateChangeEvent,
    },
    skill::rule::DefinitionKey,
};

#[derive(Debug, Clone, PartialEq)]
pub struct BuffApplyResult {
    pub source_uid: i64,
    pub target_uid: i64,
    pub effective: bool,
    pub(crate) added_totals: Option<BuffAddedTotals>,
    pub buff: BuffInfo,
    pub pre_markers: Vec<BuffActInfoMarkerResult>,
    pub pre_effects: Vec<BuffWireEffectResult>,
    pub markers: Vec<BuffMarkerResult>,
    pub fanout: Vec<BuffApplyResult>,
    pub derived_by: Option<DefinitionKey>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuffWireEffectResult {
    pub target_uid: i64,
    pub effect_type: i32,
    pub effect_num: i32,
    pub effect_num1: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuffSyncResult {
    pub target_uid: i64,
    pub buff: BuffInfo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuffFanoutResult {
    pub rule: DefinitionKey,
    pub emitter_uid: i64,
    pub carrier_buff_uid: i64,
    pub carrier_buff_id: i32,
    pub added: Vec<BuffApplyResult>,
    pub refreshed: Vec<BuffFanoutUpdateResult>,
    pub allies: Vec<LayerHaloAllyResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffTrimEntry {
    Removed(usize),
    Refreshed(usize),
}

pub(super) fn java_long_hashmap_bucket(uid: i64) -> usize {
    let bits = uid as u64;
    let hash = (bits ^ (bits >> 32)) as u32;
    ((hash ^ (hash >> 16)) as usize) & 15
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayerHaloAllyResult {
    pub target_uid: i64,
    pub part: super::BuffPublishPart,
    pub replaced: Vec<BuffRemoveResult>,
    pub trimmed: Vec<BuffRemoveResult>,
    pub trim_refreshed: Vec<BuffUpdateResult>,
    pub trim_order: Vec<BuffTrimEntry>,
    pub added: Option<BuffApplyResult>,
    pub refreshed: Option<BuffFanoutUpdateResult>,
}

impl BuffFanoutResult {
    pub fn precedes_carrier_change(&self) -> bool {
        crate::engine::skill::buff_act::registry::kind(self.rule.opcode, self.rule.type_name)
            == Some(crate::engine::skill::buff_act::registry::BuffActKind::LayerMasterHalo)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuffFanoutUpdateResult {
    pub update: BuffUpdateResult,
    pub markers: Vec<BuffMarkerResult>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuffActInfoMarkerResult {
    pub target_uid: i64,
    pub buff_uid: i64,
    pub act_id: i32,
    pub params: Vec<i32>,
    pub str_param: Option<String>,
    pub team_type: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuffMarkerResult {
    pub target_uid: i64,
    pub effect_type: i32,
    pub effect_num: i32,
    pub buff_act_id: i32,
    pub team_type: i32,
}

impl BuffMarkerResult {
    pub const fn new(target_uid: i64, effect_type: i32, effect_num: i32, buff_act_id: i32) -> Self {
        Self {
            target_uid,
            effect_type,
            effect_num,
            buff_act_id,
            team_type: 0,
        }
    }

    pub const fn with_team_type(mut self, team_type: i32) -> Self {
        self.team_type = team_type;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffActTriggerResult {
    pub target_uid: i64,
    pub buff_id: i32,
    pub buff_act_id: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuffUpdateResult {
    pub source_uid: i64,
    pub target_uid: i64,
    pub before: BuffInfo,
    pub after: BuffInfo,
    pub(crate) added_totals: Option<BuffAddedTotals>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuffRemoveResult {
    pub target_uid: i64,
    pub before_amount: i32,
    pub buff: BuffInfo,
    pub effective: bool,
    pub config_effect: i32,
    pub delete_reason: Option<BuffDeleteReason>,
    pub depleted: bool,
    pub fixed_max_hp_delta: i32,
    pub removed_act_state: Option<(i32, i32)>,
    pub expiry: BuffExpiry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BuffDeleteReason {
    Overflow = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffShieldRemoveResult {
    pub target_uid: i64,
    pub buff_uid: i64,
    pub value: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuffReplaceResult {
    pub removed: Vec<BuffRemoveResult>,
    pub added: Option<BuffApplyResult>,
    pub refreshed: Vec<BuffUpdateResult>,
    pub rejected: Option<BuffRejectResult>,
    pub fanout: Vec<BuffFanoutResult>,
}

impl BuffReplaceResult {
    pub(super) fn events(
        &self,
        pre_add_refreshes: usize,
        depletion: Option<BuffDepletion>,
    ) -> Vec<BattleEvent> {
        fn push_added(
            events: &mut Vec<BattleEvent>,
            applied: &BuffApplyResult,
            replaced_fixed_max_hp: Option<i32>,
        ) {
            let buff = &applied.buff;
            events.push(BattleEvent::BuffAdded(BuffChangeEvent {
                source_uid: applied.source_uid,
                target_uid: applied.target_uid,
                buff_uid: buff.uid.unwrap_or_default(),
                buff_id: buff.buff_id.unwrap_or_default(),
                before_amount: 0,
                after_amount: super::count_or_layer(buff),
                added_totals: applied.added_totals,
                act_id: buff
                    .act_info
                    .first()
                    .and_then(|info| info.act_id)
                    .unwrap_or_default(),
                act_value: buff
                    .act_info
                    .first()
                    .and_then(|info| info.param.first())
                    .copied()
                    .unwrap_or_default(),
                replaced_fixed_max_hp,
                replaced_buff_id: None,
                depleted_by: None,
                expiry: BuffExpiry::None,
            }));
            for fanout in &applied.fanout {
                push_added(events, fanout, None);
            }
        }

        fn push_refreshes(events: &mut Vec<BattleEvent>, refreshed: &[BuffUpdateResult]) {
            events.extend(refreshed.iter().filter_map(|refresh| {
                let before_amount = super::count_or_layer(&refresh.before);
                let after_amount = super::count_or_layer(&refresh.after);
                (before_amount != after_amount).then_some(BattleEvent::BuffChanged(
                    BuffChangeEvent {
                        source_uid: refresh.source_uid,
                        target_uid: refresh.target_uid,
                        buff_uid: refresh.after.uid.unwrap_or_default(),
                        buff_id: refresh.after.buff_id.unwrap_or_default(),
                        before_amount,
                        after_amount,
                        added_totals: refresh.added_totals,
                        act_id: refresh
                            .after
                            .act_info
                            .first()
                            .and_then(|info| info.act_id)
                            .unwrap_or_default(),
                        act_value: refresh
                            .after
                            .act_info
                            .first()
                            .and_then(|info| info.param.first())
                            .copied()
                            .unwrap_or_default(),
                        replaced_fixed_max_hp: None,
                        replaced_buff_id: None,
                        depleted_by: None,
                        expiry: BuffExpiry::None,
                    },
                ))
            }));
            events.extend(refreshed.iter().filter_map(|refresh| {
                let before_ex_info = refresh.before.ex_info.unwrap_or_default();
                let after_ex_info = refresh.after.ex_info.unwrap_or_default();
                (before_ex_info != after_ex_info).then_some(BattleEvent::BuffStateChanged(
                    BuffStateChangeEvent {
                        source_uid: refresh.source_uid,
                        target_uid: refresh.target_uid,
                        buff_uid: refresh.after.uid.unwrap_or_default(),
                        buff_id: refresh.after.buff_id.unwrap_or_default(),
                        before_ex_info,
                        after_ex_info,
                    },
                ))
            }));
        }

        let split = pre_add_refreshes.min(self.refreshed.len());
        let mut events = self
            .removed
            .iter()
            .filter(|removed| removed.effective)
            .map(|removed| {
                BattleEvent::BuffRemoved(BuffChangeEvent {
                    source_uid: removed.buff.from_uid.unwrap_or_default(),
                    target_uid: removed.target_uid,
                    buff_uid: removed.buff.uid.unwrap_or_default(),
                    buff_id: removed.buff.buff_id.unwrap_or_default(),
                    before_amount: removed.before_amount,
                    after_amount: 0,
                    added_totals: None,
                    act_id: removed
                        .buff
                        .act_info
                        .first()
                        .and_then(|info| info.act_id)
                        .or_else(|| removed.removed_act_state.map(|(act_id, _)| act_id))
                        .unwrap_or_default(),
                    act_value: if removed.fixed_max_hp_delta != 0 {
                        removed.fixed_max_hp_delta
                    } else {
                        removed
                            .buff
                            .act_info
                            .first()
                            .and_then(|info| info.param.first())
                            .copied()
                            .or_else(|| removed.removed_act_state.map(|(_, value)| value))
                            .unwrap_or_default()
                    },
                    replaced_fixed_max_hp: None,
                    replaced_buff_id: None,
                    depleted_by: if removed.depleted { depletion } else { None },
                    expiry: removed.expiry,
                })
            })
            .collect::<Vec<_>>();
        push_refreshes(&mut events, &self.refreshed[..split]);
        if let Some(added) = &self.added {
            let mut replacements = self.removed.iter().filter(|old| {
                added.effective
                    && old.effective
                    && old.target_uid == added.target_uid
                    && old.buff.from_uid == Some(added.source_uid)
                    && old.buff.buff_id == added.buff.buff_id
            });
            let previous = replacements
                .next()
                .filter(|_| replacements.next().is_none())
                .map(|old| old.fixed_max_hp_delta);
            push_added(&mut events, added, previous);
        }
        push_refreshes(&mut events, &self.refreshed[split..]);
        if let Some(rejected) = &self.rejected {
            events.push(rejected.event());
        }
        events
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuffRejectResult {
    pub target_uid: i64,
    pub reason: BuffRejection,
    pub type_id: i32,
    pub buff: BuffInfo,
}

impl BuffRejectResult {
    pub(super) fn event(&self) -> BattleEvent {
        BattleEvent::BuffRejected(BuffRejectedEvent {
            source_uid: self.buff.from_uid.unwrap_or_default(),
            target_uid: self.target_uid,
            buff_uid: self.buff.uid.unwrap_or_default(),
            buff_id: self.buff.buff_id.unwrap_or_default(),
            type_id: self.type_id,
            blocker_buff_id: self.blocker_buff_id(),
        })
    }

    pub(crate) fn blocker_buff_id(&self) -> i32 {
        match self.reason {
            BuffRejection::Blocked(buff_id)
            | BuffRejection::Immunity { buff_id, .. }
            | BuffRejection::TimedImmunity { buff_id, .. } => buff_id,
            BuffRejection::Resisted => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffRejection {
    Blocked(i32),
    Immunity {
        buff_id: i32,
        act: DefinitionKey,
    },
    Resisted,
    TimedImmunity {
        buff_id: i32,
        carrier_uid: i64,
        act: DefinitionKey,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_result_defaults_team_type_to_zero_and_allows_override() {
        let marker = BuffMarkerResult::new(10, 4, 31070111, 1003);
        assert_eq!(marker.team_type, 0);
        assert_eq!(marker.with_team_type(2).team_type, 2);
        assert_eq!(BuffMarkerResult::default().team_type, 0);
    }
}
