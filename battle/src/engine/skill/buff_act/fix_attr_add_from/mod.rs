use std::collections::BTreeMap;

use crate::engine::{
    entity::attr::AttrId,
    manager::{attribute::AttributeManager, buff::ActiveBuffFeature},
};

use super::registry::BuffActKind;

pub(super) fn supports(args: &[i32]) -> bool {
    rate(args).is_some()
}

fn rate(args: &[i32]) -> Option<i32> {
    let [holder_attr, source_attr, rate] = args else {
        return None;
    };
    (*holder_attr == AttrId::Attack.id() && *source_attr == AttrId::Attack.id() && *rate < 0)
        .then_some(*rate)
}

pub(crate) fn holder_rate(values: &[i32], attr: AttrId) -> i32 {
    if attr != AttrId::Attack {
        return 0;
    }
    values.get(1..).and_then(rate).unwrap_or_default()
}

pub(crate) fn credit(
    attributes: &AttributeManager,
    features: &[ActiveBuffFeature],
    source_uid: i64,
    attr: AttrId,
) -> i32 {
    if attr != AttrId::Attack {
        return 0;
    }

    let mut rates_by_holder = BTreeMap::<i64, i64>::new();
    for feature in features.iter().filter(|feature| {
        feature.source_uid == source_uid
            && feature.owner_alive
            && super::is_kind(feature, BuffActKind::FixAttrAddFrom)
    }) {
        *rates_by_holder.entry(feature.owner_uid).or_default() -=
            i64::from(holder_rate(&feature.values, attr));
    }

    rates_by_holder
        .into_iter()
        .map(|(holder_uid, rate)| {
            i64::from(attributes.base(holder_uid, attr)).saturating_mul(rate) / 1000
        })
        .fold(0, i64::saturating_add)
        .clamp(0, i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests;
