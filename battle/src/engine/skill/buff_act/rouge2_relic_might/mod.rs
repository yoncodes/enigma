use crate::engine::{entity::attr::AttrId, manager::buff::BuffManager};

pub fn supports(args: &[i32]) -> bool {
    matches!(
        args,
        [attr, 12]
            if matches!(AttrId::from_raw(*attr), Some(AttrId::IncantationMight | AttrId::UltimateMight))
    )
}

pub(crate) fn attribute_delta(values: &[i32], attr_id: AttrId, buffs: &BuffManager) -> i32 {
    let [_, attr, multiplier] = values else {
        return 0;
    };
    if AttrId::from_raw(*attr) != Some(attr_id) {
        return 0;
    }
    buffs
        .recommended_mode_total()
        .checked_mul(*multiplier)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
