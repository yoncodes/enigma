use super::*;

impl CardManager {
    pub fn move_card(&mut self, from_index: usize, to_index: usize) -> bool {
        if self
            .hand()
            .get(from_index)
            .is_none_or(|card| !permissions::permits(card, permissions::NOT_MOVE))
        {
            return false;
        }
        self.deck.move_card(from_index, to_index)
    }

    pub fn play_card(
        &mut self,
        card_index: usize,
        target_uid: Option<i64>,
        chosen_skill_id: Option<i32>,
        choice: Option<CardPlayChoice>,
        recorded_skill: Option<crate::engine::skill::action::SkillRequest>,
    ) -> Option<PlayedCard> {
        self.take_for_play(
            card_index,
            target_uid,
            chosen_skill_id,
            choice,
            recorded_skill,
        )
    }

    pub(super) fn resolve_play_source(
        &self,
        index: usize,
        choice: Option<&CardPlayChoice>,
    ) -> Option<PlaySource> {
        if let Some(choice) = choice {
            if self
                .hand()
                .get(index)
                .is_some_and(|card| deck::same_card(card, &choice.source))
            {
                return Some(PlaySource::Hand(index));
            }
            if let Some(index) = self
                .team_cards
                .iter()
                .rposition(|card| deck::same_card(card, &choice.source))
            {
                return Some(PlaySource::Team(index));
            }
            if let Some(index) = self.deck.matching_index(&choice.source) {
                return Some(PlaySource::Hand(index));
            }
        }
        if index < self.hand().len() {
            return Some(PlaySource::Hand(index));
        }
        index
            .checked_sub(self.hand().len())
            .filter(|index| *index < self.team_cards.len())
            .map(PlaySource::Team)
    }

    pub(super) fn play_source_card(&self, source: PlaySource) -> &CardInfo {
        match source {
            PlaySource::Hand(index) => &self.hand()[index],
            PlaySource::Team(index) => &self.team_cards[index],
        }
    }

    fn take_for_play(
        &mut self,
        card_index: usize,
        target_uid: Option<i64>,
        chosen_skill_id: Option<i32>,
        choice: Option<CardPlayChoice>,
        recorded_skill: Option<crate::engine::skill::action::SkillRequest>,
    ) -> Option<PlayedCard> {
        let recorded_skill = recorded_skill.filter(|recorded| {
            self.deck.hand().iter().any(|card| {
                card.uid == Some(recorded.source_uid) && card.skill_id == Some(recorded.skill_id)
            })
        });
        let has_choice = choice.is_some();
        let source = self.resolve_play_source(card_index, choice.as_ref())?;
        if !self.can_use_card(self.play_source_card(source)) {
            return None;
        }
        if self.played.is_empty() {
            self.committed_hand = self.hand().to_vec();
        }
        let hand_index = match source {
            PlaySource::Hand(index) => self
                .committed_hand
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    self.played
                        .iter()
                        .all(|played| played.hand_index != Some(*index))
                })
                .nth(index)
                .map(|(index, _)| index),
            PlaySource::Team(_) => None,
        };
        let resolved_skill_id = choice.as_ref().and_then(|choice| choice.played.skill_id);
        let caster_uid = choice
            .as_ref()
            .and_then(|choice| choice.played.uid)
            .filter(|uid| *uid != 0)
            .or(self.play_source_card(source).uid)
            .unwrap_or_default();
        let play_hand_position = match source {
            PlaySource::Hand(index) => Some((index, self.deck.hand().len())),
            PlaySource::Team(_) => None,
        };
        let hand_anchor = match source {
            PlaySource::Hand(index) => self.hand_anchor(index, caster_uid),
            PlaySource::Team(_) => None,
        };
        let source = match source {
            PlaySource::Hand(index) => self.deck.take_for_play(index)?,
            PlaySource::Team(index) => self.team_cards.remove(index),
        };
        let skill_id = if has_choice {
            resolved_skill_id
        } else {
            chosen_skill_id.or(source.skill_id)
        }
        .unwrap_or_default();
        if skill_id == 0 {
            return None;
        }
        let action_index = self.last_action_index() + 1;
        let history = self.played_history.entry(caster_uid).or_default();
        let history_index = history.len();
        history.push(skill_id);

        let played = PlayedCard {
            card: source,
            caster_uid,
            card_index: action_index,
            history_index,
            hand_index,
            play_hand_position,
            hand_anchor,
            skill_id,
            judged_rank: None,
            ultimate_rank: None,
            uses_action_point: false,
            rank_change_pending: false,
            rewritten: false,
            target_uid,
            recorded_skill,
        };
        self.played.push(played.clone());
        Some(played)
    }
}
