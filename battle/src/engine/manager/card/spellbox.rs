use super::*;
use crate::engine::runtime::determinism::RoundDeterminism;

struct StockCard {
    owner: i64,
    skill: i32,
    promoted: Option<i32>,
}

impl CardManager {
    pub(crate) fn plan_deck_selection(
        &self,
        selection: DeckSelection,
        determinism: &mut RoundDeterminism,
    ) -> Vec<usize> {
        let mut eligible: Vec<_> = self
            .draw_pile()
            .iter()
            .enumerate()
            .filter_map(|(index, card)| (!self.deck.is_persistent_draw_card(card)).then_some(index))
            .collect();
        let count = match selection {
            DeckSelection::Top(count) => count,
            DeckSelection::Bottom(count) => {
                eligible.reverse();
                count
            }
            DeckSelection::BySkill { skill_id, count } => {
                eligible.retain(|&index| self.draw_pile()[index].skill_id == Some(skill_id));
                count
            }
            DeckSelection::Random { count, shuffle_all } => {
                if !shuffle_all && count >= eligible.len() {
                    return eligible;
                }
                for pos in 0..count.min(eligible.len().saturating_sub(1)) {
                    let offset = determinism
                        .card_random_index(eligible.len() - pos)
                        .expect("nonempty spellbox selection");
                    eligible.swap(pos, pos + offset);
                }
                count
            }
        };
        eligible.truncate(count);
        eligible
    }

    pub(crate) fn plan_deck_order(
        &self,
        change: &CardDeckRankUpRange,
        determinism: &mut RoundDeterminism,
    ) -> Result<Vec<usize>, CardCommandError> {
        let from = change
            .from
            .checked_sub(1)
            .ok_or(CardCommandError::InvalidCommand)?;
        let ordered = self.deck.ordered_draws();
        let mut stock = self
            .draw_pile()
            .iter()
            .map(|card| {
                let (owner, skill) = card.uid.zip(card.skill_id)?;
                self.is_incantation(card).then(|| StockCard {
                    owner,
                    skill,
                    promoted: self.next_deck_rank(owner, skill),
                })
            })
            .collect::<Vec<_>>();
        if from >= change.to || change.to > stock.len() || change.rank_delta != 1 {
            return Err(CardCommandError::InvalidCommand);
        }
        let fixed_end = ordered.min(change.to);
        if from < fixed_end
            && stock[from..fixed_end]
                .iter()
                .any(|card| card.as_ref().and_then(|card| card.promoted).is_none())
        {
            return Err(CardCommandError::InvalidCommand);
        }
        let remaining = stock[ordered..].iter().flatten();
        let mut promotable = remaining
            .clone()
            .filter(|card| card.promoted.is_some())
            .count();
        let mut promotions = change.to.saturating_sub(from.max(ordered));
        if promotable < promotions || remaining.count() < change.to.saturating_sub(ordered) {
            return Err(CardCommandError::InvalidCommand);
        }
        let mut swaps = Vec::with_capacity(change.to.saturating_sub(ordered));
        for position in ordered..change.to {
            let promoting = position >= from;
            let candidates = stock
                .iter()
                .enumerate()
                .skip(position)
                .filter_map(|(index, card)| {
                    let card = card.as_ref()?;
                    let skill = if promoting {
                        card.promoted?
                    } else {
                        if card.promoted.is_some() && promotable == promotions {
                            return None;
                        }
                        card.skill
                    };
                    Some((index, (card.owner, skill), card.promoted.is_some()))
                })
                .collect::<Vec<_>>();
            let selected = determinism
                .spellbox_draw(position)
                .and_then(|observed| candidates.iter().find(|candidate| candidate.1 == observed))
                .or_else(|| {
                    determinism
                        .card_random_index(candidates.len())
                        .map(|roll| &candidates[roll])
                })
                .ok_or(CardCommandError::InvalidCommand)?;
            stock.swap(position, selected.0);
            swaps.push(selected.0);
            promotable -= usize::from(selected.2);
            promotions -= usize::from(promoting);
        }
        Ok(swaps)
    }

    pub(crate) fn observed_spellbox_draws(&self, cards: &[CardInfo]) -> Vec<(i64, i32)> {
        cards
            .iter()
            .filter(|card| self.is_incantation(card))
            .filter_map(|card| card.uid.zip(card.skill_id))
            .collect()
    }

    fn is_incantation(&self, card: &CardInfo) -> bool {
        !card.temp_card.unwrap_or_default()
            && card.card_type != Some(sonettobuf::card_info::CardType::Skill3 as i32)
            && !self.deck.is_persistent_draw_card(card)
            && self.card_skill_rank(card) > 0
    }
}
