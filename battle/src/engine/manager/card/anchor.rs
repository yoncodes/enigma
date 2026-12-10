use std::cmp::Ordering;

use sonettobuf::{CardInfo, card_info::CardType};

use super::{CardManager, deck::CardInstanceId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HandAnchor {
    card: CardInstanceId,
    anchor: Option<(CardInstanceId, Ordering)>,
}

impl CardManager {
    pub(super) fn hand_anchor(&self, index: usize, caster_uid: i64) -> Option<HandAnchor> {
        let card = self.deck.hand_id(index)?;
        let anchor = self
            .hand()
            .iter()
            .position(|card| is_anchor(card, caster_uid))
            .and_then(|anchor| Some((self.deck.hand_id(anchor)?, index.cmp(&anchor))));
        Some(HandAnchor { card, anchor })
    }

    pub(crate) fn anchor_order(&self, caster_uid: i64, card_index: i32) -> Option<Ordering> {
        let played = self
            .played
            .iter()
            .find(|card| card.card_index == card_index && card.caster_uid == caster_uid)?;
        let position = played.hand_anchor?;
        if let Some((anchor, order)) = position.anchor {
            let in_hand = self.hand().iter().enumerate().any(|(index, card)| {
                is_anchor(card, caster_uid) && self.deck.hand_id(index) == Some(anchor)
            });
            let queued_later = self.played.iter().any(|card| {
                card.card_index > card_index
                    && is_anchor(&card.card, caster_uid)
                    && card.hand_anchor.is_some_and(|hand| hand.card == anchor)
            });
            if in_hand || queued_later {
                return Some(order);
            }
        }

        self.hand()
            .iter()
            .enumerate()
            .any(|(index, card)| {
                is_anchor(card, caster_uid)
                    && self
                        .deck
                        .hand_id(index)
                        .is_some_and(|id| self.restored_anchors.contains(&id))
            })
            .then_some(Ordering::Less)
    }

    pub(super) fn restore_played_card(&mut self, card: CardInfo) {
        let anchor = card.uid.is_some_and(|uid| is_anchor(&card, uid));
        let index = self.hand().len();
        self.deck.add_to_hand(card);
        if anchor {
            self.restored_anchors.extend(self.deck.hand_id(index));
        }
    }
}

fn is_anchor(card: &CardInfo, owner: i64) -> bool {
    card.uid == Some(owner) && card.card_type == Some(CardType::Skill3 as i32)
}

#[cfg(test)]
mod tests;
