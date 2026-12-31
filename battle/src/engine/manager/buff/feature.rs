use sonettobuf::BuffInfo;

use super::BuffDefinition;
use crate::engine::skill::buff_act::registry::{self, BuffActKind};
use crate::engine::skill::buff_act::wire::{BuffActWireDefinition, WirePhase};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ResolvedBuffFeature {
    pub raw: String,
    pub values: Vec<i32>,
    pub act_type: String,
    pub effect_time: i32,
    pub effect_condition: i32,
    pub kind: Option<crate::engine::skill::buff_act::registry::BuffActKind>,
    pub arguments_supported: bool,
    pub stat_read_timing: crate::engine::skill::buff_act::registry::StatReadTiming,
    pub initial_state: Option<crate::engine::skill::buff_act::registry::BuffActInitialStateRule>,
    pub card_block: Option<crate::engine::skill::buff_act::registry::CardBlock>,
    pub blocks_passive_rules: bool,
    pub blocks_ex_skill_gain: bool,
    pub reapply_uid_reservations: i32,
    pub timed_apply_uid_reservations: i32,
    pub grant_params: Option<crate::engine::skill::buff_act::registry::GrantParams>,
    pub wire: Option<&'static BuffActWireDefinition>,
}

impl ResolvedBuffFeature {
    pub(super) fn wire_markers(&self, phase: WirePhase) -> &'static [i32] {
        self.wire
            .filter(|wire| {
                wire.applies_to_feature(
                    self.arguments_supported,
                    self.effect_time,
                    self.effect_condition,
                )
            })
            .map_or(&[], |wire| wire.markers(phase))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffPowerMaxAdd {
    pub buff_uid: i64,
    pub owner_uid: i64,
    pub power_id: i32,
    pub delta: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffHpMaxAddRate {
    pub buff_uid: i64,
    pub owner_uid: i64,
    pub permille: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveBuffFeature {
    pub owner_uid: i64,
    pub source_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
    pub amount: i32,
    pub team_type: i32,
    pub owner_alive: bool,
    pub act_type: String,
    pub effect_time: i32,
    pub effect_condition: i32,
    pub raw: String,
    pub values: Vec<i32>,
}

impl ActiveBuffFeature {
    pub fn act_id(&self) -> Option<i32> {
        self.values.first().copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffPassiveSkillLink {
    pub owner_uid: i64,
    pub runtime_target_uid: i64,
    pub skill_id: i32,
}

pub(super) fn active_feature(
    game: Option<&config::GameDB>,
    owner_uid: i64,
    team_type: i32,
    owner_alive: bool,
    buff: &BuffInfo,
    definition: Option<&BuffDefinition>,
) -> Vec<ActiveBuffFeature> {
    let mut features = Vec::new();
    extend_active_features(
        game,
        (owner_uid, team_type, owner_alive),
        buff,
        definition,
        &|_, _| true,
        &mut features,
    );
    features
}

pub(super) fn extend_active_features(
    game: Option<&config::GameDB>,
    owner: (i64, i32, bool),
    buff: &BuffInfo,
    definition: Option<&BuffDefinition>,
    accepts: &impl Fn(i32, &ResolvedBuffFeature) -> bool,
    output: &mut Vec<ActiveBuffFeature>,
) {
    let Some(definition) = definition else {
        return;
    };
    let buff_id = buff.buff_id.unwrap_or_default();
    let mut traversal = ActiveFeatureTraversal {
        owner,
        buff,
        game,
        visited: Vec::new(),
    };
    active_features_for_definition(&mut traversal, buff_id, definition, accepts, output);
}

struct ActiveFeatureTraversal<'a> {
    owner: (i64, i32, bool),
    buff: &'a BuffInfo,
    game: Option<&'a config::GameDB>,
    visited: Vec<i32>,
}

fn active_features_for_definition(
    traversal: &mut ActiveFeatureTraversal<'_>,
    feature_buff_id: i32,
    definition: &BuffDefinition,
    accepts: &impl Fn(i32, &ResolvedBuffFeature) -> bool,
    output: &mut Vec<ActiveBuffFeature>,
) {
    let (owner_uid, team_type, owner_alive) = traversal.owner;
    let buff = traversal.buff;
    if definition.has_effect_count() && buff.count.unwrap_or_default() <= 0 {
        return;
    }
    for feature in definition.features() {
        if !feature.arguments_supported {
            continue;
        }
        if accepts(feature_buff_id, feature) {
            output.push(ActiveBuffFeature {
                owner_uid,
                source_uid: buff.from_uid.unwrap_or_default(),
                buff_uid: buff.uid.unwrap_or_default(),
                buff_id: feature_buff_id,
                amount: super::count_or_layer_from(buff, Some(definition)),
                team_type,
                owner_alive,
                act_type: feature.act_type.clone(),
                effect_time: feature.effect_time,
                effect_condition: feature.effect_condition,
                values: feature.values.clone(),
                raw: feature.raw.clone(),
            });
        }
        if feature.kind != Some(crate::engine::skill::buff_act::registry::BuffActKind::SubBuff) {
            continue;
        }
        let Some(&child_buff_id) = feature.values.get(1) else {
            continue;
        };
        if traversal.visited.is_empty() {
            traversal.visited.push(feature_buff_id);
        }
        if traversal.visited.contains(&child_buff_id) {
            continue;
        }
        let Some(child) = traversal
            .game
            .and_then(|game| BuffDefinition::configured(game, child_buff_id))
        else {
            continue;
        };
        traversal.visited.push(child_buff_id);
        active_features_for_definition(traversal, child_buff_id, &child, accepts, output);
        traversal.visited.pop();
    }
}

pub(super) fn power_max_add(
    owner_uid: i64,
    buff: &BuffInfo,
    features: &[ResolvedBuffFeature],
    amount: i32,
) -> Vec<BuffPowerMaxAdd> {
    features
        .iter()
        .filter_map(move |feature| {
            if feature.kind != Some(BuffActKind::PowerMaxAdd) {
                return None;
            }
            let [_, power_id, delta] = feature.values.as_slice() else {
                return None;
            };
            (*power_id > 0 && *delta != 0).then_some(BuffPowerMaxAdd {
                buff_uid: buff.uid.unwrap_or_default(),
                owner_uid,
                power_id: *power_id,
                delta: *delta * amount,
            })
        })
        .collect()
}

pub(super) fn hp_max_add_rate(
    owner_uid: i64,
    buff: &BuffInfo,
    features: &[ResolvedBuffFeature],
    amount: i32,
) -> Vec<BuffHpMaxAddRate> {
    features
        .iter()
        .filter_map(move |feature| {
            if feature.kind != Some(BuffActKind::Attr) {
                return None;
            }
            let [_, 101, permille] = feature.values.as_slice() else {
                return None;
            };
            (*permille != 0).then_some(BuffHpMaxAddRate {
                buff_uid: buff.uid.unwrap_or_default(),
                owner_uid,
                permille: *permille * amount,
            })
        })
        .collect()
}

pub(super) fn passive_skill_links(
    game: Option<&config::GameDB>,
    owner_uid: i64,
    features: &[ResolvedBuffFeature],
    amount: i32,
) -> Vec<BuffPassiveSkillLink> {
    passive_skill_links_excluding(game, owner_uid, features, amount, &[])
}

pub(super) fn passive_skill_links_excluding(
    game: Option<&config::GameDB>,
    owner_uid: i64,
    features: &[ResolvedBuffFeature],
    amount: i32,
    owned_buff_ids: &[i32],
) -> Vec<BuffPassiveSkillLink> {
    let mut visited = owned_buff_ids.to_vec();
    let mut output = Vec::new();
    collect_passive_skill_links(game, owner_uid, features, amount, &mut visited, &mut output);
    output
}

fn collect_passive_skill_links(
    game: Option<&config::GameDB>,
    owner_uid: i64,
    features: &[ResolvedBuffFeature],
    amount: i32,
    visited: &mut Vec<i32>,
    output: &mut Vec<BuffPassiveSkillLink>,
) {
    for feature in features {
        match (feature.kind, feature.values.as_slice()) {
            (Some(BuffActKind::AddPassiveSkills), [_, skill_ids @ ..])
                if feature.arguments_supported =>
            {
                for &skill_id in skill_ids {
                    output.push(BuffPassiveSkillLink {
                        owner_uid,
                        runtime_target_uid: owner_uid,
                        skill_id,
                    });
                }
            }
            (Some(BuffActKind::AddPassiveSkillByLayer), [_, threshold, skill_id])
                if feature.arguments_supported && amount >= *threshold =>
            {
                output.push(BuffPassiveSkillLink {
                    owner_uid,
                    runtime_target_uid: owner_uid,
                    skill_id: *skill_id,
                });
            }
            _ => {}
        }
        if feature.kind != Some(crate::engine::skill::buff_act::registry::BuffActKind::SubBuff) {
            continue;
        }
        let Some(&child_buff_id) = feature.values.get(1) else {
            continue;
        };
        if visited.contains(&child_buff_id) {
            continue;
        }
        let Some(child) = game.and_then(|game| BuffDefinition::configured(game, child_buff_id))
        else {
            continue;
        };
        visited.push(child_buff_id);
        collect_passive_skill_links(game, owner_uid, child.features(), amount, visited, output);
        visited.pop();
    }
}

#[cfg(test)]
pub(super) fn resolve_features(raw_features: &str) -> Vec<ResolvedBuffFeature> {
    resolve_features_from(config::try_get(), raw_features)
}

pub(super) fn resolve_features_from(
    game: Option<&config::GameDB>,
    raw_features: &str,
) -> Vec<ResolvedBuffFeature> {
    raw_features
        .split('|')
        .filter(|raw| !raw.trim().is_empty())
        .map(|raw| {
            let parsed = registry::resolve_feature(game, raw);
            ResolvedBuffFeature {
                raw: raw.to_owned(),
                values: parsed
                    .as_ref()
                    .map(|feature| feature.values.clone())
                    .unwrap_or_default(),
                act_type: parsed
                    .as_ref()
                    .map(|feature| feature.act_type.clone())
                    .unwrap_or_default(),
                effect_time: parsed
                    .as_ref()
                    .map(|feature| feature.effect_time)
                    .unwrap_or_default(),
                effect_condition: parsed
                    .as_ref()
                    .map(|feature| feature.effect_condition)
                    .unwrap_or_default(),
                kind: parsed.as_ref().and_then(|feature| feature.kind),
                arguments_supported: parsed
                    .as_ref()
                    .is_some_and(|feature| feature.arguments_supported),
                stat_read_timing: parsed
                    .as_ref()
                    .and_then(|feature| feature.definition)
                    .map(|definition| definition.state.read_timing)
                    .unwrap_or(crate::engine::skill::buff_act::registry::StatReadTiming::None),
                initial_state: parsed
                    .as_ref()
                    .and_then(|feature| feature.definition)
                    .and_then(|definition| definition.state.lifecycle.initial),
                card_block: parsed
                    .as_ref()
                    .and_then(|feature| feature.definition)
                    .and_then(|definition| definition.state.restrictions.card_block),
                blocks_passive_rules: parsed
                    .as_ref()
                    .and_then(|feature| feature.definition)
                    .is_some_and(|definition| definition.state.restrictions.blocks_passive_rules),
                blocks_ex_skill_gain: parsed
                    .as_ref()
                    .and_then(|feature| feature.definition)
                    .is_some_and(|definition| definition.state.restrictions.blocks_ex_skill_gain),
                reapply_uid_reservations: parsed
                    .as_ref()
                    .and_then(|feature| feature.definition)
                    .map_or(0, |definition| {
                        definition.state.lifecycle.reapply_uid_reservations
                    }),
                timed_apply_uid_reservations: parsed
                    .as_ref()
                    .and_then(|feature| feature.definition)
                    .map_or(0, |definition| {
                        definition.state.lifecycle.timed_apply_uid_reservations
                    }),
                grant_params: parsed
                    .as_ref()
                    .and_then(|feature| feature.definition)
                    .and_then(|definition| definition.state.lifecycle.grant_params),
                wire: parsed
                    .as_ref()
                    .and_then(|feature| feature.definition)
                    .and_then(|definition| definition.wire.as_ref()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
