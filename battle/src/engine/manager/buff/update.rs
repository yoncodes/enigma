use super::*;

#[derive(Clone, Copy)]
enum LinkedRemoval {
    CascadeFirst,
    DirectDispel,
}

impl BuffManager {
    pub(crate) fn clear_replaced_owner(&mut self, owner_uid: i64) {
        let mut removed_uids = Vec::new();
        self.buffs.retain(|active| {
            if active.owner_uid == owner_uid && active.array_owner.is_none() {
                if let Some(buff_uid) = active.buff.uid {
                    removed_uids.push(buff_uid);
                }
                false
            } else {
                true
            }
        });
        if removed_uids.is_empty() {
            return;
        }
        for buff_uid in removed_uids {
            self.remove_act_states(buff_uid);
        }
        self.reconcile_transition_progress();
    }

    #[cfg(test)]
    pub(crate) fn set_duration_by_id(
        &mut self,
        target_uid: i64,
        buff_id: i32,
        duration: i32,
    ) -> BuffReplaceResult {
        let mut refreshed = Vec::new();
        for active in self
            .buffs
            .iter_mut()
            .filter(|active| active.owner_uid == target_uid && active.buff.buff_id == Some(buff_id))
        {
            if active.buff.duration == Some(duration) {
                continue;
            }
            let before = active.buff.clone();
            active.buff.duration = Some(duration);
            refreshed.push(BuffUpdateResult {
                source_uid: before.from_uid.unwrap_or_default(),
                target_uid,
                before,
                after: active.buff.clone(),
                added_totals: None,
            });
        }
        BuffReplaceResult {
            removed: Vec::new(),
            added: None,
            refreshed,
            rejected: None,
            fanout: Vec::new(),
        }
    }

    pub(crate) fn add_special_count(
        &mut self,
        owner_uid: i64,
        marker_ids: &[i32],
        count: i32,
    ) -> Vec<BuffUpdateResult> {
        if owner_uid == 0 || count <= 0 {
            return Vec::new();
        }
        let mut changed = Vec::new();
        for (index, marker_id) in marker_ids.iter().copied().enumerate() {
            if marker_id <= 0 || marker_ids[..index].contains(&marker_id) {
                continue;
            }
            let Some(active) = self.buffs.iter_mut().find(|active| {
                active.owner_uid == owner_uid
                    && (active.type_id == marker_id || active.buff.buff_id == Some(marker_id))
            }) else {
                continue;
            };
            let Some(SpecialCountState {
                act_id,
                value,
                ceiling,
            }) = active.special_count_state()
            else {
                continue;
            };
            let before = active.buff.clone();
            let total = value.saturating_add(count);
            let value = ceiling.map_or(total, |ceiling| total.min(ceiling));
            active.buff.act_common_params = Some(format!("{act_id}#{value}"));
            changed.push(BuffUpdateResult {
                source_uid: before.from_uid.unwrap_or_default(),
                target_uid: owner_uid,
                before,
                after: active.buff.clone(),
                added_totals: None,
            });
        }
        changed
    }

    pub(super) fn set_state(
        &mut self,
        target_uid: i64,
        buff_uid: i64,
        ex_info: Option<i32>,
        params: Option<String>,
        act_info: Option<Vec<BuffActInfo>>,
    ) -> Option<BuffUpdateResult> {
        let active = self
            .buffs
            .iter_mut()
            .find(|active| active.owner_uid == target_uid && active.buff.uid == Some(buff_uid))?;
        let before = active.buff.clone();
        if let Some(ex_info) = ex_info {
            active.buff.ex_info = Some(ex_info);
        }
        if let Some(params) = params {
            active.buff.act_common_params = Some(params);
        }
        if let Some(act_info) = act_info {
            active.buff.act_info = act_info;
        }
        Some(BuffUpdateResult {
            source_uid: before.from_uid.unwrap_or_default(),
            target_uid,
            before,
            after: active.buff.clone(),
            added_totals: None,
        })
    }

    pub fn snapshot(&self, target_uid: i64, buff_uid: i64) -> Option<BuffInfo> {
        self.buffs
            .iter()
            .find(|active| active.owner_uid == target_uid && active.buff.uid == Some(buff_uid))
            .map(|active| active.buff.clone())
    }

