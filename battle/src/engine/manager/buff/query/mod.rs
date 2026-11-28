mod replacement;

use super::feature::extend_active_features;
use super::update::special_count_value;
use super::*;
use crate::engine::skill::buff_act::registry::BuffActKind;

pub(super) fn fixed_attribute_value(active: &ActiveBuff, attr_id: AttrId) -> Option<i32> {
    fixed_attribute_value_for(active, BuffActKind::EachChangeAttrOneWay, 1, attr_id)
}

fn fixed_attribute_value_for(
    active: &ActiveBuff,
    kind: BuffActKind,
    attr_index: usize,
    attr_id: AttrId,
) -> Option<i32> {
    let act_id = active
        .definition
        .as_ref()?
        .features()
        .iter()
        .find_map(|feature| {
            (feature.arguments_supported
                && feature.kind == Some(kind)
                && feature.values.get(attr_index).copied() == Some(attr_id.id()))
            .then(|| feature.values.first().copied())
            .flatten()
        })?;
    active
        .buff
        .act_info
        .iter()
        .filter(|info| info.act_id == Some(act_id))
        .filter_map(|info| info.str_param.as_deref()?.split_once('#'))
        .find_map(|(raw_attr, value)| {
            (raw_attr.parse::<i32>().ok() == Some(attr_id.id()))
                .then(|| value.parse::<i32>().ok())
                .flatten()
        })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialCountOutput {
    pub source_uid: i64,
    pub marker_buff_id: i32,
    pub target_uid: i64,
    pub output_buff_id: i32,
    pub output_act_id: i32,
    pub amount: i32,
}

impl BuffManager {
    pub fn fixed_attribute_value(&self, buff_uid: i64, attr_id: AttrId) -> Option<i32> {
        let active = self
            .buffs
            .iter()
            .find(|active| active.effective && active.buff.uid == Some(buff_uid))?;
        fixed_attribute_value(active, attr_id)
    }

    pub fn configured_features(buff_id: i32) -> Vec<ActiveBuffFeature> {
        let definition = BuffDefinition::get(buff_id);
        configured_features(
            crate::catalog::BattleCatalog::try_global()
                .map(crate::catalog::BattleCatalog::game_data),
            buff_id,
            definition.as_ref(),
        )
    }
}

fn configured_features(
    game: Option<&config::GameDB>,
    buff_id: i32,
    definition: Option<&BuffDefinition>,
) -> Vec<ActiveBuffFeature> {
    active_feature(
        game,
        0,
        0,
        true,
        &BuffInfo {
            buff_id: Some(buff_id),
            count: Some(1),
            layer: Some(1),
            ..Default::default()
        },
        definition,
    )
}

#[cfg(test)]
mod tests;

mod act;
mod attribute;
mod features;
mod presence;
mod special_count;
