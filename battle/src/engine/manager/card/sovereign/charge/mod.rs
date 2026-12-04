use super::{
    CardChange, CardCommandError, CardManager, MAX_ENHANCEMENT_LEVEL, SovereignState, state,
};
use crate::engine::fight::rules::Side;
use sonettobuf::{CardInfo, card_data::CardDataKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SovereignEnhancement {
    Single,
    Mass,
    Support,
    Recovery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SovereignChargeTarget {
    Hand(usize),
    Queued(i32),
}

fn required_state(card: &CardInfo) -> Result<SovereignState, CardCommandError> {
    state(card)
        .map_err(|_| CardCommandError::InvalidCommand)?
        .ok_or(CardCommandError::InvalidCommand)
}

impl SovereignState {
    pub(super) fn level(&self, kind: SovereignEnhancement) -> u8 {
        match kind {
            SovereignEnhancement::Single => self.strengthen.first,
            SovereignEnhancement::Mass => self.strengthen.second,
            SovereignEnhancement::Support => self.strengthen.third,
            SovereignEnhancement::Recovery => self.strengthen.fourth,
        }
    }

    fn level_mut(&mut self, kind: SovereignEnhancement) -> &mut u8 {
        match kind {
            SovereignEnhancement::Single => &mut self.strengthen.first,
            SovereignEnhancement::Mass => &mut self.strengthen.second,
            SovereignEnhancement::Support => &mut self.strengthen.third,
            SovereignEnhancement::Recovery => &mut self.strengthen.fourth,
        }
    }
}

impl CardManager {
    pub(crate) fn charge_target(
        &self,
        owner_uid: i64,
        kind: SovereignEnhancement,
        after_index: i32,
    ) -> Result<Option<SovereignChargeTarget>, CardCommandError> {
        if let Some((index, card)) = self
            .hand()
            .iter()
            .enumerate()
            .find(|(_, card)| card.uid == Some(owner_uid) && Self::is_sovereign(card))
        {
            return Ok((required_state(card)?.level(kind) < MAX_ENHANCEMENT_LEVEL)
                .then_some(SovereignChargeTarget::Hand(index)));
        }
        if let Some(played) = self.played().iter().find(|played| {
            played.card.uid == Some(owner_uid)
                && Self::is_sovereign(&played.card)
                && played.card_index > after_index
        }) {
            return Ok(
                (required_state(&played.card)?.level(kind) < MAX_ENHANCEMENT_LEVEL)
                    .then_some(SovereignChargeTarget::Queued(played.card_index)),
            );
        }
        Ok(None)
    }

    pub(in crate::engine::manager::card) fn charge_sovereign(
        &mut self,
        owner_uid: i64,
        kind: SovereignEnhancement,
        after_card_index: i32,
        team_type: i32,
    ) -> Result<CardChange, CardCommandError> {
        if owner_uid == 0 || !Side::Attacker.is(team_type) || after_card_index < 0 {
            return Err(CardCommandError::InvalidCommand);
        }
        let target = self
            .charge_target(owner_uid, kind, after_card_index)?
            .ok_or(CardCommandError::InvalidCommand)?;
        let card = match target {
            SovereignChargeTarget::Hand(index) => self.deck.hand_mut().get_mut(index),
            SovereignChargeTarget::Queued(card_index) => self
                .played
                .iter_mut()
                .find(|played| played.card_index == card_index)
                .map(|played| &mut played.card),
        }
        .filter(|card| card.uid == Some(owner_uid))
        .ok_or(CardCommandError::InvalidCommand)?;
        let mut state = required_state(card)?;
        *state.level_mut(kind) += 1;
        card.card_dataes
            .iter_mut()
            .find(|data| data.key == Some(CardDataKey::Unnamed as i32))
            .ok_or(CardCommandError::InvalidCommand)?
            .value =
            Some(serde_json::to_string(&state).map_err(|_| CardCommandError::InvalidCommand)?);
        Ok(CardChange::SovereignCharged {
            card: card.clone(),
            target,
            team_type,
        })
    }
}
