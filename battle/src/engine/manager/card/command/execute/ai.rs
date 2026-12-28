use super::*;

pub(super) fn deal_ai_hand(manager: &mut CardManager, deal: CardDealAiHand) -> CardChanges {
    manager.deal_ai_hand(deal.cards);
    CardChanges::new(Some(deal.origin), CardChangeKind::AiHandDealt)
}

pub(super) fn compose_ai_hand(manager: &mut CardManager, origin: CommandOrigin) -> CardChanges {
    let owners = manager.compose_ai_hand();
    CardChanges {
        composed_owners: owners,
        ..CardChanges::new(Some(origin), CardChangeKind::AiHandComposed)
    }
}

pub(super) fn commit_ai_queue_slots(
    manager: &mut CardManager,
    commit: CardCommitAiQueueSlots,
) -> CardChanges {
    manager.commit_ai_queue_slots(&commit.indices);
    CardChanges::new(Some(commit.origin), CardChangeKind::AiQueueSlotsCommitted)
}

pub(super) fn settle_ai_played_cards(
    manager: &mut CardManager,
    settle: CardSettleAiPlayedCards,
) -> CardChanges {
    let owners = manager.settle_ai_played_cards(&settle.defeated);
    CardChanges {
        composed_owners: owners,
        ..CardChanges::new(Some(settle.origin), CardChangeKind::AiPlayedCardsSettled)
    }
}

pub(super) fn refill_ai_hand_batch(
    manager: &mut CardManager,
    refill: CardRefillAiHandBatch,
) -> CardChanges {
    let owners = manager.refill_ai_hand_batch(refill.cards, &refill.defeated);
    CardChanges {
        composed_owners: owners,
        ..CardChanges::new(Some(refill.origin), CardChangeKind::AiHandRefilled)
    }
}

pub(super) fn prepare_ai_skill(
    manager: &mut CardManager,
    prepare: CardPrepareAiSkill,
) -> Result<CardChanges, CardCommandError> {
    if prepare.owner_uid == 0 || prepare.skill_id <= 0 {
        return Err(CardCommandError::InvalidCommand);
    }
    manager.prepared_ai_skills.push(PreparedAiSkill {
        owner_uid: prepare.owner_uid,
        skill_id: prepare.skill_id,
    });
    Ok(CardChanges::new(
        Some(prepare.origin),
        CardChangeKind::AiSkillPrepared,
    ))
}

pub(super) fn refresh_ai_queue(
    manager: &mut CardManager,
    refresh: CardRefreshAiQueue,
) -> CardChanges {
    let owners = manager.refresh_ai_queue(refresh.cards);
    CardChanges {
        composed_owners: owners,
        ..CardChanges::new(Some(refresh.origin), CardChangeKind::AiQueueRefreshed)
    }
}

pub(super) fn set_ai_queue(manager: &mut CardManager, set: CardSetAiQueue) -> CardChanges {
    manager.set_ai_queue(set.cards);
    let ai_queue = Some(manager.ai_queue().to_vec());
    CardChanges {
        ai_queue,
        ..CardChanges::new(Some(set.origin), CardChangeKind::AiQueueSet)
    }
}

pub(super) fn consume_ai_queue_head(
    manager: &mut CardManager,
    consume: CardConsumeAiQueueHead,
) -> CardChanges {
    manager.consume_ai_queue_head(consume.owner_uid);
    let ai_queue = Some(manager.ai_queue().to_vec());
    CardChanges {
        ai_queue,
        ..CardChanges::new(Some(consume.origin), CardChangeKind::AiQueueHeadConsumed)
    }
}

pub(super) fn record_ai_cast(manager: &mut CardManager, record: CardRecordAiCast) -> CardChanges {
    manager.ai_casters.push(record.owner_uid);
    CardChanges::new(Some(record.origin), CardChangeKind::AiCastRecorded)
}

pub(super) fn set_team_cards(manager: &mut CardManager, set: CardSetTeamCards) -> CardChanges {
    manager.set_team_cards(set.cards);
    let team_cards = Some(manager.team_cards().to_vec());
    CardChanges {
        team_cards,
        ..CardChanges::new(Some(set.origin), CardChangeKind::TeamCardsSet)
    }
}

pub(super) fn invalidate_ai_owner(
    manager: &mut CardManager,
    invalidate: CardInvalidateAiOwner,
) -> Result<CardChanges, CardCommandError> {
    if invalidate.owner_uid == 0 || invalidate.team_type == 0 {
        return Err(CardCommandError::InvalidCommand);
    }
    let ai_invalidations = manager
        .invalidate_ai_owner(invalidate.owner_uid)
        .into_iter()
        .map(|(card_index, card)| CardInvalidatedAi {
            card_index,
            team_type: invalidate.team_type,
            config_effect: invalidate.origin.key.opcode,
            card,
        })
        .collect();
    Ok(CardChanges {
        ai_invalidations,
        ..CardChanges::new(Some(invalidate.origin), CardChangeKind::AiCardsInvalidated)
    })
}