    pub(crate) fn update(
        &mut self,
        target_uid: i64,
        buff_uid: i64,
        layer: Option<i32>,
        count: Option<i32>,
        duration: Option<i32>,
    ) -> Option<BuffUpdateResult> {
        let active = self
            .buffs
            .iter_mut()
            .find(|active| active.owner_uid == target_uid && active.buff.uid == Some(buff_uid))?;
        let before = active.buff.clone();
        let before_amount = count_or_layer_from(&before, active.definition.as_ref());

        if let Some(layer) = layer {
            active.buff.layer = Some(layer);
        }
        if let Some(count) = count {
            active.buff.count = Some(count);
        }
        if let Some(duration) = duration {
            active.buff.duration = Some(duration);
        }
        let after = active.buff.clone();
        let added =
            (count_or_layer_from(&after, active.definition.as_ref()) - before_amount).max(0);
        let added_totals = after
            .buff_id
            .and_then(|buff_id| self.record_added(target_uid, buff_id, added));
        Some(BuffUpdateResult {
            source_uid: before.from_uid.unwrap_or_default(),
            target_uid,
            before,
            after,
            added_totals,
        })
    }

    #[cfg(test)]
    pub(crate) fn consume_by_type_or_id(
        &mut self,
        target_uid: i64,
        type_or_buff_id: i32,
        amount: i32,
    ) -> Option<BuffUpdateResult> {
        let action = self.resolve_consume_action(
            target_uid,
            BuffSelector::IdOrType(type_or_buff_id),
            amount,
            DepletedBuff::Keep,
            super::command::ConsumeField::Configured,
        );
        self.commit_consume_action(target_uid, action)
            .refreshed
            .into_iter()
            .next()
    }

    #[cfg(test)]
    pub(crate) fn consume_by_type_or_id_replacing(
        &mut self,
        target_uid: i64,
        type_or_buff_id: i32,
        amount: i32,
    ) -> BuffReplaceResult {
        let action = self.resolve_consume_action(
            target_uid,
            BuffSelector::IdOrType(type_or_buff_id),
            amount,
            DepletedBuff::Remove,
            super::command::ConsumeField::Configured,
        );
        self.commit_consume_action(target_uid, action)
    }

    pub(crate) fn delete(&mut self, target_uid: i64, buff_uid: i64) -> Vec<BuffRemoveResult> {
        let Some(index) = self
            .buffs
            .iter()
            .position(|active| active.owner_uid == target_uid && active.buff.uid == Some(buff_uid))
        else {
            return Vec::new();
        };
        self.remove_at(index, 0)
    }

    #[cfg(test)]
    pub(crate) fn remove_by_id(&mut self, target_uid: i64, buff_id: i32) -> Vec<BuffRemoveResult> {
        let mut removed = Vec::new();
        while let Some(index) = self.buffs.iter().position(|active| {
            active.owner_uid == target_uid && active.buff.buff_id == Some(buff_id)
        }) {
            removed.extend(self.remove_at(index, 0));
        }
        removed
    }

    #[cfg(test)]
    pub(crate) fn remove_by_statuses(
        &mut self,
        target_uid: i64,
        statuses: &[BuffStatus],
        count: i32,
        config_effect: i32,
    ) -> Vec<BuffRemoveResult> {
        let mut removed = Vec::new();
        let mut removed_count = 0;
        while (count <= 0 || removed_count < count)
            && let Some(index) = self.buffs.iter().position(|active| {
                active.owner_uid == target_uid
                    && active
                        .definition
                        .as_ref()
                        .is_some_and(|definition| statuses.contains(&definition.status))
            })
        {
            removed.extend(self.remove_at(index, config_effect));
            removed_count += 1;
        }
        removed
    }

    pub(super) fn remove_at(&mut self, index: usize, config_effect: i32) -> Vec<BuffRemoveResult> {
        self.remove_with_links(index, config_effect, LinkedRemoval::CascadeFirst)
    }

    pub(super) fn dispel_at(&mut self, index: usize, config_effect: i32) -> Vec<BuffRemoveResult> {
        self.remove_with_links(index, config_effect, LinkedRemoval::DirectDispel)
    }

