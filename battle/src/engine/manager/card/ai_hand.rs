use std::collections::{HashMap, HashSet};

use sonettobuf::CardInfo;

use super::{CardDeck, CardInstanceId};

pub(crate) const DEFENDER_HAND_SIZE: usize = super::start::MAX_NORMAL_HAND_SIZE;

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct AiHand {
    deck: CardDeck,
    committed: Vec<Option<CardInstanceId>>,
    consumed: Vec<CardInstanceId>,
    managed: bool,
}

impl AiHand {
    pub(super) fn set_catalog(&mut self, catalog: crate::catalog::BattleCatalog) {
        self.deck = std::mem::take(&mut self.deck).with_catalog(catalog);
    }

    pub(super) fn is_managed(&self) -> bool {
        self.managed
    }

    #[cfg(test)]
    pub(super) fn cards(&self) -> &[CardInfo] {
        self.deck.hand()
    }

    pub(super) fn len(&self) -> usize {
        self.deck.hand().len()
    }

    pub(super) fn add_special(&mut self, card: CardInfo) {
        self.deck.add_to_hand(card);
    }

    pub(super) fn has_owner(&self, owner_uid: i64) -> bool {
        self.deck
            .hand()
            .iter()
            .any(|card| card.uid == Some(owner_uid))
    }

    pub(super) fn seed_legacy_queue(&mut self, cards: Vec<CardInfo>) {
        let catalog = self.deck.attached_catalog();
        let mut deck = CardDeck::new(cards);
        if let Some(catalog) = catalog {
            deck = deck.with_catalog(catalog);
        }
        self.committed = vec![None; deck.hand().len()];
        self.consumed.clear();
        self.deck = deck;
        self.managed = false;
    }

    pub(super) fn deal_hand(&mut self, cards: Vec<CardInfo>) {
        let catalog = self.deck.attached_catalog();
        let mut deck = CardDeck::new(cards);
        if let Some(catalog) = catalog {
            deck = deck.with_catalog(catalog);
        }
        self.deck = deck;
        self.committed.clear();
        self.consumed.clear();
        self.managed = true;
    }

    pub(super) fn clear_committed(&mut self) {
        self.committed.clear();
    }

    pub(super) fn extend_committed(&mut self, queue: &[CardInfo], existing_len: usize) {
        if !self.managed {
            return;
        }
        let mut pinned: HashSet<CardInstanceId> = self
            .committed
            .iter()
            .flatten()
            .copied()
            .chain(self.consumed.iter().copied())
            .collect();
        for card in queue.iter().skip(existing_len) {
            let chosen = self.deck.hand_with_ids().find_map(|(id, candidate)| {
                (candidate.uid == card.uid
                    && candidate.skill_id == card.skill_id
                    && !pinned.contains(&id))
                .then_some(id)
            });
            if let Some(id) = chosen {
                pinned.insert(id);
            }
            self.committed.push(chosen);
        }
    }

    pub(super) fn commit_queue(&mut self, queue: &[CardInfo], indices: Option<&[Option<usize>]>) {
        if !self.managed {
            return;
        }
        self.committed.clear();
        self.consumed.clear();
        let mut pinned = HashSet::new();
        for (slot, card) in queue.iter().enumerate() {
            let seeded = indices
                .and_then(|list| list.get(slot).copied().flatten())
                .and_then(|index| {
                    let candidate = self.deck.hand().get(index)?;
                    let id = self.deck.hand_id(index)?;
                    (candidate.uid == card.uid
                        && candidate.skill_id == card.skill_id
                        && !pinned.contains(&id))
                    .then_some(id)
                });
            let chosen = seeded.or_else(|| {
                self.deck.hand_with_ids().find_map(|(id, candidate)| {
                    (candidate.uid == card.uid
                        && candidate.skill_id == card.skill_id
                        && !pinned.contains(&id))
                    .then_some(id)
                })
            });
            if let Some(id) = chosen {
                pinned.insert(id);
            }
            self.committed.push(chosen);
        }
    }

    pub(super) fn consume_head(&mut self, owner_uid: i64, queue_head_matched: bool) {
        if !self.managed {
            if self
                .deck
                .hand()
                .first()
                .is_some_and(|card| card.uid == Some(owner_uid))
            {
                self.deck.take_for_play(0);
            }
            return;
        }
        if queue_head_matched
            && !self.committed.is_empty()
            && let Some(card_id) = self.committed.remove(0)
        {
            self.consumed.push(card_id);
        }
    }

