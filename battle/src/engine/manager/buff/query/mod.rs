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
    pub(crate) fn has_force_field(&self, owner_uid: i64) -> bool {
        self.buffs
            .iter()
            .filter(|active| active.effective && active.owner_uid == owner_uid)
            .filter(|active| !super::is_layer_halo_slave(&active.buff))
            .filter_map(|active| active.buff.buff_id)
            .any(|buff_id| crate::engine::buff::halo::is_force_field(self.catalog(), buff_id))
    }

    pub fn buff_act_state(&self, owner_uid: i64, kind: BuffActKind) -> Option<(i32, &str)> {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .find_map(|active| {
                if active.owner_uid != owner_uid {
                    return None;
                }
                let act_id = active
                    .definition
                    .as_ref()?
                    .features()
                    .iter()
                    .find(|feature| feature.kind == Some(kind))?
                    .values
                    .first()
                    .copied()?;
                Some((act_id, active.buff.act_common_params.as_deref()?))
            })
    }

    pub(crate) fn act_common_params(&self, owner_uid: i64, buff_uid: i64) -> Option<&str> {
        self.buffs
            .iter()
            .find(|active| active.owner_uid == owner_uid && active.buff.uid == Some(buff_uid))?
            .buff
            .act_common_params
            .as_deref()
    }

    pub fn act_common_value(&self, owner_uid: i64, buff_uid: i64, act_id: i32) -> Option<i32> {
        let (actual_act_id, value) = self
            .act_common_params(owner_uid, buff_uid)?
            .split_once('#')?;
        (actual_act_id.parse::<i32>().ok()? == act_id)
            .then(|| value.parse::<i32>().ok())
            .flatten()
    }

    pub fn layer_halo_sync(&self) -> Vec<super::BuffSyncResult> {
        self.entities
            .iter()
            .flat_map(|entity| {
                self.buffs
                    .iter()
                    .filter(move |active| active.owner_uid == entity.uid)
                    .filter(|active| super::is_layer_halo_slave(&active.buff))
                    .filter(|active| {
                        active.definition.as_ref().is_some_and(|definition| {
                            definition.features().iter().any(|feature| {
                                feature.kind
                                    == Some(
                                        crate::engine::skill::buff_act::registry::BuffActKind::LayerMasterHalo,
                                    )
                            })
                        })
                    })
                    .map(|active| super::BuffSyncResult {
                        target_uid: active.owner_uid,
                        buff: active.buff.clone(),
                    })
            })
            .collect()
    }

    pub(crate) fn is_fanout_instance(&self, owner_uid: i64, buff_uid: i64) -> bool {
        self.buffs.iter().any(|active| {
            active.owner_uid == owner_uid
                && active.buff.uid == Some(buff_uid)
                && active.fanout_emitter_uid.is_some()
        })
    }

    pub(crate) fn command_owns_attribute_refresh_markers(&self, buff_id: i32) -> bool {
        super::BuffDefinition::configured(self.catalog().game_data(), buff_id)
            .is_some_and(|definition| definition.command_owns_attribute_refresh_markers())
    }

    pub(crate) fn has_status(&self, owner_uid: i64, status: BuffStatus) -> bool {
        self.buffs.iter().any(|active| {
            active.owner_uid == owner_uid
                && active
                    .definition
                    .as_ref()
                    .is_some_and(|definition| definition.status == status)
        })
    }

    pub(crate) fn has_active_status(&self, owner_uid: i64, status: BuffStatus) -> bool {
        self.buffs.iter().any(|active| {
            active.effective
                && active.owner_uid == owner_uid
                && active
                    .definition
                    .as_ref()
                    .is_some_and(|definition| definition.status == status)
        })
    }

    pub(crate) fn buffs_with_status(&self, owner_uid: i64, status: BuffStatus) -> Vec<(i32, i32)> {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| {
                active.owner_uid == owner_uid
                    && active
                        .definition
                        .as_ref()
                        .is_some_and(|definition| definition.status == status)
            })
            .filter_map(|active| {
                Some((
                    active.buff.buff_id?,
                    super::count_or_layer_from(&active.buff, active.definition.as_ref()),
                ))
            })
            .collect()
    }

    pub(crate) fn observes(&self, event: crate::engine::event::kind::EventKind) -> bool {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .any(|active| {
                active.definition.as_ref().is_some_and(|definition| {
                    definition.features().iter().any(|feature| {
                        feature.arguments_supported
                            && feature.values.first().is_some_and(|act_id| {
                                crate::engine::skill::buff_act::registry::subscribes_to_event(
                                    *act_id,
                                    &feature.act_type,
                                    feature.effect_time,
                                    event,
                                )
                            })
                    })
                })
            })
    }

    pub fn buff_act_carrier(&self, owner_uid: i64, kind: BuffActKind) -> Option<(i64, i32, i32)> {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .find_map(|active| {
                let feature = active
                    .definition
                    .as_ref()?
                    .features()
                    .iter()
                    .find(|feature| feature.kind == Some(kind))?;
                Some((active.buff.uid?, *feature.values.first()?, active.team_type))
                    .filter(|_| active.owner_uid == owner_uid)
            })
    }

    pub fn has_buff_act_kind(&self, owner_uid: i64, kind: BuffActKind) -> bool {
        self.buffs.iter().any(|active| {
            active.effective
                && active.owner_uid == owner_uid
                && active.definition.as_ref().is_some_and(|definition| {
                    definition
                        .features()
                        .iter()
                        .any(|feature| feature.kind == Some(kind) && feature.arguments_supported)
                })
        })
    }

    pub(crate) fn buff_has_act(&self, owner_uid: i64, buff_uid: i64, kind: BuffActKind) -> bool {
        self.buffs.iter().any(|active| {
            active.effective
                && active.owner_uid == owner_uid
                && active.buff.uid == Some(buff_uid)
                && active.definition.as_ref().is_some_and(|definition| {
                    definition
                        .features()
                        .iter()
                        .any(|feature| feature.kind == Some(kind) && feature.arguments_supported)
                })
        })
    }

    pub(crate) fn active_act_definitions(
        &self,
        owner_uid: i64,
    ) -> impl Iterator<Item = &'static crate::engine::skill::buff_act::registry::BuffActDefinition> + '_
    {
        self.buffs
            .iter()
            .filter(move |active| active.effective && active.owner_uid == owner_uid)
            .filter_map(|active| active.definition.as_ref())
            .flat_map(|definition| definition.features())
            .filter(|feature| feature.arguments_supported)
            .filter_map(|feature| {
                crate::engine::skill::buff_act::registry::find(
                    *feature.values.first()?,
                    &feature.act_type,
                )
            })
    }

    #[cfg(test)]
    pub(crate) fn replace_buff_features_for_test(&mut self, owner_uid: i64, raw: &str) {
        if let Some(definition) = self
            .buffs
            .iter_mut()
            .find(|active| active.owner_uid == owner_uid)
            .and_then(|active| active.definition.as_mut())
        {
            definition.replace_features_for_test(super::feature::resolve_features(raw));
        }
    }

    pub fn buff_act_source_uid(&self, owner_uid: i64, kind: BuffActKind) -> Option<i64> {
        self.buffs.iter().find_map(|active| {
            (active.effective
                && active.owner_uid == owner_uid
                && active.definition.as_ref().is_some_and(|definition| {
                    definition
                        .features()
                        .iter()
                        .any(|feature| feature.kind == Some(kind) && feature.arguments_supported)
                }))
            .then_some(active.buff.from_uid)
            .flatten()
            .filter(|source_uid| *source_uid != 0)
        })
    }

    pub fn buff_act_scalar(&self, owner_uid: i64, kind: BuffActKind) -> i32 {
        self.buff_act_argument_scalar(owner_uid, kind, 0)
    }

    pub fn buff_act_argument_scalar(
        &self,
        owner_uid: i64,
        kind: BuffActKind,
        argument: usize,
    ) -> i32 {
        self.buff_act_argument_by_instance(owner_uid, kind, argument)
            .map(|(_, value)| value)
            .sum()
    }

    pub(crate) fn buff_act_argument_by_instance(
        &self,
        owner_uid: i64,
        kind: BuffActKind,
        argument: usize,
    ) -> impl Iterator<Item = (Option<i64>, i32)> + '_ {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(move |active| active.owner_uid == owner_uid)
            .filter_map(move |active| {
                let definition = active.definition.as_ref()?;
                let amount = count_or_layer_from(&active.buff, active.definition.as_ref()).max(1);
                let value = definition
                    .features()
                    .iter()
                    .filter(|feature| feature.kind == Some(kind) && feature.arguments_supported)
                    .filter_map(|feature| feature.values.get(argument.saturating_add(1)))
                    .map(|value| value.saturating_mul(amount))
                    .sum::<i32>();
                (value != 0).then_some((active.buff.uid, value))
            })
    }

    pub(crate) fn grant_duration_delta(
        &self,
        hp: &HpManager,
        owner_uid: i64,
        status: BuffStatus,
    ) -> i32 {
        if hp.current(owner_uid) <= 0 {
            return 0;
        }
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| active.owner_uid == owner_uid)
            .filter_map(|active| active.definition.as_ref())
            .flat_map(BuffDefinition::features)
            .map(|feature| {
                crate::engine::skill::buff_act::buff_round_add::duration_delta(
                    feature.kind,
                    &feature.values,
                    status,
                )
            })
            .sum()
    }

    pub(crate) fn grant_type_duration_delta(
        &self,
        hp: &HpManager,
        source_uid: i64,
        type_id: i32,
    ) -> i32 {
        if hp.current(source_uid) <= 0 {
            return 0;
        }
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| active.owner_uid == source_uid)
            .filter_map(|active| {
                let amount = count_or_layer_from(&active.buff, active.definition.as_ref()).max(1);
                active.definition.as_ref().map(|definition| {
                    definition
                        .features()
                        .iter()
                        .map(|feature| {
                            crate::engine::skill::buff_act::buff_round_add::type_duration_delta(
                                feature.kind,
                                &feature.values,
                                type_id,
                            )
                            .saturating_mul(amount)
                        })
                        .sum::<i32>()
                })
            })
            .sum()
    }

    pub fn buff_act_amount(&self, owner_uid: i64, kind: BuffActKind) -> i32 {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| active.owner_uid == owner_uid)
            .filter(|active| {
                active.definition.as_ref().is_some_and(|definition| {
                    definition
                        .features()
                        .iter()
                        .any(|feature| feature.kind == Some(kind))
                })
            })
            .map(|active| count_or_layer_from(&active.buff, active.definition.as_ref()).max(1))
            .sum()
    }

    pub fn buff_act_value(&self, owner_uid: i64, kind: BuffActKind) -> i32 {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| active.owner_uid == owner_uid)
            .filter_map(|active| {
                let buff_uid = active.buff.uid?;
                active
                    .definition
                    .as_ref()?
                    .features()
                    .iter()
                    .find_map(|feature| {
                        (feature.kind == Some(kind)).then(|| {
                            feature
                                .values
                                .first()
                                .map(|act_id| self.act_value(buff_uid, *act_id))
                                .unwrap_or_default()
                        })
                    })
            })
            .sum()
    }

    pub fn duration_stage(&self, owner_uid: i64, buff_uid: i64) -> Option<i32> {
        self.buffs
            .iter()
            .find(|active| active.owner_uid == owner_uid && active.buff.uid == Some(buff_uid))?
            .definition
            .as_ref()
            .map(|definition| definition.take_stage)
    }

    pub fn lost_life_floor_permille(&self, owner_uid: i64) -> i32 {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| active.owner_uid == owner_uid)
            .filter_map(|active| active.definition.as_ref())
            .flat_map(BuffDefinition::features)
            .filter(|feature| {
                feature.arguments_supported
                    && feature.kind
                        == Some(crate::engine::skill::buff_act::registry::BuffActKind::BanLostLife)
            })
            .filter_map(|feature| feature.values.get(1).copied())
            .max()
            .unwrap_or_default()
            .max(0)
    }

    pub fn special_count_outputs(&self, hp: &HpManager) -> Vec<SpecialCountOutput> {
        let mut outputs = Vec::new();
        for marker in self.buffs.iter().filter(|active| active.effective) {
            let count = special_count_value(marker.buff.act_common_params.as_deref());
            if marker.owner_uid == 0 || count <= 0 {
                continue;
            }
            let Some(channel) = marker
                .definition
                .as_ref()
                .and_then(|definition| {
                    definition
                        .features()
                        .iter()
                        .find(|feature| {
                            feature.values.first().is_some_and(|act_id| {
                                crate::engine::skill::buff_act::registry::kind(
                                    *act_id,
                                    &feature.act_type,
                                ) == Some(
                                    crate::engine::skill::buff_act::registry::BuffActKind::SpecialCountContinueChannelBuff,
                                )
                            })
                        })
                })
                .map(|feature| feature.values.as_slice())
            else {
                continue;
            };
            let [_, target_lane, output_buff_id, _] = channel else {
                continue;
            };
            let Some(output_definition) =
                BuffDefinition::configured(self.catalog().game_data(), *output_buff_id)
            else {
                continue;
            };
            let Some(output) = output_definition
                .features()
                .iter()
                .find(|feature| {
                    feature.values.first().is_some_and(|act_id| {
                        crate::engine::skill::buff_act::registry::kind(
                            *act_id,
                            &feature.act_type,
                        ) == Some(
                            crate::engine::skill::buff_act::registry::BuffActKind::AddAttrBySpecialCount,
                        )
                    })
                })
            else {
                continue;
            };
            let [output_act_id, _, base, per_count, marker_ids @ ..] = output.values.as_slice()
            else {
                continue;
            };
            let amount = *base + *per_count * self.special_count(marker.owner_uid, marker_ids);
            let team_type = marker.team_type;
            for target in self.entities.iter().filter(|target| {
                hp.current(target.uid) > 0
                    && match target_lane {
                        1 => target.team_type == team_type,
                        2 => target.team_type != team_type,
                        103 | 309 => target.uid == marker.owner_uid,
                        _ => false,
                    }
            }) {
                if self.buffs.iter().any(|active| {
                    active.effective
                        && active.owner_uid == target.uid
                        && active.buff.buff_id == Some(*output_buff_id)
                        && active.buff.from_uid == Some(marker.owner_uid)
                }) {
                    continue;
                }
                outputs.push(SpecialCountOutput {
                    source_uid: marker.owner_uid,
                    marker_buff_id: marker.buff.buff_id.unwrap_or_default(),
                    target_uid: target.uid,
                    output_buff_id: *output_buff_id,
                    output_act_id: *output_act_id,
                    amount,
                });
            }
        }
        outputs
    }

    pub fn special_count(&self, owner_uid: i64, marker_ids: &[i32]) -> i32 {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| {
                active.owner_uid == owner_uid
                    && marker_ids
                        .iter()
                        .any(|id| *id == active.type_id || active.buff.buff_id == Some(*id))
            })
            .map(|active| special_count_value(active.buff.act_common_params.as_deref()))
            .sum()
    }

    pub(crate) fn is_effective(&self, owner_uid: i64, buff_uid: i64) -> bool {
        self.buffs.iter().any(|active| {
            active.effective && active.owner_uid == owner_uid && active.buff.uid == Some(buff_uid)
        })
    }

    pub fn active_for(&self, uid: i64) -> impl Iterator<Item = &BuffInfo> {
        self.buffs
            .iter()
            .filter_map(move |active| (active.owner_uid == uid).then_some(&active.buff))
    }

    pub fn has_buff_id(&self, uid: i64, buff_id: i32) -> bool {
        self.active_for(uid)
            .any(|buff| buff.buff_id == Some(buff_id))
    }

    pub(crate) fn buff_family_carrier_uid(&self, uid: i64, buff_id: i32) -> Option<i64> {
        let incoming = BuffDefinition::configured(self.catalog().game_data(), buff_id);
        self.buffs
            .iter()
            .find(|active| {
                active.owner_uid == uid
                    && incoming.as_ref().map_or_else(
                        || active.buff.buff_id == Some(buff_id),
                        |incoming| {
                            if incoming.uses_shared_type_family() {
                                active.type_id == incoming.effective_type_id()
                                    && active
                                        .definition
                                        .as_ref()
                                        .is_some_and(BuffDefinition::uses_shared_type_family)
                            } else {
                                active.buff.buff_id == Some(buff_id)
                            }
                        },
                    )
            })
            .and_then(|active| active.buff.uid)
    }

    pub(crate) fn shield_carrier_uid(&self, owner_uid: i64) -> Option<i64> {
        self.buffs.iter().find_map(|active| {
            (active.owner_uid == owner_uid
                && active
                    .definition
                    .as_ref()
                    .is_some_and(|definition| definition.status == BuffStatus::Shield))
            .then_some(active.buff.uid)
            .flatten()
        })
    }

    pub fn has_buff_id_or_type(&self, uid: i64, buff_id_or_type_id: i32) -> bool {
        self.buffs.iter().any(|active| {
            active.owner_uid == uid
                && (active.buff.buff_id == Some(buff_id_or_type_id)
                    || active.type_id == buff_id_or_type_id)
        })
    }

    pub fn has_active_buff_id_or_type(&self, uid: i64, buff_id_or_type_id: i32) -> bool {
        self.buffs.iter().any(|active| {
            active.owner_uid == uid
                && (active.definition.as_ref().is_none_or(|definition| {
                    definition.duration <= 0 || active.buff.duration.unwrap_or_default() > 0
                }))
                && (active.buff.buff_id == Some(buff_id_or_type_id)
                    || active.type_id == buff_id_or_type_id)
        })
    }

    pub fn has_active_buff_id(&self, uid: i64, buff_id: i32) -> bool {
        self.buffs.iter().any(|active| {
            active.owner_uid == uid
                && active.definition.as_ref().is_none_or(|definition| {
                    definition.duration <= 0 || active.buff.duration.unwrap_or_default() > 0
                })
                && active.buff.buff_id == Some(buff_id)
        })
    }

    pub fn buff_id_amount(&self, uid: i64, buff_id: i32) -> i32 {
        self.buffs
            .iter()
            .filter(|active| {
                active.effective && active.owner_uid == uid && active.buff.buff_id == Some(buff_id)
            })
            .map(|active| count_or_layer_from(&active.buff, active.definition.as_ref()))
            .sum()
    }

    pub fn buff_id_or_type_amount(&self, uid: i64, buff_id_or_type_id: i32) -> i32 {
        self.buffs
            .iter()
            .filter(|active| {
                active.effective
                    && active.owner_uid == uid
                    && (active.buff.buff_id == Some(buff_id_or_type_id)
                        || active.type_id == buff_id_or_type_id)
            })
            .map(|active| count_or_layer_from(&active.buff, active.definition.as_ref()))
            .sum()
    }

    pub fn buff_id_or_type_uid(&self, uid: i64, buff_id_or_type_id: i32) -> Option<i64> {
        self.buffs
            .iter()
            .find(|active| {
                active.owner_uid == uid
                    && (active.buff.buff_id == Some(buff_id_or_type_id)
                        || active.type_id == buff_id_or_type_id)
            })
            .and_then(|active| active.buff.uid)
    }

    pub fn buff_id_uid(&self, uid: i64, buff_id: i32) -> Option<i64> {
        self.buffs
            .iter()
            .find(|active| active.owner_uid == uid && active.buff.buff_id == Some(buff_id))
            .and_then(|active| active.buff.uid)
    }

    pub fn stack_limit(&self, buff_id: i32) -> i32 {
        self.try_catalog()
            .or_else(crate::catalog::BattleCatalog::try_global)
            .and_then(|catalog| BuffDefinition::configured(catalog.game_data(), buff_id))
            .map(|definition| definition.stack_max_layer())
            .unwrap_or_default()
    }

    pub fn grant_overflow(
        &self,
        source_uid: i64,
        target_uid: i64,
        buff_id: i32,
        amount: i32,
    ) -> i32 {
        let Some(definition) = self
            .try_catalog()
            .or_else(crate::catalog::BattleCatalog::try_global)
            .and_then(|catalog| BuffDefinition::configured(catalog.game_data(), buff_id))
        else {
            return 0;
        };
        let limit =
            self.grant_stack_limit(BuffRoute::new(source_uid, target_uid, buff_id), &definition);
        if limit <= 0 {
            return 0;
        }
        self.buff_id_amount(target_uid, buff_id)
            .saturating_add(amount.max(0))
            .saturating_sub(limit)
    }

    pub fn buff_type_amount(&self, uid: i64, type_id: i32) -> i32 {
        self.buffs
            .iter()
            .filter(|active| {
                active.effective && active.owner_uid == uid && active.type_id == type_id
            })
            .map(|active| count_or_layer_from(&active.buff, active.definition.as_ref()))
            .sum()
    }

    pub fn buff_group_type_count(&self, uid: i64, group_ids: &[i32]) -> i32 {
        let mut type_ids = Vec::new();
        for active in self.buffs.iter().filter(|active| {
            active.effective
                && active.owner_uid == uid
                && active
                    .definition
                    .as_ref()
                    .is_some_and(|definition| group_ids.contains(&definition.group))
        }) {
            if !type_ids.contains(&active.type_id) {
                type_ids.push(active.type_id);
            }
        }
        type_ids.len() as i32
    }

    pub fn buff_group_amount(&self, uid: i64, group_id: i32) -> i32 {
        self.buffs
            .iter()
            .filter(|active| {
                active.effective
                    && active.owner_uid == uid
                    && active
                        .definition
                        .as_ref()
                        .is_some_and(|definition| definition.group == group_id)
            })
            .map(|active| count_or_layer_from(&active.buff, active.definition.as_ref()))
            .sum()
    }

    pub fn buff_status_count(&self, uid: i64, status_ids: &[i32]) -> i32 {
        self.buffs
            .iter()
            .filter(|active| {
                active.effective
                    && active.owner_uid == uid
                    && active.definition.as_ref().is_some_and(|definition| {
                        status_ids
                            .iter()
                            .any(|status_id| definition.matches_type_category(*status_id))
                    })
            })
            .count() as i32
    }

    pub fn visible_buff_status_type_count(&self, uid: i64, status_ids: &[i32]) -> i32 {
        let mut type_ids = Vec::new();
        for active in self.buffs.iter().filter(|active| {
            active.effective
                && active.owner_uid == uid
                && active.definition.as_ref().is_some_and(|definition| {
                    definition.is_visible() && status_ids.contains(&definition.status_id)
                })
        }) {
            if !type_ids.contains(&active.type_id) {
                type_ids.push(active.type_id);
            }
        }
        type_ids.len() as i32
    }

    pub fn visible_stacked_status_type_count(&self, uid: i64, status_ids: &[i32]) -> i32 {
        let mut type_amounts = HashMap::new();
        for (active, definition) in self.buffs.iter().filter_map(|active| {
            let definition = active.definition.as_ref()?;
            (active.effective
                && active.owner_uid == uid
                && definition.is_visible()
                && status_ids.contains(&definition.status_id))
            .then_some((active, definition))
        }) {
            let amount = if definition.counts_stacked_layers_in_conditions() {
                active.buff.layer.unwrap_or(1).max(1)
            } else {
                1
            };
            let entry = type_amounts.entry(active.type_id).or_insert(0);
            if definition.counts_stacked_layers_in_conditions() {
                *entry += amount;
            } else {
                *entry = 1;
            }
        }
        type_amounts.values().sum()
    }

    pub fn team_buff_status_type_count(&self, uids: &[i64], status_ids: &[i32]) -> i32 {
        let mut type_ids = Vec::new();
        for active in self.buffs.iter().filter(|active| {
            active.effective
                && uids.contains(&active.owner_uid)
                && active.definition.as_ref().is_some_and(|definition| {
                    status_ids
                        .iter()
                        .any(|status_id| definition.matches_type_category(*status_id))
                })
        }) {
            if !type_ids.contains(&active.type_id) {
                type_ids.push(active.type_id);
            }
        }
        type_ids.len() as i32
    }

    pub fn buff_act_type_count(&self, uids: &[i64], kind: BuffActKind) -> i32 {
        let mut type_ids = Vec::new();
        for active in self.buffs.iter().filter(|active| {
            active.effective
                && uids.contains(&active.owner_uid)
                && active.definition.as_ref().is_some_and(|definition| {
                    (!definition.has_effect_count() || active.buff.count.unwrap_or_default() > 0)
                        && definition.features().iter().any(|feature| {
                            feature.arguments_supported && feature.kind == Some(kind)
                        })
                })
        }) {
            if !type_ids.contains(&active.type_id) {
                type_ids.push(active.type_id);
            }
        }
        type_ids.len() as i32
    }

    pub fn buff_type_layer(&self, uid: i64, type_id: i32) -> i32 {
        self.buffs
            .iter()
            .filter(|active| {
                active.effective && active.owner_uid == uid && active.type_id == type_id
            })
            .map(stack_layer)
            .sum()
    }

    pub(crate) fn instance_layers(&self, owner_uid: i64, buff_uid: i64) -> i32 {
        self.buffs
            .iter()
            .find(|active| {
                active.effective
                    && active.owner_uid == owner_uid
                    && active.buff.uid == Some(buff_uid)
            })
            .map_or(0, |active| {
                if active
                    .definition
                    .as_ref()
                    .is_some_and(super::BuffDefinition::uses_stack_layer)
                {
                    stack_layer(active).max(0)
                } else {
                    1
                }
            })
    }

    pub(crate) fn id_or_type_layer(&self, uid: i64, id: i32) -> i32 {
        self.id_or_type_layers(uid, id).sum()
    }

    pub fn max_id_or_type_layer(&self, uid: i64, id: i32) -> i32 {
        self.id_or_type_layers(uid, id).max().unwrap_or_default()
    }

    fn id_or_type_layers(&self, uid: i64, id: i32) -> impl Iterator<Item = i32> + '_ {
        self.buffs
            .iter()
            .filter(move |active| {
                active.effective
                    && active.owner_uid == uid
                    && (active.type_id == id || active.buff.buff_id == Some(id))
            })
            .map(stack_layer)
    }

    pub fn attribute_delta(&self, uid: i64, attr_id: AttrId) -> i32 {
        self.attribute_delta_for(uid, attr_id, false)
    }

    pub(crate) fn conduit_attribute_delta(&self, uid: i64, attr_id: AttrId) -> i32 {
        self.attribute_delta_for(uid, attr_id, true)
    }

    fn attribute_delta_for(&self, uid: i64, attr_id: AttrId, conduit_attack: bool) -> i32 {
        use crate::engine::skill::buff_act::{rouge2_attr_to_role, rouge2_relic_might};

        let team_type = self.team_type(uid);
        let deltas = || {
            let own = self
                .buffs
                .iter()
                .filter(|active| active.effective && active.owner_uid == uid)
                .filter_map(|active| {
                    let definition = active.definition.as_ref()?;
                    let delta = definition
                        .attribute_deltas()
                        .iter()
                        .filter_map(|(actual, value)| (*actual == attr_id).then_some(*value))
                        .sum::<i32>()
                        * attribute_amount(&active.buff, active.definition.as_ref())
                        + definition
                            .features()
                            .iter()
                            .filter(|feature| {
                                feature.kind == Some(BuffActKind::AttrAndLayerAttr)
                            })
                            .map(|feature| {
                                crate::engine::skill::buff_act::attr_and_layer_attr::attribute_delta(
                                    &feature.values,
                                    active.buff.layer.unwrap_or_default(),
                                    attr_id,
                                )
                            })
                            .sum::<i32>()
                        + definition
                            .features()
                            .iter()
                            .filter(|feature| feature.arguments_supported)
                            .map(|feature| {
                                let values = &feature.values;
                                match feature.kind {
                                    Some(BuffActKind::Rouge2AttrToRole) if conduit_attack => {
                                        rouge2_attr_to_role::conduit_attribute_delta(
                                            values, attr_id, self,
                                        )
                                    }
                                    Some(BuffActKind::Rouge2AttrToRole) => {
                                        rouge2_attr_to_role::attribute_delta(values, attr_id, self)
                                    }
                                    Some(BuffActKind::Rouge2RelicMight) => {
                                        rouge2_relic_might::attribute_delta(values, attr_id, self)
                                    }
                                    _ => 0,
                                }
                            })
                            .sum::<i32>();
                    (delta != 0).then_some((active.buff.buff_id.unwrap_or_default(), delta))
                });
            let team = self
                .buffs
                .iter()
                .filter(|active| active.effective && Some(active.team_type) == team_type)
                .filter_map(|active| {
                    let buff_uid = active.buff.uid?;
                    let delta = active
                        .definition
                        .as_ref()?
                        .features()
                        .iter()
                        .filter(|feature| {
                            feature.kind
                                == Some(BuffActKind::TeamExElectricTransConsumeValueAttr)
                        })
                        .filter_map(|feature| {
                            let [act_id, args @ ..] = feature.values.as_slice() else {
                                return None;
                            };
                            let rule =
                                crate::engine::skill::buff_act::electric_transform::team_attribute_rule(
                                    args,
                                )?;
                            let dynamic = if rule.dynamic_attr == attr_id {
                                self.grant_value(buff_uid, *act_id).unwrap_or_default()
                            } else {
                                0
                            };
                            let fixed = if rule.fixed_attr == attr_id {
                                rule.fixed_value
                            } else {
                                0
                            };
                            Some(dynamic.saturating_add(fixed))
                        })
                        .sum::<i32>()
                        * attribute_amount(&active.buff, active.definition.as_ref());
                    (delta != 0).then_some((active.buff.buff_id.unwrap_or_default(), delta))
                });
            own.chain(team)
        };
        if attr_id == AttrId::DmgBonus
            && crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage)
        {
            let parts = deltas().collect::<Vec<_>>();
            if !parts.is_empty() {
                eprintln!("buff attribute source={uid} attr={attr_id:?} parts={parts:?}");
            }
            return parts.into_iter().map(|(_, delta)| delta).sum();
        }
        deltas().map(|(_, delta)| delta).sum()
    }

    pub fn fixed_attribute_value(&self, buff_uid: i64, attr_id: AttrId) -> Option<i32> {
        let active = self
            .buffs
            .iter()
            .find(|active| active.effective && active.buff.uid == Some(buff_uid))?;
        fixed_attribute_value(active, attr_id)
    }

    pub fn fixed_attribute_delta(&self, uid: i64, attr_id: AttrId) -> i32 {
        let one_way = self
            .buffs
            .iter()
            .filter(|active| active.effective && active.owner_uid == uid)
            .filter(|active| {
                active.definition.as_ref().is_some_and(|definition| {
                    definition.features().iter().any(|feature| {
                        feature.arguments_supported
                            && feature.kind == Some(BuffActKind::EachChangeAttrOneWay)
                            && feature.values.get(1).copied() == Some(attr_id.id())
                    })
                })
            })
            .filter_map(|active| self.fixed_attribute_value(active.buff.uid?, attr_id))
            .fold(0, i32::saturating_add);
        let after_add = self
            .buffs
            .iter()
            .filter(|active| active.effective && active.owner_uid == uid)
            .filter_map(|active| {
                fixed_attribute_value_for(
                    active,
                    BuffActKind::EachChangeAttrOneWayAfterAdd,
                    2,
                    attr_id,
                )
            })
            .fold(0, i32::saturating_add);
        let each_change = self
            .buffs
            .iter()
            .filter(|active| active.effective)
            .filter_map(|active| {
                let buff_uid = active.buff.uid?;
                let amount = attribute_amount(&active.buff, active.definition.as_ref());
                active
                    .definition
                    .as_ref()?
                    .features()
                    .iter()
                    .any(|feature| {
                        feature.arguments_supported
                            && feature.kind == Some(BuffActKind::EachChangeAttr)
                    })
                    .then(|| {
                        crate::engine::skill::buff_act::each_change_attr::attribute_delta(
                            buff_uid, uid, amount, attr_id, self,
                        )
                    })
            })
            .fold(0, i32::saturating_add);
        one_way
            .saturating_add(after_add)
            .saturating_add(each_change)
    }

    pub fn configured_attribute_deltas(buff_id: i32) -> Vec<(AttrId, i32)> {
        BuffDefinition::get(buff_id)
            .map(|definition| definition.attribute_deltas().to_vec())
            .unwrap_or_default()
    }

    pub fn configured_accepts_explicit_grant_amount(buff_id: i32) -> bool {
        BuffDefinition::get(buff_id)
            .is_some_and(|definition| definition.accepts_explicit_grant_amount())
    }

    pub fn has_buff_type(&self, uid: i64, type_id: i32) -> bool {
        self.has_buff_id_or_type(uid, type_id)
    }

    pub fn team_type(&self, uid: i64) -> Option<i32> {
        match uid {
            crate::engine::fight::rules::ATTACKER_SIDE_UID
            | crate::engine::manager::emitter::UID => Some(1),
            crate::engine::fight::rules::DEFENDER_SIDE_UID => Some(2),
            _ => self.team_types.get(&uid).copied(),
        }
    }

    pub fn alive_team_types(&self, hp: &HpManager) -> Vec<i32> {
        let mut teams = Vec::new();
        for entity in &self.entities {
            if hp.current(entity.uid) > 0 && !teams.contains(&entity.team_type) {
                teams.push(entity.team_type);
            }
        }
        teams
    }

    pub fn alive_team_uids(&self, team_type: i32, hp: &HpManager) -> Vec<i64> {
        self.entities
            .iter()
            .filter(|entity| entity.team_type == team_type && hp.current(entity.uid) > 0)
            .map(|entity| entity.uid)
            .collect()
    }

    pub fn active_features(&self, hp: &HpManager) -> Vec<ActiveBuffFeature> {
        self.active_features_where(hp, |_, _, _| true)
    }

    pub(crate) fn active_features_where(
        &self,
        hp: &HpManager,
        accepts: impl Fn(Option<i32>, &str, i32) -> bool,
    ) -> Vec<ActiveBuffFeature> {
        let mut features = Vec::new();
        let materialized = std::cell::OnceCell::new();
        for active in self.buffs.iter().filter(|active| active.effective) {
            let owner_uid = active.owner_uid;
            let source_uid = active.buff.from_uid.unwrap_or_default();
            let root_buff_id = active.buff.buff_id.unwrap_or_default();
            extend_active_features(
                Some(self.catalog().game_data()),
                (owner_uid, active.team_type, hp.current(owner_uid) > 0),
                &active.buff,
                active.definition.as_ref(),
                &|buff_id, feature| {
                    accepts(
                        feature.values.first().copied(),
                        &feature.act_type,
                        feature.effect_time,
                    ) && (buff_id == root_buff_id
                        || !materialized
                            .get_or_init(|| {
                                self.buffs
                                    .iter()
                                    .filter(|active| active.effective)
                                    .filter_map(|active| {
                                        Some((
                                            active.owner_uid,
                                            active.buff.from_uid.unwrap_or_default(),
                                            active.buff.buff_id?,
                                        ))
                                    })
                                    .collect::<std::collections::HashSet<_>>()
                            })
                            .contains(&(owner_uid, source_uid, buff_id)))
                },
                &mut features,
            );
        }
        features
    }

    pub fn detonation_features(
        &self,
        hp: &HpManager,
        owner_uid: i64,
        selectors: &[i32],
        include_poison: bool,
    ) -> Vec<ActiveBuffFeature> {
        self.buffs
            .iter()
            .filter(|active| active.owner_uid == owner_uid)
            .flat_map(|active| {
                let selected = selectors.iter().any(|selector| {
                    *selector == active.type_id || active.buff.buff_id == Some(*selector)
                });
                active_feature(
                    Some(self.catalog().game_data()),
                    active.owner_uid,
                    active.team_type,
                    hp.current(active.owner_uid) > 0,
                    &active.buff,
                    active.definition.as_ref(),
                )
                .into_iter()
                .filter(move |feature| {
                    selected
                        || (include_poison
                            && crate::engine::skill::buff_act::is_kind(
                                feature,
                                crate::engine::skill::buff_act::registry::BuffActKind::Poison,
                            ))
                })
            })
            .collect()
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

    pub(crate) fn definition_features(&self, buff_id: i32) -> Vec<ActiveBuffFeature> {
        let Some(catalog) = self
            .try_catalog()
            .or_else(crate::catalog::BattleCatalog::try_global)
        else {
            return Vec::new();
        };
        let game = catalog.game_data();
        let definition = BuffDefinition::configured(game, buff_id);
        configured_features(Some(game), buff_id, definition.as_ref())
    }

    pub(crate) fn each_change_attr_sources(&self) -> Vec<(i64, i32, i64, i64)> {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| {
                active.definition.as_ref().is_some_and(|definition| {
                    definition.features().iter().any(|feature| {
                        feature.arguments_supported
                            && feature.kind == Some(BuffActKind::EachChangeAttr)
                    })
                })
            })
            .filter_map(|active| {
                Some((
                    active.buff.uid?,
                    active.buff.buff_id?,
                    active.buff.from_uid.unwrap_or(active.owner_uid),
                    active.owner_uid,
                ))
            })
            .collect()
    }

    pub fn passive_skill_links_for(&self, uid: i64) -> Vec<BuffPassiveSkillLink> {
        self.buffs
            .iter()
            .filter(|active| active.owner_uid == uid)
            .flat_map(|active| self.passive_skill_links_for_buff(active))
            .collect()
    }

    pub fn passive_skill_links(&self) -> Vec<BuffPassiveSkillLink> {
        self.buffs
            .iter()
            .flat_map(|active| self.passive_skill_links_for_buff(active))
            .collect()
    }

    fn passive_skill_links_for_buff(&self, active: &ActiveBuff) -> Vec<BuffPassiveSkillLink> {
        let amount = count_or_layer_from(&active.buff, active.definition.as_ref());
        active
            .definition
            .as_ref()
            .map(|definition| {
                passive_skill_links(
                    Some(self.catalog().game_data()),
                    active.owner_uid,
                    definition.features(),
                    amount,
                )
            })
            .unwrap_or_default()
    }

    pub fn static_power_max_adds(&self) -> Vec<BuffPowerMaxAdd> {
        self.buffs
            .iter()
            .flat_map(|active| {
                let amount = count_or_layer_from(&active.buff, active.definition.as_ref());
                active
                    .definition
                    .as_ref()
                    .map(|definition| {
                        power_max_add(
                            active.owner_uid,
                            &active.buff,
                            definition.features(),
                            amount,
                        )
                    })
                    .unwrap_or_default()
            })
            .collect()
    }

    pub fn static_hp_max_add_rates(&self) -> Vec<BuffHpMaxAddRate> {
        self.buffs
            .iter()
            .flat_map(|active| {
                let amount = count_or_layer_from(&active.buff, active.definition.as_ref());
                active
                    .definition
                    .as_ref()
                    .map(|definition| {
                        hp_max_add_rate(
                            active.owner_uid,
                            &active.buff,
                            definition.features(),
                            amount,
                        )
                    })
                    .unwrap_or_default()
            })
            .collect()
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

fn stack_layer(active: &super::ActiveBuff) -> i32 {
    if active
        .definition
        .as_ref()
        .is_some_and(super::BuffDefinition::stacks_as_copies)
    {
        1
    } else {
        active.buff.layer.unwrap_or_default()
    }
}

impl BuffManager {
    pub(crate) fn configured_attr_hp_permille(&self, buff_id: i32) -> Option<i32> {
        BuffDefinition::configured(self.catalog().game_data(), buff_id)?
            .features()
            .iter()
            .find_map(|feature| {
                (feature.arguments_supported
                    && feature.kind == Some(BuffActKind::Attr)
                    && feature.values.get(1).copied() == Some(AttrId::Hp.id()))
                .then(|| feature.values.get(2).copied())
                .flatten()
            })
    }
}
