use sonettobuf::BeginRoundOper;

use super::{Candidate, CardManager, CardOpType, Support};

pub struct ObservedCardPick {
    pub prefix: Vec<ObservedQueuedCard>,
    pub hand_index: usize,
    pub source_uid: i64,
    pub skill_id: i32,
    pub target_uid: i64,
}

pub struct ObservedQueuedCard {
    pub operation: BeginRoundOper,
    pub source_uid: i64,
    pub skill_id: i32,
}

impl ObservedCardPick {
    pub(super) fn follows(&self, generated: &[BeginRoundOper], cards: &CardManager) -> bool {
        generated.len() == self.prefix.len()
            && cards.played().len() == self.prefix.len()
            && generated.iter().zip(cards.played()).zip(&self.prefix).all(
                |((operation, card), captured)| {
                    same_play(operation, &captured.operation)
                        && card.card.uid == Some(captured.source_uid)
                        && card.skill_id == captured.skill_id
                },
            )
    }

    pub(super) fn select<'a>(
        &self,
        best: &Candidate,
        candidates: &'a [Candidate],
        cards: &CardManager,
    ) -> Option<&'a Candidate> {
        let ordinary = |candidate: &Candidate| {
            candidate.support == Support::None
                && candidate.chosen_skill_id.is_none()
                && !candidate.free
                && candidate.strength.is_some_and(|(rate, _)| rate > 0)
                && cards
                    .visible_card(candidate.card_index)
                    .is_some_and(|card| {
                        !card.temp_card.unwrap_or_default() && card.energy.unwrap_or_default() == 0
                    })
        };
        if !ordinary(best) || best.target_uid != self.target_uid {
            return None;
        }
        candidates.iter().find(|candidate| {
            candidate.card_index == self.hand_index
                && candidate.source_uid == self.source_uid
                && candidate.skill_id == self.skill_id
                && candidate.target_uid == self.target_uid
                && candidate.normal_ap == best.normal_ap
                && candidate.strength.map(|(_, rank)| rank) == best.strength.map(|(_, rank)| rank)
                && ordinary(candidate)
        })
    }
}

pub fn same_play(a: &BeginRoundOper, b: &BeginRoundOper) -> bool {
    a.oper_type == Some(CardOpType::PlayCard.id())
        && a.oper_type == b.oper_type
        && a.param1 == b.param1
        && a.param2.unwrap_or_default() == b.param2.unwrap_or_default()
        && a.param3.unwrap_or_default() == b.param3.unwrap_or_default()
        && a.to_id == b.to_id
        && a.card_param1.as_deref().unwrap_or_default()
            == b.card_param1.as_deref().unwrap_or_default()
}
