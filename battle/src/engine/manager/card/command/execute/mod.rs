mod ai;
mod draw;
mod energy;
mod hand;
mod queue;
mod sovereign;
mod temporary;

use super::*;

pub(in crate::engine::manager::card) fn execute(
    manager: &mut CardManager,
    command: CardCommand,
) -> Result<CardChanges, CardCommandError> {
    let before = manager.hand().to_vec();
    let mut changes = match command {
        CardCommand::Setup(setup) => draw::setup(manager, setup)?,
        CardCommand::PreserveRefillFloor => draw::preserve_refill_floor(manager),
        CardCommand::PreserveDeckCount => draw::preserve_deck_count(manager),
        CardCommand::ConsumeForEffect(consume) => hand::consume_for_effect(manager, consume)?,
        CardCommand::Move {
            origin,
            from_index,
            to_index,
        } => hand::move_card(manager, origin, from_index, to_index)?,
        CardCommand::UseUniversal(use_card) => hand::use_universal(manager, use_card)?,
        CardCommand::Dissolve { origin, card_index } => {
            hand::dissolve(manager, origin, card_index)?
        }
        CardCommand::InitialSovereignBoost(boost) => sovereign::initial_boost(manager, boost)?,
        CardCommand::ShiftSovereign {
            origin,
            owner_uid,
            distance,
            team_type,
        } => sovereign::shift(manager, origin, owner_uid, distance, team_type)?,
        CardCommand::UnlockSovereign {
            origin,
            owner_uid,
            team_type,
        } => sovereign::unlock(manager, origin, owner_uid, team_type)?,
        CardCommand::UnlockHedone(unlock) => hand::unlock_hedone(manager, unlock)?,
        CardCommand::ChargeSovereign {
            origin,
            owner_uid,
            kind,
            after_card_index,
            team_type,
        } => sovereign::charge(
            manager,
            origin,
            owner_uid,
            kind,
            after_card_index,
            team_type,
        )?,
        CardCommand::InsertSovereign(insert) => sovereign::insert(manager, insert)?,
        CardCommand::AddGenerated(add) => hand::add_generated(manager, add)?,
        CardCommand::AddSkill3(add) => hand::add_skill3(manager, add)?,
        CardCommand::AddHedone(add) => hand::add_hedone(manager, add)?,
        CardCommand::AddUniversal(add) => hand::add_universal(manager, add)?,
        CardCommand::RemoveByTuning {
            origin,
            index,
            team_type,
        } => hand::remove_by_tuning(manager, origin, index, team_type)?,
        CardCommand::DiscardDeviceCard {
            origin,
            index,
            team_type,
        } => hand::discard_device_card(manager, origin, index, team_type)?,
        CardCommand::AddDeviceDiscardCard {
            origin,
            card,
            skill_id,
            team_type,
        } => hand::add_device_discard_card(manager, origin, card, skill_id, team_type)?,
        CardCommand::RemoveUnreadyUltimate {
            origin,
            owner_uid,
            index,
            team_type,
        } => hand::remove_unready_ultimate(manager, origin, owner_uid, index, team_type)?,
        CardCommand::RedealKeepRanks { .. } => return Err(CardCommandError::InvalidCommand),
        CardCommand::ApplyRedealKeepRanks(redeal) => {
            draw::apply_redeal_keep_ranks(manager, redeal)?
        }
        CardCommand::AddTemporary(add) => temporary::add_temporary(manager, add)?,
        CardCommand::AddEnchantedTemporary(add) => {
            temporary::add_enchanted_temporary(manager, add)?
        }
        CardCommand::AddCrystal(add) => temporary::add_crystal(manager, add)?,
        CardCommand::AddPrecast(add) => temporary::add_precast(manager, add)?,
        CardCommand::AddTuningPrecast {
            origin,
            card,
            team_type,
        } => temporary::add_tuning_precast(manager, origin, card, team_type)?,
        CardCommand::AddSelectedPrecast(add) => temporary::add_selected_precast(manager, add)?,
        CardCommand::AddBattleSelectionCard(add) => {
            temporary::add_battle_selection_card(manager, add)?
        }
        CardCommand::AddMissingPrecast(add) => temporary::add_missing_precast(manager, add)?,
        CardCommand::ChangeToTemporary(change) => temporary::change_to_temporary(manager, change)?,
        CardCommand::EnchantHand(change) => hand::enchant_hand(manager, change)?,
        CardCommand::AdvanceEnchantDuration(change) => {
            hand::advance_enchant_duration(manager, change)
        }
        CardCommand::MarkTemporary(change) => temporary::mark_temporary(manager, change)?,
        CardCommand::PersistTemporary(change) => temporary::persist_temporary(manager, change)?,
        CardCommand::ExpireTemporary { origin } => temporary::expire_temporary(manager, origin),
        CardCommand::ReleaseStoredPrecasts {
            origin,
            owner_uid,
            buff_uid,
            immediate,
        } => CardChanges {
            drawn: manager.release_stored_precasts(owner_uid, buff_uid, immediate),
            ..CardChanges::new(Some(origin), CardChangeKind::StoredPrecastsReturned)
        },
        CardCommand::Play(play) => hand::play(manager, play)?,
        CardCommand::Draw(draw) => draw::draw(manager, draw)?,
        CardCommand::DealOpening(draw) => draw::deal_opening(manager, draw)?,
        CardCommand::RecycleDrawPile { origin, team_type } => {
            draw::recycle_draw_pile(manager, origin, team_type)?
        }
        CardCommand::RefillOne(refill) => draw::refill_one(manager, refill)?,
        CardCommand::ConvertRefilled(convert) => draw::convert_refilled(manager, convert)?,
        CardCommand::SetUltimateAvailability(set) => hand::set_ultimate_availability(manager, set)?,
        CardCommand::DealAiHand(deal) => ai::deal_ai_hand(manager, deal),
        CardCommand::ComposeAiHand { origin } => ai::compose_ai_hand(manager, origin),
        CardCommand::CommitAiQueueSlots(commit) => ai::commit_ai_queue_slots(manager, commit),
        CardCommand::SettleAiPlayedCards(settle) => ai::settle_ai_played_cards(manager, settle),
        CardCommand::RefillAiHandBatch(refill) => ai::refill_ai_hand_batch(manager, refill),
        CardCommand::PrepareAiSkill(prepare) => ai::prepare_ai_skill(manager, prepare)?,
        CardCommand::RefreshAiQueue(refresh) => ai::refresh_ai_queue(manager, refresh),
        CardCommand::SetAiQueue(set) => ai::set_ai_queue(manager, set),
        CardCommand::ConsumeAiQueueHead(consume) => ai::consume_ai_queue_head(manager, consume),
        CardCommand::RecordAiCast(record) => ai::record_ai_cast(manager, record),
        CardCommand::SetTeamCards(set) => ai::set_team_cards(manager, set),
        CardCommand::RemoveOwner(remove) => hand::remove_owner(manager, remove, &[])?,
        CardCommand::RemoveDefeatedAiOwner { owner, defeated } => {
            hand::remove_owner(manager, owner, &defeated)?
        }
        CardCommand::InvalidateAiOwner(invalidate) => ai::invalidate_ai_owner(manager, invalidate)?,
        CardCommand::ReplaceOwnerSkills(replace) => {
            hand::replace_owner_skills(manager, replace, CardChangeKind::OwnerSkillsReplaced)?
        }
        CardCommand::ReplaceUpgradeSkills(replace) => {
            hand::replace_owner_skills(manager, replace, CardChangeKind::UpgradeSkillsReplaced)?
        }
        CardCommand::InvalidatePlayed(invalid) => queue::invalidate_played(manager, invalid)?,
        CardCommand::ComposeAdjacent { origin } => hand::compose_adjacent(manager, origin),
        CardCommand::ComposeOpeningPair { origin } => hand::compose_opening_pair(manager, origin),
        CardCommand::AllocateEnergy(allocation) => energy::allocate_energy(manager, allocation)?,
        CardCommand::ChangeBasicEnergy(change) => energy::change_basic_energy(manager, change)?,
        CardCommand::ClearEnergy { origin } => energy::clear_energy(manager, origin),
        CardCommand::ChangeHandLimit(change) => hand::change_hand_limit(manager, change)?,
        CardCommand::SetTuningHandLimit(change) => hand::set_tuning_hand_limit(manager, change)?,
        CardCommand::ClearHandLimit {
            origin,
            dealt_slots,
        } => hand::clear_hand_limit(manager, origin, dealt_slots),
        CardCommand::RankUpQueued {
            origin,
            after_card_index,
            count,
            levels,
        } => queue::rank_up_queued(manager, origin, after_card_index, count, levels)?,
        CardCommand::RewriteQueuedRanks { origin, upgrades } => {
            queue::rewrite_queued_ranks(manager, origin, upgrades)?
        }
        CardCommand::StampAreaRedOrBlue { origin, colors } => {
            queue::stamp_area_red_or_blue(manager, origin, colors)?
        }
        CardCommand::ChangeQueuedRanks { origin, changes } => {
            queue::change_queued_ranks(manager, origin, changes)?
        }
        CardCommand::RankUpHand(change) => hand::rank_up_hand(manager, change)?,
        CardCommand::DeleteDeckCards {
            origin, indices, ..
        } => draw::delete_deck_cards(manager, origin, indices)?,
        CardCommand::ExtractDeckCards {
            origin, indices, ..
        } => draw::extract_deck_cards(manager, origin, indices)?,
        CardCommand::RankUpDeckRange(change) => draw::rank_up_deck_range(manager, change)?,
        CardCommand::CompleteActionPhase {
            origin,
            carried_cards,
        } => queue::complete_action_phase(manager, origin, &carried_cards),
        CardCommand::BeginPostActionRefill { origin } => {
            draw::begin_post_action_refill(manager, origin)
        }
        CardCommand::ResolvePlayedRanks { origin } => queue::resolve_played_ranks(manager, origin),
        CardCommand::RecordCastChannel(record) => queue::record_cast_channel(manager, record)?,
        CardCommand::ResolveCastChannel { origin, buff_uid } => {
            queue::resolve_cast_channel(manager, origin, buff_uid)?
        }
        CardCommand::RemoveCastChannel { origin, buff_uid } => {
            queue::remove_cast_channel(manager, origin, buff_uid)?
        }
        CardCommand::QueueUseCard(queue) => queue::queue_use_card(manager, *queue)?,
        CardCommand::QueueAssistAction { origin, card } => {
            let assist_action = Some(manager.queue_assist_action(card));
            CardChanges {
                assist_action,
                ..CardChanges::new(Some(origin), CardChangeKind::AssistActionQueued)
            }
        }
        CardCommand::AppendHeroCard { origin, card } => {
            manager.deck.push_hand(card.clone());
            CardChanges {
                added: Some(card),
                ..CardChanges::new(Some(origin), CardChangeKind::HeroCardAppended)
            }
        }
    };
    let after = manager.hand().to_vec();
    manager.record_opening_deal_change(
        changes.kind,
        &before,
        &after,
        changes.added.as_ref(),
        &changes.drawn,
    );
    changes.before = before;
    changes.after = after;
    Ok(changes)
}

impl CardChanges {
    pub(crate) fn use_card_queued(queued: QueuedUseCard) -> Self {
        Self {
            queued_use_card: Some(queued),
            ..Self::new(None, CardChangeKind::UseCardQueued)
        }
    }

    fn new(origin: Option<CommandOrigin>, kind: CardChangeKind) -> Self {
        Self {
            origin,
            kind,
            before: Vec::new(),
            after: Vec::new(),
            added: None,
            played: None,
            drawn: Vec::new(),
            composed_owners: Vec::new(),
            operation: None,
            queued_use_card: None,
            assist_action: None,
            rank_results: Vec::new(),
            area_cards: Vec::new(),
            consumed_indices: Vec::new(),
            expired_indices: Vec::new(),
            stored_precasts: Vec::new(),
            consumed_owner_uid: None,
            consumption_kind: None,
            hand_limit: None,
            owner_removal: None,
            sovereign_boost: None,
            ai_invalidations: Vec::new(),
            ai_queue: None,
            team_cards: None,
            entity: None,
        }
    }
}
