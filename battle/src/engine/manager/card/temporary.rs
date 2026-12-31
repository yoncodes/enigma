use super::*;

impl CardManager {
    pub fn add_temp_card(&mut self, skill_id: i32) -> CardInfo {
        self.add_temp_card_for(0, skill_id, None, 0, 1)
    }

    pub fn add_temp_card_for(
        &mut self,
        target_uid: i64,
        skill_id: i32,
        hero_id: Option<i32>,
        _reserve_id: i64,
        _team_type: i32,
    ) -> CardInfo {
        let index = self.deck.hand().len();
        let card = self.deck.add_temp_card(target_uid, skill_id, hero_id);
        self.track_temporary(index);
        card
    }

    pub fn add_hero_temp_card(&mut self, target_uid: i64, hero_id: i32, skill_id: i32) -> CardInfo {
        let index = self.deck.hand().len();
        let card = self
            .deck
            .push_temp_card(selected_precast_card(target_uid, hero_id, skill_id));
        self.track_temporary(index);
        card
    }

    pub fn change_to_temp_card(&mut self, index: usize, skill_id: i32) -> Option<CardInfo> {
        let target_uid = self.deck.hand().get(index)?.uid.unwrap_or_default();
        self.change_to_temp_card_for(index, skill_id, target_uid, skill_id.to_string(), 1)
    }

    pub fn change_to_temp_card_for(
        &mut self,
        index: usize,
        skill_id: i32,
        _target_uid: i64,
        _reserve_str: String,
        _team_type: i32,
    ) -> Option<CardInfo> {
        let card = self.deck.change_to_temp_card(index, skill_id)?;
        self.track_temporary(index);
        Some(card)
    }

    pub(super) fn enchant_hand(
        &mut self,
        indices: &[usize],
        enchant: EnchantedType,
        duration: i32,
    ) -> Option<Vec<CardInfo>> {
        self.deck.enchant(indices, enchant, duration)
    }

    pub(super) fn advance_hand_enchant_durations(
        &mut self,
        dec_stage: i32,
    ) -> (Vec<usize>, Vec<CardInfo>) {
        self.deck.advance_enchant_durations(dec_stage)
    }

    pub(super) fn mark_hand_temporary(&mut self, indices: &[usize]) -> bool {
        let Some(card_ids) = self.deck.mark_temporary(indices) else {
            return false;
        };
        for card_id in card_ids {
            if !self.expiring_temporary.contains(&card_id) {
                self.expiring_temporary.push(card_id);
            }
        }
        true
    }

    pub(super) fn track_temporary(&mut self, index: usize) {
        let Some(card_id) = self.deck.hand_id(index) else {
            return;
        };
        if !self.expiring_temporary.contains(&card_id) {
            self.expiring_temporary.push(card_id);
        }
    }

    pub(super) fn add_pending_temporary(&mut self, card: CardInfo) -> CardInfo {
        let index = self.deck.hand().len();
        let card = self.add_to_hand(card);
        if let Some(card_id) = self.deck.hand_id(index) {
            self.pending_temporary.push(card_id);
        }
        card
    }

    pub(super) fn expire_temporary(&mut self) -> Vec<usize> {
        self.deck.expire_temporary(
            &std::mem::take(&mut self.expiring_temporary),
            &std::mem::take(&mut self.persisting_temporary),
        )
    }

    pub(super) fn persist_temporary(&mut self, indices: &[usize]) -> bool {
        self.deck.persist_temporary(indices)
    }
}
