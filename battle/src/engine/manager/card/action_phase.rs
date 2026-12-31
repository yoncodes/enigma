use sonettobuf::CardInfo;

use super::{CardCommandError, CardManager, CardRefillStage, deck::CardInstanceId};

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ActionPhaseCards {
    completed_hand: Vec<CardInfo>,
    post_action_refilled: Option<Vec<CardInfo>>,
    refilled_hand_ids: Vec<(CardInstanceId, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefilledCardSource {
    pub owner_uid: i64,
    pub draw_index: usize,
    pub drawn_skill_id: i32,
    pub composed_skill_id: i32,
}

impl ActionPhaseCards {
    fn complete(&mut self, hand: &[CardInfo]) {
        self.completed_hand = hand.to_vec();
        self.post_action_refilled = None;
        self.refilled_hand_ids.clear();
    }

    fn begin_post_action_refill(&mut self, hand: &[CardInfo]) {
        self.completed_hand = hand.to_vec();
        self.post_action_refilled = Some(Vec::new());
        self.refilled_hand_ids.clear();
    }

    pub(super) fn record_refill(&mut self, stage: CardRefillStage, card: &CardInfo) {
        if stage == CardRefillStage::AfterActions
            && let Some(refilled) = &mut self.post_action_refilled
        {
            refilled.push(card.clone());
        }
    }

    fn clear(&mut self) {
        self.completed_hand.clear();
        self.post_action_refilled = None;
        self.refilled_hand_ids.clear();
    }

    fn post_action_refill(&self) -> Option<(&[CardInfo], &[CardInfo])> {
        self.post_action_refilled
            .as_deref()
            .map(|refilled| (self.completed_hand.as_slice(), refilled))
    }
}

impl CardManager {
    pub(super) fn complete_action_phase(&mut self, carried_cards: &[(i64, i32)]) {
        for card in self.team_cards.extract_if(.., |card| {
            card.uid
                .zip(card.skill_id)
                .is_some_and(|identity| carried_cards.contains(&identity))
        }) {
            self.deck.add_to_hand(card);
        }
        let hand = self.hand().to_vec();
        self.action_phase.complete(&hand);
    }

    pub(super) fn begin_post_action_refill(&mut self) {
        let hand = self.hand().to_vec();
        self.action_phase.begin_post_action_refill(&hand);
    }

    pub fn post_action_refill(&self) -> Option<(&[CardInfo], &[CardInfo])> {
        self.action_phase.post_action_refill()
    }

    pub(super) fn settle_refill_card(
        &mut self,
        stage: CardRefillStage,
        card: CardInfo,
        ordinary_draw: bool,
    ) -> Vec<i64> {
        self.add_to_hand(card.clone());
        self.record_phase_refill(stage, card);
        let owners = self.compose_adjacent();
        if stage == CardRefillStage::AfterActions && ordinary_draw {
            self.track_refilled_card();
        }
        owners
    }

    fn track_refilled_card(&mut self) {
        let Some(draw_index) = self
            .action_phase
            .post_action_refilled
            .as_ref()
            .and_then(|drawn| drawn.len().checked_sub(1))
        else {
            return;
        };
        let Some(index) = self.hand().len().checked_sub(1) else {
            return;
        };
        let Some(id) = self.deck.hand_id(index) else {
            return;
        };
        if let Some((_, index)) = self
            .action_phase
            .refilled_hand_ids
            .iter_mut()
            .find(|(tracked, _)| *tracked == id)
        {
            *index = draw_index;
        } else {
            self.action_phase.refilled_hand_ids.push((id, draw_index));
        }
    }

    pub(crate) fn refilled_hand(
        &self,
    ) -> impl Iterator<Item = (usize, &CardInfo, RefilledCardSource)> {
        self.hand().iter().enumerate().filter_map(|(index, card)| {
            let id = self.deck.hand_id(index)?;
            let &(_, draw_index) = self
                .action_phase
                .refilled_hand_ids
                .iter()
                .find(|(tracked, _)| *tracked == id)?;
            let draw = self
                .action_phase
                .post_action_refilled
                .as_ref()?
                .get(draw_index)?;
            let source = RefilledCardSource {
                owner_uid: card.uid?,
                draw_index,
                drawn_skill_id: draw.skill_id?,
                composed_skill_id: card.skill_id?,
            };
            Some((index, card, source))
        })
    }

    pub(crate) fn observed_refill_sources(
        &self,
        before: &[CardInfo],
        drawn: &[CardInfo],
        raw_compositions: usize,
    ) -> Option<Vec<(usize, RefilledCardSource)>> {
        let mut snapshot = Self::new(before.to_vec());
        if let Some(catalog) = self.deck.catalog() {
            snapshot.set_catalog(catalog);
        }
        snapshot.rank_up.clone_from(&self.rank_up);
        snapshot.begin_post_action_refill();
        if !snapshot.compose_adjacent().is_empty() {
            return None;
        }
        let mut compositions = 0;
        for card in drawn {
            let ordinary_draw = !card.temp_card.unwrap_or_default()
                && card
                    .uid
                    .is_some_and(|uid| snapshot.is_registered_skill_card(uid, card));
            compositions += snapshot
                .settle_refill_card(CardRefillStage::AfterActions, card.clone(), ordinary_draw)
                .len();
        }
        (compositions == raw_compositions).then(|| {
            snapshot
                .refilled_hand()
                .map(|(index, _, source)| (index, source))
                .collect()
        })
    }

    pub(super) fn convert_refilled_card(
        &mut self,
        index: usize,
        owner_uid: i64,
        replacement: CardInfo,
    ) -> Result<(), CardCommandError> {
        let Some(id) = self.deck.hand_id(index) else {
            return Err(CardCommandError::InvalidCommand);
        };
        let Some(refilled) = self
            .action_phase
            .refilled_hand_ids
            .iter()
            .position(|&(card, _)| card == id)
        else {
            return Err(CardCommandError::InvalidCommand);
        };
        let current = &self.hand()[index];
        if current.uid != Some(owner_uid)
            || replacement.uid == current.uid
            || self.card_skill_rank(current) <= 0
            || self.card_skill_rank(current) != self.card_skill_rank(&replacement)
        {
            return Err(CardCommandError::InvalidCommand);
        }
        self.action_phase.refilled_hand_ids.remove(refilled);
        self.deck.hand_mut()[index] = replacement;
        Ok(())
    }

    pub(super) fn clear_action_phase(&mut self) {
        self.action_phase.clear();
    }
}
