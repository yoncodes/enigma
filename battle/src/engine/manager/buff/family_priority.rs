use super::{
    ActiveBuff, BuffDefinition, BuffManager, BuffPolicy, BuffRoute, BuffStatus, ExistingBuffMatch,
};
use crate::engine::{
    entity::attr::AttrId,
    skill::buff_act::{modify_attr_by_buff_layer, registry::BuffActKind},
};
use sonettobuf::BuffActInfo;

pub(super) fn retains_stronger(
    manager: &BuffManager,
    route: BuffRoute,
    incoming: &BuffDefinition,
    policy: &BuffPolicy,
) -> bool {
    let Some((status, attribute, value)) =
        shared_family_attribute(manager, route.source_uid, incoming, policy)
    else {
        return false;
    };
    matching_family_residents(manager, route, policy, status, attribute)
        .any(|(held_value, _)| held_value > value)
}

pub(super) fn retains_stronger_for_act_info(
    manager: &BuffManager,
    route: BuffRoute,
    incoming: &BuffDefinition,
    policy: &BuffPolicy,
    act_info: &[BuffActInfo],
) -> bool {
    if !matches!(
        policy.match_existing,
        ExistingBuffMatch::SharedTypeFamily | ExistingBuffMatch::SameTimedType
    ) {
        return false;
    }
    let Some((status, attribute, value)) = heat_scale_attribute(incoming, act_info) else {
        return false;
    };
    matching_family_residents(manager, route, policy, status, attribute)
        .any(|(held_value, _)| held_value > value)
}

pub(super) fn retained_equal_strength_duration(
    manager: &BuffManager,
    route: BuffRoute,
    incoming: &BuffDefinition,
    policy: &BuffPolicy,
) -> i32 {
    if incoming.duration <= 0 {
        return incoming.duration;
    }
    let Some((status, attribute, value)) =
        shared_family_attribute(manager, route.source_uid, incoming, policy)
    else {
        return incoming.duration;
    };
    matching_family_residents(manager, route, policy, status, attribute)
        .filter(|(held_value, _)| *held_value == value)
        .map(|(_, held_duration)| held_duration)
        .fold(incoming.duration, i32::max)
}

fn shared_family_attribute(
    manager: &BuffManager,
    source_uid: i64,
    incoming: &BuffDefinition,
    policy: &BuffPolicy,
) -> Option<(BuffStatus, AttrId, i32)> {
    matches!(
        policy.match_existing,
        ExistingBuffMatch::SharedTypeFamily | ExistingBuffMatch::SameTimedType
    )
    .then(|| incoming_attribute(manager, source_uid, incoming))
    .flatten()
}

fn matching_family_residents<'a>(
    manager: &'a BuffManager,
    route: BuffRoute,
    policy: &'a BuffPolicy,
    status: BuffStatus,
    attribute: AttrId,
) -> impl Iterator<Item = (i32, i32)> + 'a {
    manager.buffs.iter().filter_map(move |active| {
        if !active.effective || !policy.matches(active, route) {
            return None;
        }
        let (held_status, held_attribute, held_value) = resident_attribute(active)?;
        (held_status == status && held_attribute == attribute)
            .then(|| (held_value, active.buff.duration.unwrap_or_default()))
    })
}

fn eligible_family_definition(definition: &BuffDefinition) -> bool {
    matches!(
        definition.status,
        BuffStatus::StatsUp | BuffStatus::StatsDown
    ) && (definition.uses_shared_type_family() || definition.replaces_timed_rank())
}

fn incoming_attribute(
    manager: &BuffManager,
    source_uid: i64,
    definition: &BuffDefinition,
) -> Option<(BuffStatus, AttrId, i32)> {
    if let Some(static_attr) = static_attribute(definition) {
        return Some(static_attr);
    }
    if !eligible_family_definition(definition) {
        return None;
    }
    let [feature] = definition.features() else {
        return None;
    };
    if !feature.arguments_supported || feature.kind != Some(BuffActKind::ModifyAttrByBuffLayer) {
        return None;
    }
    let [_act_id, args @ ..] = feature.values.as_slice() else {
        return None;
    };
    let (attribute, value) =
        modify_attr_by_buff_layer::evaluated_attribute_delta(args, source_uid, manager)?;
    layer_scaled_magnitude(definition.status, attribute, args, value)
}

fn resident_attribute(active: &ActiveBuff) -> Option<(BuffStatus, AttrId, i32)> {
    let definition = active.definition.as_ref()?;
    if let Some(static_attr) = static_attribute(definition) {
        return Some(static_attr);
    }
    if let Some(heat_scale_attr) = heat_scale_attribute(definition, &active.buff.act_info) {
        return Some(heat_scale_attr);
    }
    if !eligible_family_definition(definition) {
        return None;
    }
    let [feature] = definition.features() else {
        return None;
    };
    if !feature.arguments_supported || feature.kind != Some(BuffActKind::ModifyAttrByBuffLayer) {
        return None;
    }
    let [act_id, args @ ..] = feature.values.as_slice() else {
        return None;
    };
    let params = active.buff.act_common_params.as_deref()?;
    let (attribute, value) =
        modify_attr_by_buff_layer::snapshotted_attribute_delta(*act_id, args, params)?;
    layer_scaled_magnitude(definition.status, attribute, args, value)
}

fn heat_scale_attribute(
    definition: &BuffDefinition,
    act_info: &[BuffActInfo],
) -> Option<(BuffStatus, AttrId, i32)> {
    if !eligible_family_definition(definition) {
        return None;
    }
    let [feature] = definition.features() else {
        return None;
    };
    if !feature.arguments_supported || feature.kind != Some(BuffActKind::AttrByHeatScale) {
        return None;
    }
    let [act_id, raw_attr_id, value_per_step, ..] = feature.values.as_slice() else {
        return None;
    };
    let attribute = AttrId::from_raw(*raw_attr_id)?;
    let value = act_info
        .iter()
        .find(|info| info.act_id == Some(*act_id))
        .and_then(|info| info.param.first())
        .copied()?;
    match definition.status {
        BuffStatus::StatsUp if *value_per_step > 0 && value >= 0 => {
            Some((BuffStatus::StatsUp, attribute, value))
        }
        BuffStatus::StatsDown if *value_per_step < 0 && value <= 0 => {
            Some((BuffStatus::StatsDown, attribute, value))
        }
        _ => None,
    }
}

fn layer_scaled_magnitude(
    status: BuffStatus,
    attribute: AttrId,
    args: &[i32],
    value: i32,
) -> Option<(BuffStatus, AttrId, i32)> {
    let per_layer = *args.get(3)?;
    match status {
        BuffStatus::StatsUp if per_layer > 0 && value >= 0 => {
            Some((BuffStatus::StatsUp, attribute, value))
        }
        BuffStatus::StatsDown if per_layer < 0 && value <= 0 => {
            Some((BuffStatus::StatsDown, attribute, value))
        }
        _ => None,
    }
}

fn static_attribute(definition: &BuffDefinition) -> Option<(BuffStatus, AttrId, i32)> {
    if !eligible_family_definition(definition)
        || !definition
            .features()
            .iter()
            .all(|feature| feature.arguments_supported && feature.kind == Some(BuffActKind::Attr))
    {
        return None;
    }
    match (definition.status, definition.attribute_deltas()) {
        (BuffStatus::StatsUp, &[(attribute, value)]) if value > 0 => {
            Some((BuffStatus::StatsUp, attribute, value))
        }
        (BuffStatus::StatsDown, &[(attribute, value)]) if value < 0 => {
            Some((BuffStatus::StatsDown, attribute, value.saturating_neg()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
