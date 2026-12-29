use super::*;

impl BuffManager {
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

    pub fn layer_halo_sync(&self) -> Vec<super::super::BuffSyncResult> {
        self.entities
            .iter()
            .flat_map(|entity| {
                self.buffs
                    .iter()
                    .filter(move |active| active.owner_uid == entity.uid)
                    .filter(|active| super::super::is_layer_halo_slave(&active.buff))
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
                    .map(|active| super::super::BuffSyncResult {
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

    pub(crate) fn is_layer_type(&self, buff_id: i32) -> bool {
        super::super::BuffDefinition::configured(self.catalog().game_data(), buff_id)
            .is_some_and(|definition| definition.is_layer_type())
    }

    pub fn direct_buff_addition(
        &self,
        change: &crate::engine::event::payload::BuffChangeEvent,
        is_changed: bool,
    ) -> Option<crate::engine::event::payload::DirectBuffAddition> {
        let is_direct = !self.is_fanout_instance(change.target_uid, change.buff_uid)
            && (!is_changed
                || (change.after_amount > change.before_amount
                    && !self.is_layer_type(change.buff_id)));
        is_direct.then_some(crate::engine::event::payload::DirectBuffAddition {
            target_uid: change.target_uid,
            buff_uid: change.buff_uid,
            buff_id: change.buff_id,
        })
    }

    pub(crate) fn command_owns_attribute_refresh_markers(&self, buff_id: i32) -> bool {
        super::super::BuffDefinition::configured(self.catalog().game_data(), buff_id)
            .is_some_and(|definition| definition.command_owns_attribute_refresh_markers())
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

    pub(crate) fn blocks_card(&self, owner_uid: i64, effect_tag: i32, is_big_skill: bool) -> bool {
        self.has_supported_feature(owner_uid, |feature| {
            feature
                .card_block
                .is_some_and(|rule| rule.blocks(effect_tag, is_big_skill))
        })
    }

    pub(crate) fn blocks_passive_rules(&self, owner_uid: i64) -> bool {
        self.has_supported_feature(owner_uid, |feature| feature.blocks_passive_rules)
    }

    pub(crate) fn blocks_ex_skill_gain(&self, owner_uid: i64) -> bool {
        self.has_supported_feature(owner_uid, |feature| feature.blocks_ex_skill_gain)
    }

    fn has_supported_feature(
        &self,
        owner_uid: i64,
        matches: impl Fn(&super::super::feature::ResolvedBuffFeature) -> bool,
    ) -> bool {
        self.buffs.iter().any(|active| {
            active.effective
                && active.owner_uid == owner_uid
                && active.definition.as_ref().is_some_and(|definition| {
                    definition
                        .features()
                        .iter()
                        .any(|feature| feature.arguments_supported && matches(feature))
                })
        })
    }

    pub(crate) fn has_granted_battle_tag(&self, owner_uid: i64, tag: i32) -> bool {
        self.buffs.iter().any(|active| {
            active.effective
                && active.owner_uid == owner_uid
                && active.definition.as_ref().is_some_and(|definition| {
                    definition.features().iter().any(|feature| {
                        feature.kind == Some(BuffActKind::GainBattleTag)
                            && feature.arguments_supported
                            && feature.values.get(1) == Some(&tag)
                    })
                })
        })
    }

    pub(crate) fn blocks_power_gain(&self, owner_uid: i64, power_id: i32) -> bool {
        self.buffs.iter().any(|active| {
            active.effective
                && active.owner_uid == owner_uid
                && active.definition.as_ref().is_some_and(|definition| {
                    definition.features().iter().any(|feature| {
                        feature.kind == Some(BuffActKind::PowerUnobtainable)
                            && feature.arguments_supported
                            && feature.values.get(1) == Some(&power_id)
                    })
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
            definition.replace_features_for_test(super::super::feature::resolve_features(raw));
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

    pub(crate) fn grant_inflicted_duration_delta(&self, hp: &HpManager, source_uid: i64) -> i32 {
        if hp.current(source_uid) <= 0 {
            return 0;
        }
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| active.owner_uid == source_uid)
            .filter_map(|active| active.definition.as_ref())
            .flat_map(BuffDefinition::features)
            .map(|feature| {
                crate::engine::skill::buff_act::buff_round_add::inflicted_duration_delta(
                    feature.kind,
                    &feature.values,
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

    pub fn remaining_duration(&self, owner_uid: i64, buff_uid: i64) -> Option<i32> {
        self.buffs
            .iter()
            .find(|active| active.owner_uid == owner_uid && active.buff.uid == Some(buff_uid))?
            .buff
            .duration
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
}
