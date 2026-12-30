use super::*;
use crate::engine::fight::rules::Side;

impl BuffManager {
    pub fn team_type(&self, uid: i64) -> Option<i32> {
        match uid {
            crate::engine::fight::rules::ATTACKER_SIDE_UID
            | crate::engine::manager::emitter::UID => Some(Side::Attacker.team_type()),
            crate::engine::fight::rules::DEFENDER_SIDE_UID => Some(Side::Defender.team_type()),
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
                            && matches!(
                                crate::engine::skill::buff_act::feature_kind(feature),
                                Some(
                                    crate::engine::skill::buff_act::registry::BuffActKind::Poison
                                        | crate::engine::skill::buff_act::registry::BuffActKind::DeadlyPoison
                                        | crate::engine::skill::buff_act::registry::BuffActKind::PowerfulPoison,
                                )
                            ))
                })
            })
            .collect()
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

    pub(crate) fn after_publish_cant_get_exskill_features(
        &self,
        change: &crate::engine::event::payload::BuffChangeEvent,
    ) -> Vec<ActiveBuffFeature> {
        use crate::engine::{event::kind::EventKind, skill::buff_act::registry::BuffActKind};

        let Some(catalog) = self
            .try_catalog()
            .or_else(crate::catalog::BattleCatalog::try_global)
        else {
            return Vec::new();
        };
        let Some(definition) = BuffDefinition::configured(catalog.game_data(), change.buff_id)
        else {
            return Vec::new();
        };
        definition
            .features()
            .iter()
            .enumerate()
            .filter(|(index, feature)| {
                feature.arguments_supported
                    && feature.kind == Some(BuffActKind::CantGetExskill)
                    && definition.transaction_owns_feature_marker(
                        *index,
                        feature,
                        Some(EventKind::BuffAdded),
                    )
            })
            .map(|(_, feature)| ActiveBuffFeature {
                owner_uid: change.target_uid,
                source_uid: change.source_uid,
                buff_uid: change.buff_uid,
                buff_id: change.buff_id,
                amount: change.after_amount,
                team_type: 0,
                owner_alive: true,
                act_type: feature.act_type.clone(),
                effect_time: feature.effect_time,
                effect_condition: feature.effect_condition,
                values: feature.values.clone(),
                raw: feature.raw.clone(),
            })
            .collect()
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
        let owned_buff_ids = self
            .buffs
            .iter()
            .filter(|active| active.owner_uid == uid)
            .filter_map(|active| active.buff.buff_id)
            .collect::<Vec<_>>();
        let mut by_buff = self
            .buffs
            .iter()
            .filter(|active| active.owner_uid == uid)
            .filter_map(|active| {
                let amount = count_or_layer_from(&active.buff, active.definition.as_ref());
                let links = active
                    .definition
                    .as_ref()
                    .map(|definition| {
                        passive_skill_links_excluding(
                            Some(self.catalog().game_data()),
                            active.owner_uid,
                            definition.features(),
                            amount,
                            &owned_buff_ids,
                        )
                    })
                    .unwrap_or_default();
                (!links.is_empty()).then_some((active.buff.uid.unwrap_or_default(), links))
            })
            .collect::<Vec<_>>();
        order_by_java_long_hash_bucket(&mut by_buff);
        by_buff.into_iter().flat_map(|(_, links)| links).collect()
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
}

fn order_by_java_long_hash_bucket<T>(entries: &mut [(i64, T)]) {
    if entries.len() < 2 {
        return;
    }
    let mut bucket_count = 16usize;
    while entries.len() > bucket_count * 3 / 4 {
        bucket_count *= 2;
    }
    entries.sort_by_key(|(uid, _)| {
        let bits = *uid as u64;
        let hash = (bits ^ (bits >> 32)) as u32;
        ((hash ^ (hash >> 16)) as usize) & (bucket_count - 1)
    });
}
