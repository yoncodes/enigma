use sonettobuf::{CardEnchant, effect_type_enum::EffectType};

use super::{CardChanges, CardInfo, CardManager};
use crate::engine::{
    fight::rules::Side,
    manager::{BattleManagers, ex_point::ExPointChange},
    mechanic::card::CardMechanic,
    skill::buff_act::{
        feature_command_origin,
        stored_precast::{StorageRule, is_storage},
    },
};

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Storage {
    cards: Vec<StoredCard>,
    accepted: usize,
    advanced: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct StoredCard {
    card: CardInfo,
    starts_left: i32,
}

impl BattleManagers {
    // Only the expiration commit knows which instances disappeared. Consumed,
    // composed and persisted cards are already absent from expired_indices.
    pub(in crate::engine::manager) fn store_expired_precasts(&mut self, changes: &mut CardChanges) {
        let features = self.buff.active_features_where(&self.hp, is_storage);
        for feature in features {
            if !feature.owner_alive
                || !Side::Attacker.is(feature.team_type)
                || !self.entity.is_main_combatant(feature.owner_uid)
            {
                continue;
            }
            let Some(rule) = StorageRule::parse(&feature.values[1..]) else {
                continue;
            };
            let Some(origin) = feature_command_origin(&feature) else {
                continue;
            };
            let key = (feature.owner_uid, feature.buff_uid);
            for &index in &changes.expired_indices {
                let card = &changes.before[index];
                let Some((uid, skill)) = card.uid.zip(card.skill_id) else {
                    continue;
                };
                if !self.entity.is_main_combatant(uid)
                    || self.hp.current(uid) <= 0
                    || self.buff.team_type(uid) != Some(feature.team_type)
                    || self
                        .catalog()
                        .skill_hero_id(skill)
                        .is_none_or(|hero| hero <= 0)
                    || self.catalog().skill_is_big(skill)
                    || CardMechanic.is_device_card(self, card)
                {
                    continue;
                }
                let storage = self.card.stored_precasts.entry(key).or_default();
                if storage.cards.len() >= rule.capacity || storage.accepted >= rule.per_round {
                    break;
                }
                let mut copy = card.clone();
                copy.temp_card = Some(false);
                copy.enchants = vec![CardEnchant {
                    enchant_id: Some(rule.enchant.id()),
                    duration: Some(rule.duration),
                    ..Default::default()
                }];
                storage.cards.push(StoredCard {
                    card: copy,
                    starts_left: rule.delay,
                });
                storage.accepted += 1;
                changes.stored_precasts.push((
                    index,
                    ExPointChange {
                        origin,
                        source_uid: feature.owner_uid,
                        target_uid: feature.owner_uid,
                        delta: rule.moxie,
                        config_effect: 0,
                        effect_type: EffectType::Expointchange as i32,
                    },
                ));
            }
        }
    }
}

impl CardManager {
    pub(super) fn begin_precast_round(&mut self) {
        self.stored_precasts.retain(|_, storage| {
            storage.accepted = 0;
            storage.advanced = false;
            !storage.cards.is_empty()
        });
    }

    pub(super) fn remove_stored_precasts(&mut self, uid: i64) {
        self.stored_precasts.retain(|(owner, _), storage| {
            storage.cards.retain(|stored| stored.card.uid != Some(uid));
            *owner != uid
        });
    }

    pub(crate) fn has_stored_precasts(&self, owner_uid: i64, buff_uid: i64) -> bool {
        self.stored_precasts
            .get(&(owner_uid, buff_uid))
            .is_some_and(|storage| !storage.cards.is_empty())
    }

    pub(super) fn release_stored_precasts(
        &mut self,
        owner_uid: i64,
        buff_uid: i64,
        immediate: bool,
    ) -> Vec<CardInfo> {
        let Some(storage) = self.stored_precasts.get_mut(&(owner_uid, buff_uid)) else {
            return Vec::new();
        };
        if !immediate && storage.advanced {
            return Vec::new();
        }
        // An early withdrawal precedes this turn's expiration. A new deposit
        // must still age at the next round-start event.
        if !immediate {
            storage.advanced = true;
        }
        let mut ready = Vec::new();
        for mut stored in std::mem::take(&mut storage.cards) {
            stored.starts_left -= 1;
            if immediate || stored.starts_left == 0 {
                ready.push(stored.card);
            } else {
                storage.cards.push(stored);
            }
        }
        for card in &mut ready {
            if let Some((uid, skill)) = card.uid.zip(card.skill_id)
                && let Some(next) = self
                    .next_rank(uid, skill)
                    .or_else(|| self.deck.catalog()?.skill_next_id(skill))
            {
                card.skill_id = Some(next);
            }
            self.add_to_hand(card.clone());
        }
        ready
    }
}
