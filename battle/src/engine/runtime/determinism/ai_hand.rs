use std::collections::VecDeque;

use sonettobuf::CardInfo;

#[derive(Debug, Clone, Default)]
pub(super) struct AiHandDeterminism {
    opening_hands: VecDeque<Vec<CardInfo>>,
    draws: VecDeque<CardInfo>,
    play_indices: VecDeque<Vec<Option<usize>>>,
    roll_index: u64,
}

impl AiHandDeterminism {
    pub(super) fn roll_index_mut(&mut self) -> &mut u64 {
        &mut self.roll_index
    }
    pub(super) fn enqueue_opening_hand(&mut self, cards: Vec<CardInfo>) {
        if !cards.is_empty() {
            self.opening_hands.push_back(cards);
        }
    }

    pub(super) fn take_opening_hand(&mut self) -> Option<Vec<CardInfo>> {
        self.opening_hands.pop_front()
    }

    pub(super) fn replace_draws(&mut self, cards: impl IntoIterator<Item = CardInfo>) {
        self.draws.clear();
        self.draws.extend(cards);
    }

    pub(super) fn take_draw(&mut self, candidates: &[CardInfo]) -> Option<CardInfo> {
        let next = self.draws.front()?;
        let matched = candidates
            .iter()
            .find(|candidate| candidate.uid == next.uid && candidate.skill_id == next.skill_id)?
            .clone();
        self.draws.pop_front();
        Some(matched)
    }

    pub(super) fn enqueue_play_indices(&mut self, indices: Vec<Option<usize>>) {
        if !indices.is_empty() {
            self.play_indices.push_back(indices);
        }
    }

    pub(super) fn replace_play_indices(&mut self, indices: Vec<Option<usize>>) {
        self.play_indices.clear();
        self.enqueue_play_indices(indices);
    }

    pub(super) fn take_play_indices(&mut self) -> Option<Vec<Option<usize>>> {
        self.play_indices.pop_front()
    }
}
