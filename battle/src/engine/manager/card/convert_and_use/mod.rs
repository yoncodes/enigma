use sonettobuf::{CardExtraInfo, CardInfo};

use super::{CardManager, deck::CardInstanceId, permissions::NOT_COMPOSE};

const CONVERSION_COMPOSE_TAG: &str = "bfsg_not_compose";

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Started {
        owner_uid: i64,
    },
    Converted {
        card: Box<CardInfo>,
        index: usize,
        team_type: i32,
    },
    Used {
        owner_uid: i64,
        index: usize,
        team_type: i32,
    },
    Finished {
        owner_uid: i64,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct ConvertedCard(CardInstanceId);

impl CardManager {
    pub(crate) fn convert_incantations(
        &mut self,
        owner_uid: i64,
        team_type: i32,
        first: &[i32],
        second: &[i32],
    ) -> (Vec<ConvertedCard>, Vec<Change>) {
        let mut eligible = Vec::new();
        let mut changes = Vec::new();
        for index in 0..self.hand().len() {
            let card = &self.hand()[index];
            if card.uid != Some(owner_uid) {
                continue;
            }
            let Some(skill_id) = card.skill_id else {
                continue;
            };
            let destination = if first.contains(&skill_id) {
                skill_id
            } else if let Some(destination) = second
                .iter()
                .position(|skill| *skill == skill_id)
                .and_then(|rank| first.get(rank))
                .copied()
            {
                destination
            } else {
                continue;
            };
            let Some(id) = self.deck.hand_id(index) else {
                continue;
            };
            eligible.push(ConvertedCard(id));
            if destination != skill_id {
                let card = &mut self.deck.hand_mut()[index];
                card.skill_id = Some(destination);
                if let Some(info) = card
                    .extra_infos
                    .iter_mut()
                    .find(|info| info.key == Some(NOT_COMPOSE))
                {
                    info.values.push(CONVERSION_COMPOSE_TAG.to_owned());
                } else {
                    card.extra_infos.push(CardExtraInfo {
                        key: Some(NOT_COMPOSE),
                        values: vec![CONVERSION_COMPOSE_TAG.to_owned()],
                    });
                }
                changes.push(Change::Converted {
                    card: Box::new(card.clone()),
                    index,
                    team_type,
                });
            }
        }
        (eligible, changes)
    }

    pub(crate) fn converted_card(&self, eligible: ConvertedCard) -> Option<(usize, &CardInfo)> {
        let index = self.deck.hand_position(eligible.0)?;
        let card = self.hand().get(index)?;
        self.can_use_card(card).then_some((index, card))
    }

    pub(crate) fn use_converted_card(
        &mut self,
        eligible: ConvertedCard,
        team_type: i32,
    ) -> Option<Change> {
        let (index, card) = self.converted_card(eligible)?;
        let owner_uid = card.uid?;
        self.deck.take_for_play(index)?;
        Some(Change::Used {
            owner_uid,
            index,
            team_type,
        })
    }
}
