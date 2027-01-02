use super::*;

pub(super) fn setup(
    manager: &mut CardManager,
    setup: CardSetup,
) -> Result<CardChanges, CardCommandError> {
    if setup.deck_num < 0
        || setup
            .draw_pile
            .iter()
            .any(|card| card.temp_card.unwrap_or_default())
    {
        return Err(CardCommandError::InvalidCommand);
    }
    manager.reset(setup.hand, setup.draw_pile, setup.deck_num);
    Ok(CardChanges::new(None, CardChangeKind::Setup))
}

pub(super) fn preserve_refill_floor(manager: &mut CardManager) -> CardChanges {
    manager.preserve_refill_floor();
    CardChanges::new(None, CardChangeKind::Setup)
}

pub(super) fn preserve_deck_count(manager: &mut CardManager) -> CardChanges {
    manager.preserve_deck_count();
    CardChanges::new(None, CardChangeKind::Setup)
}

pub(super) fn apply_redeal_keep_ranks(
    manager: &mut CardManager,
    redeal: CardRedealKeepRanks,
) -> Result<CardChanges, CardCommandError> {
    if redeal.replacements.len() != manager.redealable_count() {
        return Err(CardCommandError::InvalidCommand);
    }
    manager.redeal_keep_ranks(redeal.replacements);
    Ok(CardChanges {
        team_cards: Some(manager.team_cards().to_vec()),
        ..CardChanges::new(Some(redeal.origin), CardChangeKind::RedealtKeepRanks)
    })
}

pub(super) fn draw(
    manager: &mut CardManager,
    draw: CardDraw,
) -> Result<CardChanges, CardCommandError> {
    let mut operation = None;
    if draw.count == 0 {
        return Err(CardCommandError::InvalidCommand);
    }
    let cards = manager.draw(draw.count);
    if !cards.is_empty() {
        operation = Some(CardChange::CardsPush {
            cards: manager.hand().to_vec(),
            team_type: 1,
        });
    }
    Ok(CardChanges {
        operation,
        drawn: cards,
        ..CardChanges::new(Some(draw.origin), CardChangeKind::Drawn)
    })
}

pub(super) fn deal_opening(
    manager: &mut CardManager,
    draw: CardOpeningDraw,
) -> Result<CardChanges, CardCommandError> {
    if draw.cards.is_empty() || !manager.deal_opening_cards(&draw.cards, draw.normal_deck_draws) {
        return Err(CardCommandError::InvalidCommand);
    }
    Ok(CardChanges {
        drawn: draw.cards,
        ..CardChanges::new(Some(draw.origin), CardChangeKind::OpeningDrawn)
    })
}

pub(super) fn recycle_draw_pile(
    manager: &mut CardManager,
    origin: CommandOrigin,
    team_type: i32,
) -> Result<CardChanges, CardCommandError> {
    if team_type == 0 {
        return Err(CardCommandError::InvalidCommand);
    }
    let deck_num = manager
        .recycle_draw_pile()
        .ok_or(CardCommandError::InvalidCommand)?;
    let operation = Some(CardChange::DeckCount {
        deck_num,
        team_type,
    });
    Ok(CardChanges {
        operation,
        ..CardChanges::new(Some(origin), CardChangeKind::DrawPileRecycled)
    })
}

pub(super) fn refill_one(
    manager: &mut CardManager,
    refill: CardRefillOne,
) -> Result<CardChanges, CardCommandError> {
    if refill.card.skill_id.unwrap_or_default() <= 0 {
        return Err(CardCommandError::InvalidCommand);
    }
    if refill.consume_draw_pile && !manager.consume_draw_card(&refill.card) {
        return Err(CardCommandError::InvalidCommand);
    }
    let owners =
        manager.settle_refill_card(refill.stage, refill.card.clone(), refill.consume_draw_pile);
    if refill.consume_deck {
        manager.set_deck_num(manager.deck_num().saturating_sub(1));
    }
    Ok(CardChanges {
        drawn: vec![refill.card],
        composed_owners: owners,
        ..CardChanges::new(Some(refill.origin), CardChangeKind::Refilled)
    })
}

pub(super) fn convert_refilled(
    manager: &mut CardManager,
    convert: CardConvertRefilled,
) -> Result<CardChanges, CardCommandError> {
    manager.convert_refilled_card(convert.index, convert.owner_uid, convert.card.clone())?;
    Ok(CardChanges {
        operation: Some(CardChange::ConvertRefilled {
            index: convert.index,
            card: convert.card,
            team_type: convert.team_type,
        }),
        ..CardChanges::new(Some(convert.origin), CardChangeKind::RefilledConverted)
    })
}

pub(super) fn extract_deck_cards(
    manager: &mut CardManager,
    origin: CommandOrigin,
    indices: Vec<usize>,
) -> Result<CardChanges, CardCommandError> {
    let drawn = manager
        .deck
        .extract_cards(indices)
        .ok_or(CardCommandError::InvalidCommand)?;
    let operation = manager.refill_consumes_deck().then(|| {
        manager.deck_num = manager
            .deck_num
            .saturating_sub(i32::try_from(drawn.len()).unwrap_or(i32::MAX))
            .max(0);
        CardChange::DeckCount {
            deck_num: manager.deck_num(),
            team_type: 1,
        }
    });
    Ok(CardChanges {
        operation,
        drawn,
        ..CardChanges::new(Some(origin), CardChangeKind::Drawn)
    })
}

pub(super) fn delete_deck_cards(
    manager: &mut CardManager,
    origin: CommandOrigin,
    indices: Vec<usize>,
) -> Result<CardChanges, CardCommandError> {
    let cards = manager
        .deck
        .delete_cards(indices)
        .ok_or(CardCommandError::InvalidCommand)?;
    if !manager.preserve_deck_count {
        let removed = i32::try_from(cards.len()).unwrap_or(i32::MAX);
        manager.deck_num = manager.deck_num.saturating_sub(removed).max(0);
        manager.deck_capacity = manager.deck_capacity.saturating_sub(removed).max(0);
    }
    Ok(CardChanges {
        operation: Some(CardChange::DeckDeleted { cards }),
        ..CardChanges::new(Some(origin), CardChangeKind::DeckCardsDeleted)
    })
}

pub(super) fn rank_up_deck_range(
    manager: &mut CardManager,
    change: CardDeckRankUpRange,
) -> Result<CardChanges, CardCommandError> {
    let mut rank_results = Vec::new();
    rank_results.extend(
        manager
            .rank_up_deck_range(&change)?
            .into_iter()
            .map(|change| CardRankResult::Changed(Box::new(change))),
    );
    Ok(CardChanges {
        rank_results,
        ..CardChanges::new(Some(change.origin), CardChangeKind::DeckTopRanksChanged)
    })
}

pub(super) fn begin_post_action_refill(
    manager: &mut CardManager,
    origin: CommandOrigin,
) -> CardChanges {
    manager.begin_post_action_refill();
    CardChanges::new(Some(origin), CardChangeKind::PostActionRefillStarted)
}
