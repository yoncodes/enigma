use super::*;

impl CardManager {
    pub fn ai_queue(&self) -> &[CardInfo] {
        &self.ai_queue
    }

    pub(crate) fn ai_hand_managed(&self) -> bool {
        self.ai_hand.is_managed()
    }

    pub(crate) fn ai_hand_len(&self) -> usize {
        self.ai_hand.len()
    }

    pub(crate) fn rank_up_map(&self) -> &HashMap<(i64, i32), i32> {
        &self.rank_up
    }

    pub(crate) fn has_uncleaned_ai_cards(&self, owner_uid: i64) -> bool {
        self.ai_hand.has_owner(owner_uid)
    }

    #[cfg(test)]
    pub(super) fn ai_hand(&self) -> &[CardInfo] {
        self.ai_hand.cards()
    }

    pub(crate) fn prepared_ai_skills(&self) -> &[PreparedAiSkill] {
        &self.prepared_ai_skills
    }

    pub(super) fn deal_ai_hand(&mut self, cards: Vec<CardInfo>) {
        for owner_uid in cards.iter().filter_map(|card| card.uid) {
            self.cleaned_owners.remove(&owner_uid);
        }
        self.ai_hand.deal_hand(cards);
    }

    pub(super) fn set_ai_queue(&mut self, cards: Vec<CardInfo>) {
        for owner_uid in cards.iter().filter_map(|card| card.uid) {
            self.cleaned_owners.remove(&owner_uid);
        }
        if self.ai_hand.is_managed() {
            if cards.is_empty() {
                self.ai_hand.clear_committed();
            } else if !self.ai_queue.is_empty()
                && cards.len() > self.ai_queue.len()
                && cards[..self.ai_queue.len()]
                    .iter()
                    .zip(&self.ai_queue)
                    .all(|(next, prev)| next.uid == prev.uid && next.skill_id == prev.skill_id)
            {
                self.ai_hand.extend_committed(&cards, self.ai_queue.len());
            } else {
                self.ai_hand.commit_queue(&cards, None);
            }
        } else {
            self.ai_hand.seed_legacy_queue(cards.clone());
        }
        self.ai_queue = cards;
        self.prepared_ai_skills.clear();
    }

    pub(super) fn commit_ai_queue_slots(&mut self, indices: &[Option<usize>]) {
        self.ai_hand.commit_queue(&self.ai_queue, Some(indices));
    }

    pub(super) fn consume_ai_queue_head(&mut self, owner_uid: i64) {
        let matched = self
            .ai_queue
            .first()
            .is_some_and(|card| card.uid == Some(owner_uid));
        if matched {
            self.ai_queue.remove(0);
        }
        self.ai_hand.consume_head(owner_uid, matched);
    }

    pub(super) fn compose_ai_hand(&mut self) -> Vec<i64> {
        self.ai_hand.compose(&self.rank_up)
    }

    pub(super) fn settle_ai_played_cards(&mut self, defeated: &[i64]) -> Vec<i64> {
        self.ai_hand.settle_played(&self.rank_up, defeated)
    }

    pub(super) fn refill_ai_hand_batch(
        &mut self,
        cards: Vec<CardInfo>,
        defeated: &[i64],
    ) -> Vec<i64> {
        for card in &cards {
            if let Some(owner_uid) = card.uid {
                self.cleaned_owners.remove(&owner_uid);
            }
        }
        self.ai_hand.refill_batch(cards, &self.rank_up, defeated)
    }

    pub(super) fn refresh_ai_queue(&mut self, cards: Vec<CardInfo>) -> Vec<i64> {
        self.set_ai_queue(cards);
        Vec::new()
    }

    pub(super) fn invalidate_ai_owner(&mut self, owner_uid: i64) -> Vec<(i32, CardInfo)> {
        self.prepared_ai_skills
            .retain(|prepared| prepared.owner_uid != owner_uid);
        self.ai_hand.invalidate_owner(owner_uid, &self.ai_queue);
        let mut card_index = 0;
        let mut invalidated = Vec::new();
        self.ai_queue.retain(|card| {
            card_index += 1;
            if card.uid == Some(owner_uid) {
                invalidated.push((card_index, card.clone()));
                false
            } else {
                true
            }
        });
        invalidated
    }

    pub(super) fn remove_ai_owner_cards(
        &mut self,
        owner_uid: i64,
        defeated: &[i64],
    ) -> Option<Vec<i64>> {
        self.prepared_ai_skills
            .retain(|prepared| prepared.owner_uid != owner_uid);
        if !self.cleaned_owners.insert(owner_uid) {
            return None;
        }
        Some(
            self.ai_hand
                .remove_defeated_owner(owner_uid, &self.rank_up, defeated),
        )
    }
}