    fn remove_with_links(
        &mut self,
        index: usize,
        config_effect: i32,
        order: LinkedRemoval,
    ) -> Vec<BuffRemoveResult> {
        let active = self.buffs.remove(index);
        let before_amount = count_or_layer_from(&active.buff, active.definition.as_ref());
        let recorded_mode_hp_delta = active
            .buff
            .uid
            .map(|buff_uid| {
                self.act_value(
                    buff_uid,
                    crate::engine::skill::buff_act::rouge2_attr_to_role::ACT_ID,
                )
            })
            .unwrap_or_default();
        let removed_act_state = active.buff.uid.and_then(|buff_uid| {
            let key = crate::engine::skill::buff_act::registry::POWERFUL_POISON_KEY;
            active
                .definition
                .as_ref()?
                .features()
                .iter()
                .any(|feature| {
                    feature.values.first().copied() == Some(key.opcode)
                        && feature.act_type == key.type_name
                })
                .then(|| (key.opcode, self.act_value(buff_uid, key.opcode)))
        });
        if let Some(buff_uid) = active.buff.uid {
            self.remove_act_states(buff_uid);
        }
        if active.effective
            && active.fanout_emitter_uid.is_some()
            && let Some(replacement) = self.buffs.iter_mut().find(|candidate| {
                candidate.fanout_emitter_uid.is_some()
                    && candidate.owner_uid == active.owner_uid
                    && candidate.buff.buff_id == active.buff.buff_id
                    && candidate.buff.from_uid == active.buff.from_uid
            })
        {
            replacement.effective = true;
        }
        let owner_uid = active.owner_uid;
        let links = active
            .buff
            .buff_id
            .into_iter()
            .flat_map(|buff_id| halo::carriers(self.catalog(), buff_id))
            .filter_map(|carrier| carrier.linked_buff_id.map(|id| (carrier.kind, id)))
            .collect::<Vec<_>>();
        let mut removed = Vec::new();
        let mut following = Vec::new();

        for (kind, linked_id) in links {
            let still_owned = self.buffs.iter().any(|candidate| {
                candidate.owner_uid == owner_uid
                    && candidate
                        .buff
                        .buff_id
                        .into_iter()
                        .flat_map(|buff_id| halo::carriers(self.catalog(), buff_id))
                        .any(|carrier| carrier.linked_buff_id == Some(linked_id))
            });
            if still_owned {
                continue;
            }
            let (child_results, child_cause) = match (order, kind) {
                (LinkedRemoval::DirectDispel, halo::HaloKind::Master) => (&mut following, 0),
                _ => (&mut removed, config_effect),
            };
            while let Some(child_index) = self.buffs.iter().position(|candidate| {
                candidate.buff.buff_id == Some(linked_id)
                    && candidate
                        .fanout_emitter_uid
                        .unwrap_or_else(|| candidate.buff.from_uid.unwrap_or(candidate.owner_uid))
                        == owner_uid
            }) {
                child_results.extend(self.remove_at(child_index, child_cause));
            }
        }

        let fixed_max_hp_delta = if active.effective {
            super::query::fixed_attribute_value(&active, crate::engine::entity::attr::AttrId::Hp)
                .filter(|delta| *delta != 0)
                .unwrap_or(recorded_mode_hp_delta)
        } else {
            0
        };
        removed.push(BuffRemoveResult {
            target_uid: owner_uid,
            before_amount,
            buff: active.buff,
            effective: active.effective,
            config_effect,
            delete_reason: None,
            depleted: false,
            fixed_max_hp_delta,
            removed_act_state,
            expiry: crate::engine::event::payload::BuffExpiry::None,
        });
        removed.extend(following);
        removed
    }
}

pub(super) struct SpecialCountState {
    pub(super) act_id: i32,
    pub(super) value: i32,
    pub(super) ceiling: Option<i32>,
}

impl ActiveBuff {
    pub(super) fn special_count_state(&self) -> Option<SpecialCountState> {
        use crate::engine::skill::buff_act::registry::BuffActKind;

        let mut owners = self
            .definition
            .as_ref()?
            .features()
            .iter()
            .filter(|feature| {
                feature.arguments_supported
                    && matches!(
                        feature.kind,
                        Some(
                            BuffActKind::SpecialCountCastChannel
                                | BuffActKind::SpecialCountContinueChannelBuff
                        )
                    )
            });
        let owner = owners.next()?;
        let act_id = owner.values.first().copied()?;
        if owners.next().is_some() {
            return None;
        }
        let ceiling = match (owner.kind, owner.values.as_slice()) {
            (Some(BuffActKind::SpecialCountCastChannel), [_, _, _, _, _, cap])
            | (Some(BuffActKind::SpecialCountContinueChannelBuff), [_, _, _, cap]) => {
                Some(*cap).filter(|cap| *cap > 0)
            }
            _ => None,
        };
        let Some(raw) = self
            .buff
            .act_common_params
            .as_deref()
            .map(str::trim)
            .filter(|raw| !raw.is_empty())
        else {
            return Some(SpecialCountState {
                act_id,
                value: 0,
                ceiling,
            });
        };
        let (owner, value) = raw.split_once('#')?;
        if owner.trim().parse::<i32>().ok()? != act_id {
            return None;
        }
        Some(SpecialCountState {
            act_id,
            value: value.trim().parse().ok()?,
            ceiling,
        })
    }
}
