use super::*;

impl BuffManager {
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
                                    Some(BuffActKind::BeAttackAttributeAccrual) => {
                                        crate::engine::skill::buff_act::be_attack_attribute_accrual::attribute_delta(
                                            values, &active.buff, attr_id,
                                        )
                                    }
                                    Some(BuffActKind::AttrByLayer) => {
                                        crate::engine::skill::buff_act::attr_by_layer::attribute_delta(
                                            values,
                                            active.buff.layer.unwrap_or_default(),
                                            attr_id,
                                        )
                                    }
                                    Some(BuffActKind::FixAttrAddFrom) => {
                                        crate::engine::skill::buff_act::fix_attr_add_from::holder_rate(
                                            values, attr_id,
                                        )
                                    }
                                    Some(BuffActKind::ResistancesAttr) => {
                                        crate::engine::skill::buff_act::resistances_attr::attribute_delta(
                                            values, &active.buff, attr_id,
                                        )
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

    pub fn one_way_fixed_attribute_delta(&self, uid: i64, attr_id: AttrId) -> i32 {
        self.buffs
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
            .fold(0, i32::saturating_add)
    }

    pub fn fixed_attribute_delta(&self, uid: i64, attr_id: AttrId) -> i32 {
        let one_way = self.one_way_fixed_attribute_delta(uid, attr_id);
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
