use sonettobuf::BuffInfo;

use crate::engine::entity::attr::AttrId;

const RESISTANCES_ATTR_ACT_ID: i32 = 807;

fn is_resistance_attr(attr_id: AttrId) -> bool {
    matches!(
        attr_id,
        AttrId::DazeResistance
            | AttrId::SleepResistance
            | AttrId::PetrifyResistance
            | AttrId::FreezeResistance
            | AttrId::DisarmResistance
            | AttrId::SilenceResistance
            | AttrId::SealResistance
            | AttrId::TaciturnResistance
            | AttrId::MoxieDownResistance
            | AttrId::StressUpResistance
            | AttrId::CharmResistance
            | AttrId::ControlResilience
            | AttrId::MoxieDownResilience
    )
}

pub fn supports(args: &[i32]) -> bool {
    match args {
        [0, 0] => true,
        [raw_attr, value] => {
            *value != 0 && AttrId::from_raw(*raw_attr).is_some_and(is_resistance_attr)
        }
        _ => false,
    }
}

pub fn attribute_delta(values: &[i32], buff: &BuffInfo, attr_id: AttrId) -> i32 {
    if !is_resistance_attr(attr_id) {
        return 0;
    }
    match values {
        [RESISTANCES_ATTR_ACT_ID, 0, 0] => {
            let Some(params) = buff.act_common_params.as_deref() else {
                return 0;
            };
            let mut parts = params
                .split('#')
                .filter_map(|part| part.parse::<i32>().ok());
            match (parts.next(), parts.next(), parts.next(), parts.next()) {
                (Some(RESISTANCES_ATTR_ACT_ID), Some(raw_attr), Some(value), None)
                    if AttrId::from_raw(raw_attr) == Some(attr_id) =>
                {
                    value
                }
                _ => 0,
            }
        }
        [RESISTANCES_ATTR_ACT_ID, raw_attr, value]
            if AttrId::from_raw(*raw_attr) == Some(attr_id) =>
        {
            *value
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests;