    pub(super) fn invalidate_owner(&mut self, owner_uid: i64, queue: &[CardInfo]) {
        if !self.managed {
            let remove_indices: Vec<usize> = self
                .deck
                .hand()
                .iter()
                .enumerate()
                .filter_map(|(idx, card)| (card.uid == Some(owner_uid)).then_some(idx))
                .collect();
            for idx in remove_indices.into_iter().rev() {
                self.deck.take_for_play(idx);
            }
            return;
        }
        let remove_indices: Vec<usize> = self
            .deck
            .hand()
            .iter()
            .enumerate()
            .filter_map(|(idx, card)| (card.uid == Some(owner_uid)).then_some(idx))
            .collect();
        let removed_ids: HashSet<CardInstanceId> = remove_indices
            .iter()
            .filter_map(|&idx| self.deck.hand_id(idx))
            .collect();
        for idx in remove_indices.into_iter().rev() {
            self.deck.take_for_play(idx);
        }
        if self.committed.len() == queue.len() {
            let mut kept_committed = Vec::with_capacity(self.committed.len());
            for (slot, card) in self.committed.iter().copied().zip(queue) {
                if card.uid != Some(owner_uid) {
                    kept_committed.push(slot.filter(|id| !removed_ids.contains(id)));
                }
            }
            self.committed = kept_committed;
        } else {
            self.committed
                .retain(|slot| !slot.is_some_and(|id| removed_ids.contains(&id)));
        }
        self.consumed.retain(|id| !removed_ids.contains(id));
    }

    pub(super) fn remove_defeated_owner(
        &mut self,
        owner_uid: i64,
        rank_up: &HashMap<(i64, i32), i32>,
        defeated: &[i64],
    ) -> Vec<i64> {
        let pinned: HashSet<CardInstanceId> = self
            .committed
            .iter()
            .flatten()
            .copied()
            .chain(self.consumed.iter().copied())
            .collect();
        let remove_indices: Vec<usize> = self
            .deck
            .hand_with_ids()
            .enumerate()
            .filter_map(|(idx, (id, card))| {
                (card.uid == Some(owner_uid) && !pinned.contains(&id)).then_some(idx)
            })
            .collect();
        for idx in remove_indices.into_iter().rev() {
            self.deck.take_for_play(idx);
        }
        let committed = &mut self.committed;
        let consumed = &mut self.consumed;
        self.deck.compose_adjacent_tracking(
            rank_up,
            |uid| !defeated.contains(&uid),
            |kept_id, removed_id| {
                for slot in committed.iter_mut() {
                    if *slot == Some(removed_id) {
                        *slot = Some(kept_id);
                    }
                }
                for id in consumed.iter_mut() {
                    if *id == removed_id {
                        *id = kept_id;
                    }
                }
            },
        )
    }

    pub(super) fn settle_played(
        &mut self,
        rank_up: &HashMap<(i64, i32), i32>,
        defeated: &[i64],
    ) -> Vec<i64> {
        if !self.managed {
            return Vec::new();
        }
        let consumed: HashSet<CardInstanceId> = self.consumed.drain(..).collect();
        self.committed.clear();
        let remove_indices: Vec<usize> = self
            .deck
            .hand_with_ids()
            .enumerate()
            .filter_map(|(idx, (id, card))| {
                (consumed.contains(&id) || card.uid.is_some_and(|uid| defeated.contains(&uid)))
                    .then_some(idx)
            })
            .collect();
        for idx in remove_indices.into_iter().rev() {
            self.deck.take_for_play(idx);
        }
        self.deck
            .compose_adjacent_for(rank_up, |uid| !defeated.contains(&uid))
    }

    pub(super) fn compose(&mut self, rank_up: &HashMap<(i64, i32), i32>) -> Vec<i64> {
        if !self.managed {
            return Vec::new();
        }
        let committed = &mut self.committed;
        let consumed = &mut self.consumed;
        self.deck.compose_adjacent_tracking(
            rank_up,
            |_| true,
            |kept_id, removed_id| {
                for slot in committed.iter_mut() {
                    if *slot == Some(removed_id) {
                        *slot = Some(kept_id);
                    }
                }
                for id in consumed.iter_mut() {
                    if *id == removed_id {
                        *id = kept_id;
                    }
                }
            },
        )
    }

    pub(super) fn refill_batch(
        &mut self,
        cards: Vec<CardInfo>,
        rank_up: &HashMap<(i64, i32), i32>,
        defeated: &[i64],
    ) -> Vec<i64> {
        if !self.managed || cards.is_empty() {
            return Vec::new();
        }
        for card in cards {
            self.deck.insert_hand(0, card);
        }
        let committed = &mut self.committed;
        let consumed = &mut self.consumed;
        self.deck.compose_adjacent_tracking(
            rank_up,
            |uid| !defeated.contains(&uid),
            |kept_id, removed_id| {
                for slot in committed.iter_mut() {
                    if *slot == Some(removed_id) {
                        *slot = Some(kept_id);
                    }
                }
                for id in consumed.iter_mut() {
                    if *id == removed_id {
                        *id = kept_id;
                    }
                }
            },
        )
    }
}
