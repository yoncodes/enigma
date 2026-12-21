use super::*;

impl CardManager {
    pub fn ai_queue(&self) -> &[CardInfo] {
        &self.ai_queue
    }

    pub(crate) fn has_uncleaned_ai_cards(&self, owner_uid: i64) -> bool {
        self.ai_hand.iter().any(|card| card.uid == Some(owner_uid))
    }

    #[cfg(test)]
    pub(super) fn ai_hand(&self) -> &[CardInfo] {
        &self.ai_hand
    }

    pub(crate) fn prepared_ai_skills(&self) -> &[PreparedAiSkill] {
        &self.prepared_ai_skills
    }

    pub(super) fn set_ai_queue(&mut self, cards: Vec<CardInfo>) {
        for owner_uid in cards.iter().filter_map(|card| card.uid) {
            self.cleaned_owners.remove(&owner_uid);
        }
        self.ai_hand = cards.clone();
        self.ai_queue = cards;
        self.prepared_ai_skills.clear();
    }

    pub(super) fn consume_ai_queue_head(&mut self, owner_uid: i64) {
        if self
            .ai_queue
            .first()
            .is_some_and(|card| card.uid == Some(owner_uid))
        {
            self.ai_queue.remove(0);
        }
        if self
            .ai_hand
            .first()
            .is_some_and(|card| card.uid == Some(owner_uid))
        {
            self.ai_hand.remove(0);
        }
    }

    pub(super) fn refresh_ai_queue(&mut self, cards: Vec<CardInfo>) -> Vec<i64> {
        let composed_owners = cards
            .iter()
            .filter_map(|card| Some((card.uid?, card.skill_id?)))
            .flat_map(|(owner_uid, skill_id)| {
                let depth = self.rank_depth(owner_uid, skill_id);
                std::iter::repeat_n(owner_uid, (1_usize << depth).saturating_sub(1))
            })
            .collect();
        self.set_ai_queue(cards);
        composed_owners
    }

    pub(super) fn invalidate_ai_owner(&mut self, owner_uid: i64) -> Vec<(i32, CardInfo)> {
        self.prepared_ai_skills
            .retain(|prepared| prepared.owner_uid != owner_uid);
        self.ai_hand.retain(|card| card.uid != Some(owner_uid));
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
        self.ai_hand.retain(|card| card.uid != Some(owner_uid));
        let catalog = self.deck.attached_catalog();
        let mut deck = CardDeck::new(std::mem::take(&mut self.ai_hand));
        if let Some(catalog) = catalog {
            deck = deck.with_catalog(catalog);
        }
        let composed_owners =
            deck.compose_adjacent_for(&self.rank_up, |uid| !defeated.contains(&uid));
        self.ai_hand = deck.into_hand();
        Some(composed_owners)
    }
}
