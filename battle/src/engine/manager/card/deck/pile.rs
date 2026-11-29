use sonettobuf::CardInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StockOrigin {
    Authored,
    Precast,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct CardPile {
    cards: Vec<CardInfo>,
    origins: Vec<StockOrigin>,
}

impl CardPile {
    pub(super) fn authored(cards: Vec<CardInfo>) -> Self {
        Self {
            origins: vec![StockOrigin::Authored; cards.len()],
            cards,
        }
    }

    pub(super) fn cards(&self) -> &[CardInfo] {
        &self.cards
    }

    pub(super) fn cards_mut(&mut self) -> &mut [CardInfo] {
        &mut self.cards
    }

    pub(super) fn authored_cards(&self) -> impl Iterator<Item = &CardInfo> {
        self.cards
            .iter()
            .zip(&self.origins)
            .filter_map(|(card, origin)| (*origin == StockOrigin::Authored).then_some(card))
    }

    pub(super) fn remove(&mut self, index: usize) -> (CardInfo, StockOrigin) {
        (self.cards.remove(index), self.origins.remove(index))
    }

    pub(super) fn push(&mut self, card: CardInfo, origin: StockOrigin) {
        self.cards.push(card);
        self.origins.push(origin);
    }

    pub(super) fn append(&mut self, mut incoming: Self) {
        self.cards.append(&mut incoming.cards);
        self.origins.append(&mut incoming.origins);
    }

    pub(super) fn take(&mut self, count: usize) -> Self {
        Self {
            cards: self.cards.drain(..count).collect(),
            origins: self.origins.drain(..count).collect(),
        }
    }

    pub(super) fn remove_owner(&mut self, uid: i64) {
        let mut origins = std::mem::take(&mut self.origins).into_iter();
        self.cards.retain(|card| {
            let origin = origins.next().expect("each stock card has an origin");
            if card.uid == Some(uid) {
                return false;
            }
            self.origins.push(origin);
            true
        });
    }
}
