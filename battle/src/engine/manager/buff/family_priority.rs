use super::{BuffDefinition, BuffManager, BuffPolicy, BuffRoute, BuffStatus, ExistingBuffMatch};
use crate::engine::{entity::attr::AttrId, skill::buff_act::registry::BuffActKind};

pub(super) fn retains_stronger(
    manager: &BuffManager,
    route: BuffRoute,
    incoming: &BuffDefinition,
    policy: &BuffPolicy,
) -> bool {
    let Some((status, attribute, value)) = shared_static_attribute(incoming, policy) else {
        return false;
    };
    matching_static_family_residents(manager, route, policy, status, attribute)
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
    let Some((status, attribute, value)) = shared_static_attribute(incoming, policy) else {
        return incoming.duration;
    };
    matching_static_family_residents(manager, route, policy, status, attribute)
        .filter(|(held_value, _)| *held_value == value)
        .map(|(_, held_duration)| held_duration)
        .fold(incoming.duration, i32::max)
}

fn shared_static_attribute(
    incoming: &BuffDefinition,
    policy: &BuffPolicy,
) -> Option<(BuffStatus, AttrId, i32)> {
    matches!(
        policy.match_existing,
        ExistingBuffMatch::SharedTypeFamily | ExistingBuffMatch::SameTimedType
    )
    .then(|| static_attribute(incoming))
    .flatten()
}

fn matching_static_family_residents<'a>(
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
        let resident = active.definition.as_ref()?;
        let (held_status, held_attribute, held_value) = static_attribute(resident)?;
        (held_status == status && held_attribute == attribute)
            .then(|| (held_value, active.buff.duration.unwrap_or_default()))
    })
}

fn static_attribute(definition: &BuffDefinition) -> Option<(BuffStatus, AttrId, i32)> {
    if !matches!(
        definition.status,
        BuffStatus::StatsUp | BuffStatus::StatsDown
    ) || !(definition.uses_shared_type_family() || definition.replaces_timed_rank())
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
