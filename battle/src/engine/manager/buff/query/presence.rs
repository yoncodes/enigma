use super::*;

fn stack_layer(active: &super::super::ActiveBuff) -> i32 {
    if active
        .definition
        .as_ref()
        .is_some_and(super::super::BuffDefinition::stacks_as_copies)
    {
        1
    } else {
        active.buff.layer.unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CopiedStatusBuff {
    pub buff_id: i32,
    pub amount: Option<i32>,
    pub duration: Option<i32>,
}

impl BuffManager {
    pub(crate) fn has_force_field(&self, owner_uid: i64) -> bool {
        self.buffs
            .iter()
            .filter(|active| active.effective && active.owner_uid == owner_uid)
            .filter(|active| !super::super::is_layer_halo_slave(&active.buff))
            .filter_map(|active| active.buff.buff_id)
            .any(|buff_id| crate::engine::buff::halo::is_force_field(self.catalog(), buff_id))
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

    pub(crate) fn buffs_with_status(
        &self,
        owner_uid: i64,
        status: BuffStatus,
    ) -> Vec<CopiedStatusBuff> {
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
                let amount = match active.definition.as_ref() {
                    Some(definition) if definition.stacks_as_copies() => None,
                    Some(definition) if definition.uses_stack_layer() => active.buff.layer,
                    Some(definition) if definition.uses_typed_count() => active.buff.count,
                    _ => active
                        .buff
                        .count
                        .filter(|count| *count > 0)
                        .or_else(|| active.buff.layer.filter(|layer| *layer > 0)),
                };
                Some(CopiedStatusBuff {
                    buff_id: active.buff.buff_id?,
                    amount,
                    duration: active.buff.duration.filter(|duration| *duration > 0),
                })
            })
            .collect()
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

    pub(crate) fn is_own_permanent_shield(
        &self,
        target_uid: i64,
        source_uid: i64,
        carrier_uid: i64,
        buff_id: i32,
    ) -> bool {
        self.buffs.iter().any(|active| {
            active.effective
                && active.owner_uid == target_uid
                && active.buff.uid == Some(carrier_uid)
                && active.buff.from_uid == Some(source_uid)
                && active.buff.buff_id == Some(buff_id)
                && active.definition.as_ref().is_some_and(|definition| {
                    definition.status == BuffStatus::Shield
                        && definition.duration == 0
                        && definition.uses_shared_type_family()
                        && definition
                            .features()
                            .iter()
                            .any(|feature| feature.kind == Some(BuffActKind::Shield))
                })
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

    pub(crate) fn count_matching_entries(&self, holders: &[i64], ids: &[i32]) -> i32 {
        self.buffs
            .iter()
            .filter(|active| {
                active.effective
                    && holders.contains(&active.owner_uid)
                    && (ids.contains(&active.type_id)
                        || active.buff.buff_id.is_some_and(|id| ids.contains(&id)))
            })
            .map(|active| match active.definition.as_ref() {
                Some(definition) if definition.is_layer_type() => {
                    count_or_layer_from(&active.buff, Some(definition))
                }
                _ => 1,
            })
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

    pub fn granted_stack_limit(&self, source_uid: i64, target_uid: i64, buff_id: i32) -> i32 {
        self.try_catalog()
            .or_else(crate::catalog::BattleCatalog::try_global)
            .and_then(|catalog| BuffDefinition::configured(catalog.game_data(), buff_id))
            .map(|definition| {
                self.grant_stack_limit(BuffRoute::new(source_uid, target_uid, buff_id), &definition)
            })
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

    pub fn buff_status_or_include_count(&self, uid: i64, status_ids: &[i32]) -> i32 {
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

    pub(crate) fn count_status_category(&self, uid: i64, status_ids: &[i32]) -> i32 {
        self.buffs
            .iter()
            .filter(|active| {
                active.effective
                    && active.owner_uid == uid
                    && active
                        .definition
                        .as_ref()
                        .is_some_and(|definition| status_ids.contains(&definition.status_id))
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
        self.distinct_buff_types(uids, |definition| {
            status_ids
                .iter()
                .any(|status_id| definition.matches_type_category(*status_id))
        })
    }

    pub fn status_category_layer_count(&self, uids: &[i64], status_ids: &[i32]) -> i32 {
        self.buffs
            .iter()
            .filter_map(|active| {
                let definition = active.definition.as_ref()?;
                (active.effective
                    && uids.contains(&active.owner_uid)
                    && status_ids
                        .iter()
                        .any(|status_id| definition.matches_type_category(*status_id)))
                .then(|| {
                    if definition.uses_stack_layer() {
                        stack_layer(active).max(0)
                    } else {
                        1
                    }
                })
            })
            .sum()
    }

    pub(crate) fn status_category_type_count(&self, uids: &[i64], statuses: &[BuffStatus]) -> i32 {
        self.distinct_buff_types(uids, |definition| statuses.contains(&definition.status))
    }

    fn distinct_buff_types(&self, uids: &[i64], matches: impl Fn(&BuffDefinition) -> bool) -> i32 {
        let mut type_ids = Vec::new();
        for active in self.buffs.iter().filter(|active| {
            active.effective
                && uids.contains(&active.owner_uid)
                && active.definition.as_ref().is_some_and(&matches)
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
                    .is_some_and(super::super::BuffDefinition::uses_stack_layer)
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

    pub fn has_buff_type(&self, uid: i64, type_id: i32) -> bool {
        self.has_buff_id_or_type(uid, type_id)
    }

    pub(crate) fn dispellable_type_ids(
        &self,
        target_uid: i64,
        statuses: &[BuffStatus],
        excluded_ids_or_types: &[i32],
    ) -> Vec<i32> {
        let mut type_ids = Vec::new();
        for active in &self.buffs {
            let Some(definition) = active.definition.as_ref() else {
                continue;
            };
            if active.owner_uid != target_uid
                || definition.cannot_remove
                || excluded_ids_or_types
                    .iter()
                    .any(|id| active.buff.buff_id == Some(*id) || active.type_id == *id)
                || !statuses.contains(&definition.status)
                || active.buff.uid.is_none()
            {
                continue;
            }
            if !type_ids.contains(&active.type_id) {
                type_ids.push(active.type_id);
            }
        }
        type_ids
    }

    pub(crate) fn status_category_instances(
        &self,
        owner_uid: i64,
        status: BuffStatus,
    ) -> Vec<StatusCategoryBuffInstance> {
        self.buffs
            .iter()
            .filter_map(|active| {
                let definition = active.definition.as_ref()?;
                let buff_uid = active.buff.uid?;
                let buff_id = active.buff.buff_id?;
                if !active.effective
                    || active.owner_uid != owner_uid
                    || definition.cannot_remove
                    || definition.status != status
                {
                    return None;
                }
                let amount = if definition.stacks_as_copies() {
                    None
                } else if definition.uses_stack_layer() {
                    active.buff.layer
                } else if definition.uses_typed_count() {
                    active.buff.count
                } else {
                    active
                        .buff
                        .count
                        .filter(|count| *count > 0)
                        .or_else(|| active.buff.layer.filter(|layer| *layer > 0))
                };
                Some(StatusCategoryBuffInstance {
                    buff_uid,
                    buff_id,
                    source_uid: active.buff.from_uid.filter(|uid| *uid != 0),
                    amount,
                    duration: active.buff.duration.filter(|duration| *duration > 0),
                })
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StatusCategoryBuffInstance {
    pub buff_uid: i64,
    pub buff_id: i32,
    pub source_uid: Option<i64>,
    pub amount: Option<i32>,
    pub duration: Option<i32>,
}
