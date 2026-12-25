use sonettobuf::CardInfo;

use super::{CardChangeKind, CardManager, TemporaryCardKind};
use crate::engine::fight::versions::FightVersion;

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct OpeningDeal {
    cards: Option<Vec<CardInfo>>,
    layout: FightVersion,
    recording: bool,
}

impl OpeningDeal {
    fn begin(&mut self, cards: Vec<CardInfo>, layout: FightVersion) {
        self.cards = Some(cards);
        self.layout = layout;
        self.recording = true;
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    // The deal stays the fight's opening deal after round one; only further recording stops.
    fn close(&mut self) {
        self.recording = false;
    }

    fn record(&mut self, card: &CardInfo) {
        if !self.recording {
            return;
        }
        if let Some(cards) = &mut self.cards {
            cards.push(card.clone());
        }
    }

    fn record_change(
        &mut self,
        kind: CardChangeKind,
        before: &[CardInfo],
        after: &[CardInfo],
        added: Option<&CardInfo>,
        drawn: &[CardInfo],
    ) {
        if self.cards.is_none() || !self.recording {
            return;
        }
        match kind {
            CardChangeKind::GeneratedAdded
            | CardChangeKind::OwnedGeneratedAdded
            | CardChangeKind::HedoneAdded
            | CardChangeKind::CrystalAdded
            | CardChangeKind::PrecastAdded
            | CardChangeKind::UltimateAvailabilityChanged => {
                if let Some(card) = added {
                    self.record(card);
                }
            }
            CardChangeKind::Skill3Added if self.layout != FightVersion::V7 => {
                if let Some(card) = added {
                    self.record(card);
                }
            }
            CardChangeKind::UniversalAdded => {
                for card in after.iter().skip(before.len()) {
                    self.record(card);
                }
            }
            CardChangeKind::OpeningDrawn | CardChangeKind::Drawn | CardChangeKind::Refilled => {
                for card in drawn {
                    self.record(card);
                }
            }
            _ => {}
        }
    }

    fn cards(&self) -> Option<&[CardInfo]> {
        self.cards.as_deref()
    }
}

impl CardManager {
    pub(crate) fn begin_opening_deal(&mut self, layout: FightVersion) {
        self.opening_deal.begin(self.hand().to_vec(), layout);
    }

    pub fn opening_deal(&self) -> Option<&[CardInfo]> {
        self.opening_deal.cards()
    }

    pub(super) fn record_opening_temporary(&mut self, kind: TemporaryCardKind, card: &CardInfo) {
        match kind {
            TemporaryCardKind::ConfiguredSkill => {}
            TemporaryCardKind::RoundStartSkill3 if self.opening_deal.layout == FightVersion::V7 => {
            }
            TemporaryCardKind::RoundStartSkill3
            | TemporaryCardKind::GenericSkill
            | TemporaryCardKind::PrecastSkill
            | TemporaryCardKind::ConfiguredSkill3
            | TemporaryCardKind::HeroSkill => self.opening_deal.record(card),
        }
    }

    pub(super) fn record_opening_deal_change(
        &mut self,
        kind: CardChangeKind,
        before: &[CardInfo],
        after: &[CardInfo],
        added: Option<&CardInfo>,
        drawn: &[CardInfo],
    ) {
        self.opening_deal
            .record_change(kind, before, after, added, drawn);
    }

    pub(super) fn clear_opening_deal(&mut self) {
        self.opening_deal.clear();
    }

    pub(super) fn close_opening_deal(&mut self) {
        self.opening_deal.close();
    }
}
