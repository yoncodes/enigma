#[cfg(test)]
use crate::engine::manager::gauge::{GaugeChange, GaugeChangeKind};
#[cfg(test)]
use std::collections::HashMap;

use sonettobuf::BuffActInfo;

use crate::engine::{
    manager::{
        buff::{
            ActiveBuffFeature, BuffActInfoMarkerResult, BuffCommand, BuffConsume, BuffGrantChild,
            BuffSelector, BuffSetState, DepletedBuff,
        },
        gauge::{GaugeCommand, GaugeKey, GaugeKind, GaugeManager, GaugeOperation, GaugeOwner},
    },
    mechanic::{
        bloodtithe,
        heat_scale::{
            self, HeatScaleCast, HeatScaleCreate, HeatScaleUseSkillInfo, ready_cast_selection,
        },
    },
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest},
        buff_act::{self, registry::BuffActKind},
        condition::extra::skill_kind_from_is_extra,
        effect::SkillEffectCatalog,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RawState {
    current: i32,
    max: i32,
    source_buff_id: i32,
}

#[cfg(test)]
#[derive(Debug, Clone, Default)]
pub struct LingeringGlowRuntime {
    raw: HashMap<i32, RawState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LingeringGlowEnable {
    pub create: HeatScaleCreate,
    pub output: RuleOp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LingeringGlowInput {
    pub raw_delta: i32,
    pub output: RuleOp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LingeringGlowCast {
    pub cast: HeatScaleCast,
    pub outputs: Vec<RuleOp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttributeSnapshotRule {
    GrantMissing,
    RenewTeam,
}

pub const fn key(team: i32) -> GaugeKey {
    GaugeKey {
        kind: GaugeKind::LingeringGlow,
        owner: GaugeOwner::Team(team),
    }
}

pub fn enable_rule_ops(
    gauges: &GaugeManager,
    features: &[ActiveBuffFeature],
    catalog: &SkillEffectCatalog,
) -> Vec<LingeringGlowEnable> {
    heat_scale::creation_specs(features, catalog)
        .into_iter()
        .filter(|create| gauges.get(key(create.team)).is_none())
        .filter(|create| gauges.get(bloodtithe::rule::key(create.team)).is_none())
        .filter_map(|create| {
            let tag = features.iter().find(|feature| {
                feature.team_type == create.team
                    && feature.buff_id == create.source_buff_id
                    && buff_act::is_kind(feature, BuffActKind::HeatScaleTag)
            })?;
            Some(LingeringGlowEnable {
                create,
                output: RuleOp::Command(BattleCommand::Gauge(
                    GaugeCommand::new(
                        buff_act::feature_command_origin(tag)?,
                        key(create.team),
                        GaugeOperation::Enable {
                            max: Some(create.amount),
                        },
                    )
                    .attributed_to(
                        tag.owner_uid,
                        GaugeKind::LingeringGlow.shared_pool_config_effect(),
                    ),
                )),
            })
        })
        .collect()
}

pub fn round_start_attribute_rule_ops_for_team(
    managers: &crate::engine::manager::BattleManagers,
    catalog: &SkillEffectCatalog,
    team: i32,
) -> Vec<RuleOp> {
    let features = managers.buff.active_features(&managers.hp);
    if !heat_scale::creation_specs(&features, catalog)
        .into_iter()
        .any(|create| create.team == team)
    {
        return Vec::new();
    }
    attribute_snapshot_rule_ops_for_team(
        managers,
        &features,
        team,
        AttributeSnapshotRule::GrantMissing,
    )
}

pub fn round_transition_attribute_rule_ops_for_team(
    managers: &crate::engine::manager::BattleManagers,
    team: i32,
) -> Vec<RuleOp> {
    let features = managers.buff.active_features(&managers.hp);
    attribute_snapshot_rule_ops_for_team(
        managers,
        &features,
        team,
        AttributeSnapshotRule::RenewTeam,
    )
}

fn attribute_snapshot_rule_ops_for_team(
    managers: &crate::engine::manager::BattleManagers,
    features: &[ActiveBuffFeature],
    team: i32,
    rule: AttributeSnapshotRule,
) -> Vec<RuleOp> {
    let Some(tag) = features.iter().find(|feature| {
        feature.team_type == team
            && feature.owner_alive
            && buff_act::is_kind(feature, BuffActKind::HeatScaleTag)
    }) else {
        return Vec::new();
    };
    let Some(origin) = buff_act::feature_command_origin(tag) else {
        return Vec::new();
    };
    let gauge_key = key(team);
    let Some(state) = managers.gauge.get(gauge_key) else {
        return Vec::new();
    };
    let Some(attribute_buff) = managers.catalog().lingering_glow_attribute_buff() else {
        return Vec::new();
    };
    let buff_id = attribute_buff.buff_id;
    let act_id = attribute_buff.origin.key.opcode;
    if state.current < 0 {
        return Vec::new();
    }
    let buff_origin = attribute_buff.origin;
    let raw_current = managers
        .gauge
        .raw_value(gauge_key)
        .unwrap_or_else(|| state.current.saturating_mul(1000));
    let depleted_raw = raw_current / 2;
    let remaining_raw = raw_current - depleted_raw;
    let remaining = remaining_raw / 1000;
    let depleted = state.current.saturating_sub(remaining);
    let team_uids = managers.buff.alive_team_uids(team, &managers.hp);
    let renew_team_snapshot = rule == AttributeSnapshotRule::RenewTeam;
    let targets = team_uids
        .into_iter()
        .filter(|target_uid| {
            renew_team_snapshot || !managers.buff.has_buff_id(*target_uid, buff_id)
        })
        .collect::<Vec<_>>();
    if targets.is_empty() {
        return Vec::new();
    }
    let mut outputs = Vec::new();
    outputs.extend(targets.into_iter().map(|target_uid| {
        let grant = BuffGrantChild {
            origin: buff_origin,
            source_uid: 0,
            target_uid,
            buff_id,
            amount: Some(0),
            params: None,
            act_info: Some(vec![BuffActInfo {
                act_id: Some(act_id),
                param: vec![remaining],
                str_param: Some(String::new()),
            }]),
        };
        RuleOp::Command(BattleCommand::Buff(
            if managers.buff.has_buff_id(target_uid, buff_id) {
                BuffCommand::RenewTimedChild(grant)
            } else {
                BuffCommand::GrantChild(grant)
            },
        ))
    }));
    if depleted > 0 {
        outputs.push(RuleOp::Command(BattleCommand::Gauge(
            GaugeCommand::new(
                origin,
                gauge_key,
                GaugeOperation::ChangeValue { delta: -depleted },
            )
            .attributed_to(0, GaugeKind::LingeringGlow.shared_pool_config_effect())
            .with_raw_delta(-depleted_raw),
        )));
        for counter in heat_scale::decr_counter_infos(depleted_raw, features, team) {
            let Some(counter_origin) = managers
                .catalog()
                .buff_act_origin(counter.act_id, BuffActKind::HeatScaleDecrCounter)
            else {
                continue;
            };
            let mut act_info = managers
                .buff
                .snapshot(counter.owner_uid, counter.buff_uid)
                .map(|buff| buff.act_info)
                .unwrap_or_default();
            let previous = act_info
                .iter()
                .find(|info| info.act_id == Some(counter.act_id))
                .and_then(|info| info.param.first())
                .copied()
                .unwrap_or_default();
            let counter_value = previous.saturating_add(counter.value);
            if let Some(info) = act_info
                .iter_mut()
                .find(|info| info.act_id == Some(counter.act_id))
            {
                info.param = vec![counter_value];
            } else {
                act_info.push(BuffActInfo {
                    act_id: Some(counter.act_id),
                    param: vec![counter_value],
                    str_param: Some(String::new()),
                });
            }
            outputs.push(RuleOp::Command(BattleCommand::Buff(
                BuffCommand::SetInternalState(BuffSetState {
                    origin: counter_origin,
                    target_uid: counter.owner_uid,
                    buff_uid: counter.buff_uid,
                    ex_info: None,
                    params: None,
                    act_info: Some(act_info),
                }),
            )));
            outputs.push(RuleOp::BuffActInfoMarker(BuffActInfoMarkerResult {
                target_uid: counter.owner_uid,
                buff_uid: counter.buff_uid,
                act_id: counter.act_id,
                params: vec![counter_value],
                str_param: Some(String::new()),
                team_type: 0,
            }));
        }
    }
    outputs
}

pub fn burn_or_halo_rule_op(
    gauges: &GaugeManager,
    features: &[ActiveBuffFeature],
    added: heat_scale::BurnOrHaloAdded,
) -> Option<LingeringGlowInput> {
    let heat_scale::BurnOrHaloAdded {
        source_team,
        target_uid,
        buff_uid,
        ..
    } = added;
    let key = key(source_team);
    gauges.get(key)?;
    let trigger = features
        .iter()
        .find(|feature| feature.owner_uid == target_uid && feature.buff_uid == buff_uid)?;
    let gain = heat_scale::burn_or_halo_gain(features, added)?;
    Some(LingeringGlowInput {
        raw_delta: gain.raw_amount,
        output: RuleOp::Command(BattleCommand::Gauge(
            GaugeCommand::new(
                buff_act::feature_command_origin(trigger)?,
                key,
                GaugeOperation::AccumulateRawValueAndProgress {
                    amount: gain.raw_amount,
                    stream: trigger.act_id()?,
                },
            )
            .attributed_to(
                target_uid,
                GaugeKind::LingeringGlow.shared_pool_config_effect(),
            )
            .with_raw_delta(gain.raw_amount),
        )),
    })
}

pub fn value_change_rule_ops(
    managers: &crate::engine::manager::BattleManagers,
    mut command: GaugeCommand,
) -> Vec<RuleOp> {
    if let GaugeOperation::ChangeValue { delta } = command.operation
        && delta >= 0
        && let Some(raw_delta) = command.raw_delta
        && raw_delta > 0
    {
        let GaugeOwner::Team(team) = command.key.owner else {
            return Vec::new();
        };
        let adjusted_raw = adjusted_raw_gain(managers, team, raw_delta);
        command.operation = GaugeOperation::AccumulateRawValue {
            amount: adjusted_raw,
            stream: command.origin.key.opcode.max(1),
        };
        command.raw_delta = Some(adjusted_raw);
        if command.progress_raw_delta.is_some() {
            command.progress_raw_delta = Some(adjusted_raw);
        }
    }
    vec![RuleOp::Command(BattleCommand::Gauge(command))]
}

pub fn adjusted_raw_gain(
    managers: &crate::engine::manager::BattleManagers,
    team: i32,
    raw_delta: i32,
) -> i32 {
    let modifier = heat_scale::lingering_glow_gain_modifier(
        &managers.buff.active_features(&managers.hp),
        team,
    );
    (i64::from(raw_delta) * i64::from(1_000_i32.saturating_add(modifier.max(-1_000))) / 1_000)
        .clamp(0, i64::from(i32::MAX)) as i32
}

pub fn visible_counter_info(
    gauges: &GaugeManager,
    features: &[ActiveBuffFeature],
    team: i32,
) -> Option<HeatScaleUseSkillInfo> {
    let listener = heat_scale::use_skill_info(0, features, team)?;
    let raw = gauges.accumulated_raw_value(key(team), listener.buff_uid, listener.act_id)?;
    let current = raw / 1000;
    heat_scale::use_skill_info(current, features, team)
}

pub fn has_ready_cast(
    managers: &crate::engine::manager::BattleManagers,
    subscriber: &BuffActSubscriber,
) -> bool {
    if !subscriber.owner_alive
        || !buff_act::subscriber_is_kind(
            subscriber,
            buff_act::registry::BuffActKind::HeatScaleUseSkill,
        )
        || buff_act::command_origin(subscriber).is_none()
    {
        return false;
    }
    let Some(current_raw) = managers.gauge.accumulated_raw_value(
        key(subscriber.team_type),
        subscriber.buff_uid,
        subscriber.key.definition.opcode,
    ) else {
        return false;
    };
    ready_cast_selection(
        &subscriber.raw,
        managers.emanation.count(
            subscriber.owner_uid,
            crate::engine::manager::emanation::EmanationKind::Green,
        ),
        current_raw / 1000,
        |buff_id| {
            managers
                .buff
                .has_buff_id_or_type(subscriber.owner_uid, buff_id)
        },
    )
    .is_some()
}

pub fn ready_cast_rule_ops(
    managers: &crate::engine::manager::BattleManagers,
    pool: &crate::engine::skill::target::TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Option<LingeringGlowCast> {
    if !subscriber.owner_alive
        || !buff_act::subscriber_is_kind(
            subscriber,
            buff_act::registry::BuffActKind::HeatScaleUseSkill,
        )
    {
        return None;
    }
    let origin = buff_act::command_origin(subscriber)?;
    let gauge_key = key(subscriber.team_type);
    let current_raw = managers.gauge.accumulated_raw_value(
        gauge_key,
        subscriber.buff_uid,
        subscriber.key.definition.opcode,
    )?;
    let current = current_raw / 1000;
    let selected = ready_cast_selection(
        &subscriber.raw,
        managers.emanation.count(
            subscriber.owner_uid,
            crate::engine::manager::emanation::EmanationKind::Green,
        ),
        current,
        |buff_id| {
            managers
                .buff
                .has_buff_id_or_type(subscriber.owner_uid, buff_id)
        },
    )?;
    let after = current - selected.threshold;
    let cast = HeatScaleCast {
        owner_uid: subscriber.owner_uid,
        buff_uid: subscriber.buff_uid,
        buff_id: subscriber.buff_id,
        act_id: subscriber.key.definition.opcode,
        skill_id: selected.skill_id,
        trigger_value: current,
        current: after,
        consume_buff_id: selected.consume_buff_id,
    };
    let mut outputs = Vec::new();
    if let Some(buff_id) = selected.consume_buff_id {
        outputs.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(
            BuffConsume {
                origin,
                target_uid: subscriber.owner_uid,
                selector: BuffSelector::IdOrType(buff_id),
                amount: 1,
                depleted: DepletedBuff::Remove,
            },
        ))));
    }
    outputs.extend([
        RuleOp::Command(BattleCommand::Gauge(GaugeCommand::new(
            origin,
            key(subscriber.team_type),
            GaugeOperation::ConsumeAccumulated {
                listener_uid: subscriber.buff_uid,
                listener_opcode: subscriber.key.definition.opcode,
                amount: selected.threshold,
            },
        ))),
        RuleOp::BuffActInfoMarker(BuffActInfoMarkerResult {
            target_uid: subscriber.owner_uid,
            buff_uid: subscriber.buff_uid,
            act_id: subscriber.key.definition.opcode,
            params: vec![after],
            str_param: Some(String::new()),
            team_type: 0,
        }),
    ]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id: selected.skill_id,
    }
    .into();
    if let Some(target_buff_id) = selected.target_buff_id {
        let mut tied_targets = Vec::new();
        let mut best_key: Option<(i32, bool)> = None;
        for enemy in pool.field_enemies(subscriber.owner_uid) {
            if managers.hp.current(enemy.uid) <= 0 {
                continue;
            }
            let layers = managers.buff.id_or_type_layer(enemy.uid, target_buff_id);
            let key = (layers, pool.is_boss_model(enemy.model_id));
            match best_key {
                Some(best) if key < best => {}
                Some(best) if key == best => tied_targets.push(enemy.uid),
                _ => {
                    best_key = Some(key);
                    tied_targets.clear();
                    tied_targets.push(enemy.uid);
                }
            }
        }
        let target_uid = match tied_targets.as_slice() {
            [] => None,
            [only] => Some(*only),
            candidates => determinism
                .take_skill_targets(
                    selected.skill_id,
                    subscriber.owner_uid,
                    catalog.logic_target(selected.skill_id),
                )
                .and_then(|targets| targets.first().copied())
                .filter(|uid| candidates.contains(uid))
                .or_else(|| {
                    determinism
                        .lua_random_index(candidates.len())
                        .map(|index| candidates[index])
                })
                .or_else(|| candidates.first().copied()),
        };
        if let Some(target_uid) = target_uid {
            invocation.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
        }
    }
    invocation.mode = SkillExecutionMode::Active;
    invocation.extra_skill_kind = skill_kind_from_is_extra(catalog.extra_kind(selected.skill_id));
    outputs.push(RuleOp::Skill(invocation));
    Some(LingeringGlowCast { cast, outputs })
}

#[cfg(test)]
impl LingeringGlowRuntime {
    pub fn register(&mut self, gauges: &GaugeManager, create: HeatScaleCreate) -> bool {
        if gauges.get(key(create.team)).is_none() || self.raw.contains_key(&create.team) {
            return false;
        }
        self.raw.insert(
            create.team,
            RawState {
                current: 0,
                max: if create.raw_amount != 0 {
                    create.raw_amount
                } else {
                    create.amount * 1000
                },
                source_buff_id: create.source_buff_id,
            },
        );
        true
    }

    pub fn apply_change(&mut self, change: GaugeChange, raw_delta: i32) -> bool {
        if change.key.kind != GaugeKind::LingeringGlow || change.kind != GaugeChangeKind::Value {
            return false;
        }
        let GaugeOwner::Team(team) = change.key.owner else {
            return false;
        };
        let Some(raw) = self.raw.get_mut(&team) else {
            return false;
        };
        raw.current = raw.current.saturating_add(raw_delta).clamp(0, raw.max);
        true
    }

    pub fn raw_value(&self, team: i32) -> i32 {
        self.raw
            .get(&team)
            .map(|state| state.current)
            .unwrap_or_default()
    }

    pub fn decrement_counter_infos(
        &self,
        features: &[ActiveBuffFeature],
        team: i32,
    ) -> Vec<heat_scale::HeatScaleCounterInfo> {
        heat_scale::decr_counter_infos(self.raw_value(team), features, team)
    }
}

#[cfg(test)]
mod tests;
