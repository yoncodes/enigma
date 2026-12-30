use crate::engine::{
    entity::attr::AttrId,
    manager::buff::{ActiveBuffFeature, BuffManager},
};

pub fn supports(args: &[i32]) -> bool {
    matches!(
        args,
        [tracked_buff_id, 1, raw_attr, per_layer, max_layers]
            if *tracked_buff_id > 0
                && AttrId::from_raw(*raw_attr).is_some()
                && *per_layer != 0
                && (*max_layers > 0 || *max_layers == -1)
    )
}

pub(crate) fn evaluated_attribute_delta(
    args: &[i32],
    source_uid: i64,
    buffs: &BuffManager,
) -> Option<(AttrId, i32)> {
    if !supports(args) {
        return None;
    }
    let [tracked_buff_id, _, raw_attr, per_layer, max_layers] = args else {
        return None;
    };
    let attr_id = AttrId::from_raw(*raw_attr)?;
    let layers = buffs
        .buff_id_or_type_amount(source_uid, *tracked_buff_id)
        .max(0);
    let capped = if *max_layers > 0 {
        layers.min(*max_layers)
    } else {
        layers
    };
    Some((attr_id, capped.saturating_mul(*per_layer)))
}

pub(crate) fn snapshotted_attribute_delta(
    act_id: i32,
    args: &[i32],
    params: &str,
) -> Option<(AttrId, i32)> {
    if !supports(args) {
        return None;
    }
    let [_, _, raw_attr, _, _] = args else {
        return None;
    };
    let attr_id = AttrId::from_raw(*raw_attr)?;
    Some((attr_id, read_value(params, act_id)?))
}

pub(crate) fn grant_params(
    act_id: i32,
    args: &[i32],
    source_uid: i64,
    buffs: &BuffManager,
) -> Option<String> {
    if !supports(args) {
        return None;
    }
    let [tracked_buff_id, _, _, per_layer, max_layers] = args else {
        return None;
    };
    let layers = buffs
        .buff_id_or_type_amount(source_uid, *tracked_buff_id)
        .max(0);
    let capped = if *max_layers > 0 {
        layers.min(*max_layers)
    } else {
        layers
    };
    let percent = (f64::from(*per_layer) / 10.0) * f64::from(capped);
    if percent.fract() == 0.0 {
        Some(format!("{act_id}#{percent:.1}"))
    } else {
        Some(format!("{act_id}#{percent}"))
    }
}

pub fn attribute_delta(feature: &ActiveBuffFeature, attr_id: AttrId, buffs: &BuffManager) -> i32 {
    let [act_id, _, 1, raw_attr, _, _] = feature.values.as_slice() else {
        return 0;
    };
    if AttrId::from_raw(*raw_attr) != Some(attr_id) {
        return 0;
    }
    buffs
        .act_common_params(feature.owner_uid, feature.buff_uid)
        .and_then(|params| read_value(params, *act_id))
        .unwrap_or_default()
}

fn read_value(params: &str, act_id: i32) -> Option<i32> {
    let (actual, percent) = params.split_once('#')?;
    if actual.parse::<i32>().ok()? != act_id {
        return None;
    }
    let (negative, unsigned) = match percent.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, percent),
    };
    let (whole, frac) = unsigned.split_once('.')?;
    if frac.is_empty() || !frac.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let whole = whole.parse::<i32>().ok().filter(|n| *n >= 0)?;
    let tenths = i32::from(frac.as_bytes()[0] - b'0');
    let round_up = i32::from(frac.as_bytes().get(1).is_some_and(|&digit| digit >= b'5'));
    let magnitude = whole
        .checked_mul(10)?
        .checked_add(tenths)?
        .checked_add(round_up)?;
    Some(if negative { -magnitude } else { magnitude })
}

#[cfg(test)]
mod tests;
