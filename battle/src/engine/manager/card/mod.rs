use crate::engine::fight::rules::Side;
use std::collections::{HashMap, HashSet};

mod action_phase;
pub mod ai;
mod ai_hand;
mod anchor;
pub mod change;
mod command;
mod conduit_energy;
pub(crate) mod convert_and_use;
pub mod deck;
pub mod draw;
pub mod enchant;
pub mod energy;
mod hedone_card;
pub mod op;
mod opening;
mod permissions;
mod redeal;
pub use action_phase::RefilledCardSource;
pub(crate) use permissions::consumes_action_point;
pub mod pool;
pub(crate) mod prepared;
mod sovereign;
pub use sovereign::{SovereignChargeTarget, SovereignEnhancement};
pub mod start;
mod statistics;
mod stored_precast;
pub mod temp;
pub mod types;

pub(crate) use ai_hand::DEFENDER_HAND_SIZE;
pub use change::CardChange;
pub use command::{
    CARD_ENERGY_CLEAR_ORIGIN, CARD_PLAY_ORIGIN, CardAddCrystal, CardAddEnchantedTemporary,
    CardAddGenerated, CardAddHedone, CardAddMissingPrecast, CardAddPrecast, CardAddSkill3,
    CardAddTemporary, CardAddUniversal, CardAdvanceEnchantDuration, CardChangeKind, CardChanges,
    CardCommand, CardCommandError, CardCommitAiQueueSlots, CardConsumeAiQueueHead,
    CardConsumeForEffect, CardConsumptionKind, CardConvertRefilled, CardDealAiHand,
    CardDeckRankUpRange, CardEnchantHand, CardEnergyAllocation, CardEnergyChange,
    CardHandLimitChange, CardInitialSovereignBoost, CardInsertSovereign, CardInvalidateAiOwner,
    CardInvalidatePlayed, CardMarkTemporary, CardOpeningDraw, CardPersistTemporary, CardPlay,
    CardQueueUse, CardRankChange, CardRankFailure, CardRankResult, CardRecordAiCast,
    CardRecordCastChannel, CardRedealKeepRanks, CardRefillAiHandBatch, CardRefillOne,
    CardRefillStage, CardRefreshAiQueue, CardRemoveOwner, CardReplaceOwnerSkills, CardSetAiQueue,
    CardSetTeamCards, CardSetUltimateAvailability, CardSettleAiPlayedCards, CardSetup,
    CardUnlockHedone, CardUseUniversal, DeckSelection, HandCardRankUp, QueuedCardRankChange,
    QueuedCardRankUp, QueuedUseCard, SovereignBoostChange, TemporaryCardKind,
};
pub use deck::CardDeck;
pub(crate) use deck::CardInstanceId;
pub use enchant::EnchantedType;
pub use op::CardOpType;
pub use prepared::{CardPrepareAiSkill, PreparedAiSkill};
pub use start::hand_size;
pub use temp::{battle_selection_card, precast_card, selected_precast_card, temp_card};
pub use types::{CardPlayChoice, PlayedCard, QueuedAssistAction, UniversalCardSkill};

use sonettobuf::CardInfo;

#[derive(Debug, Clone, PartialEq)]
pub enum CastChannelState {
    Pending(Vec<CardInfo>),
    Resolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompletedCastRank {
    pub caster_uid: i64,
    pub skill_id: i32,
    pub card_index: i32,
    pub judged_rank: i32,
    pub ultimate_rank: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CardManager {
    deck: CardDeck,
    team_cards: Vec<CardInfo>,
    deck_num: i32,
    deck_capacity: i32,
    ai_queue: Vec<CardInfo>,
    ai_hand: ai_hand::AiHand,
    prepared_ai_skills: Vec<PreparedAiSkill>,
    cleaned_owners: HashSet<i64>,
    played: Vec<PlayedCard>,
    completed_cast_ranks: Vec<CompletedCastRank>,
    assist_actions: Vec<QueuedAssistAction>,
    ai_casters: Vec<i64>,
    committed_hand: Vec<CardInfo>,
    restored_anchors: Vec<CardInstanceId>,
    refilled: Vec<CardInfo>,
    action_phase: action_phase::ActionPhaseCards,
    opening_deal: opening::OpeningDeal,
    rank_up: HashMap<(i64, i32), i32>,
    queued_use_cards: Vec<QueuedUseCard>,
    cast_channels: HashMap<i64, CastChannelState>,
    played_history: HashMap<i64, Vec<i32>>,
    expiring_temporary: Vec<CardInstanceId>,
    pending_temporary: Vec<CardInstanceId>,
    persisting_temporary: Vec<CardInstanceId>,
    stored_precasts: HashMap<(i64, i64), stored_precast::Storage>,
    hand_limit_bonus: i32,
    tuning_hand_limit_bonus: i32,
    dealt_hand_limit_bonus: usize,
    refill_floor: usize,
    next_round_defender_action_floor: usize,
    preserve_deck_count: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CardRefill {
    pub drawn: Vec<CardInfo>,
    pub composed_owners: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardStateSnapshot {
    pub hand: Vec<CardInfo>,
    pub deck_num: i32,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionQueueCardState {
    pub hand: Vec<CardInfo>,
    pub deck_num: i32,
    pub team_type: i32,
}

struct DeckRankUpStep {
    deck_index: usize,
    owner_uid: i64,
    card_index: i32,
    next_skill_id: i32,
    rank_delta: i32,
}

#[derive(Clone, Copy)]
enum PlaySource {
    Hand(usize),
    Team(usize),
}

impl CardManager {
    pub(crate) fn record_small_round_end_defender_count(&mut self, count: usize) {
        self.next_round_defender_action_floor = count;
    }

    pub(crate) fn clear_next_round_defender_action_floor(&mut self) {
        self.next_round_defender_action_floor = 0;
    }

    pub(crate) fn next_round_defender_action_floor(&self) -> usize {
        self.next_round_defender_action_floor
    }
    pub fn action_queue_state(&self, team_type: i32) -> ActionQueueCardState {
        ActionQueueCardState {
            hand: self.visible_cards().cloned().collect(),
            deck_num: self.deck_num(),
            team_type,
        }
    }

    pub fn state_snapshot(&self, team_type: i32) -> CardStateSnapshot {
        CardStateSnapshot {
            hand: self.hand().to_vec(),
            deck_num: self.deck_num(),
            team_type,
        }
    }

    pub(crate) fn visible_state_snapshot(&self, team_type: i32) -> CardStateSnapshot {
        CardStateSnapshot {
            hand: self.visible_cards().cloned().collect(),
            deck_num: self.deck_num(),
            team_type,
        }
    }

    pub(crate) fn set_catalog(&mut self, catalog: crate::catalog::BattleCatalog) {
        self.deck = std::mem::take(&mut self.deck).with_catalog(catalog);
        self.ai_hand.set_catalog(catalog);
    }

    pub(crate) fn execute_command(
        &mut self,
        command: CardCommand,
    ) -> Result<CardChanges, CardCommandError> {
        command::execute(self, command)
    }

    pub fn new(hand: Vec<CardInfo>) -> Self {
        Self {
            deck: CardDeck::new(hand),
            team_cards: Vec::new(),
            deck_num: 0,
            deck_capacity: 0,
            ai_queue: Vec::new(),
            ai_hand: ai_hand::AiHand::default(),
            prepared_ai_skills: Vec::new(),
            cleaned_owners: HashSet::new(),
            played: Vec::new(),
            completed_cast_ranks: Vec::new(),
            assist_actions: Vec::new(),
            ai_casters: Vec::new(),
            committed_hand: Vec::new(),
            restored_anchors: Vec::new(),
            refilled: Vec::new(),
            action_phase: action_phase::ActionPhaseCards::default(),
            opening_deal: opening::OpeningDeal::default(),
            rank_up: HashMap::new(),
            queued_use_cards: Vec::new(),
            cast_channels: HashMap::new(),
            played_history: HashMap::new(),
            expiring_temporary: Vec::new(),
            pending_temporary: Vec::new(),
            persisting_temporary: Vec::new(),
            stored_precasts: HashMap::new(),
            hand_limit_bonus: 0,
            tuning_hand_limit_bonus: 0,
            dealt_hand_limit_bonus: 0,
            refill_floor: 0,
            next_round_defender_action_floor: 0,
            preserve_deck_count: false,
        }
    }

    pub fn with_draw_pile(hand: Vec<CardInfo>, draw_pile: Vec<CardInfo>) -> Self {
        Self {
            deck: CardDeck::with_draw_pile(hand, draw_pile),
            team_cards: Vec::new(),
            deck_num: 0,
            deck_capacity: 0,
            ai_queue: Vec::new(),
            ai_hand: ai_hand::AiHand::default(),
            prepared_ai_skills: Vec::new(),
            cleaned_owners: HashSet::new(),
            played: Vec::new(),
            completed_cast_ranks: Vec::new(),
            assist_actions: Vec::new(),
            ai_casters: Vec::new(),
            committed_hand: Vec::new(),
            restored_anchors: Vec::new(),
            refilled: Vec::new(),
            action_phase: action_phase::ActionPhaseCards::default(),
            opening_deal: opening::OpeningDeal::default(),
            rank_up: HashMap::new(),
            queued_use_cards: Vec::new(),
            cast_channels: HashMap::new(),
            played_history: HashMap::new(),
            expiring_temporary: Vec::new(),
            pending_temporary: Vec::new(),
            persisting_temporary: Vec::new(),
            stored_precasts: HashMap::new(),
            hand_limit_bonus: 0,
            tuning_hand_limit_bonus: 0,
            dealt_hand_limit_bonus: 0,
            refill_floor: 0,
            next_round_defender_action_floor: 0,
            preserve_deck_count: false,
        }
    }

    pub fn hand(&self) -> &[CardInfo] {
        self.deck.hand()
    }

    pub(crate) fn hand_with_ids(&self) -> impl Iterator<Item = (CardInstanceId, &CardInfo)> {
        self.deck.hand_with_ids()
    }

    pub fn plan_effect_consumption(&self, owner_uid: i64) -> Vec<(usize, i32)> {
        self.hand()
            .iter()
            .enumerate()
            .filter(|(_, card)| self.is_registered_skill_card(owner_uid, card))
            .map(|(index, card)| (index, self.card_skill_rank(card)))
            .collect()
    }

    pub fn normal_hand_len(&self) -> usize {
        self.hand()
            .iter()
            .filter(|card| !card.temp_card.unwrap_or_default() && !enchant::waives_hand_limit(card))
            .count()
    }

    pub fn hand_limit_bonus(&self) -> i32 {
        self.hand_limit_bonus
    }

    pub(crate) fn tuning_hand_limit_bonus(&self) -> i32 {
        self.tuning_hand_limit_bonus
    }

    pub(crate) fn dealt_hand_limit_bonus(&self) -> usize {
        self.dealt_hand_limit_bonus
    }

    pub(crate) fn has_hand_limit_to_settle(&self, dealt_slots: usize) -> bool {
        self.hand_limit_bonus != 0 || self.dealt_hand_limit_bonus != 0 || dealt_slots != 0
    }

    pub fn refill_floor(&self) -> usize {
        self.refill_floor
    }

    pub fn refill_consumes_deck(&self) -> bool {
        !self.preserve_deck_count
    }

    pub(crate) fn preserve_refill_floor(&mut self) {
        self.refill_floor = self.normal_hand_len();
    }

    pub(crate) fn preserve_deck_count(&mut self) {
        self.preserve_deck_count = true;
    }

    pub(crate) fn add_hand_limit_bonus(&mut self, delta: i32) {
        self.hand_limit_bonus = self.hand_limit_bonus.saturating_add(delta);
    }

    pub(crate) fn clear_hand_limit_bonus(&mut self, dealt_slots: usize) {
        self.dealt_hand_limit_bonus = dealt_slots;
        self.hand_limit_bonus = 0;
    }

    pub fn team_cards(&self) -> &[CardInfo] {
        &self.team_cards
    }

    pub(crate) fn visible_cards(&self) -> impl Iterator<Item = &CardInfo> {
        self.hand().iter().chain(self.team_cards())
    }

    pub(crate) fn visible_card(&self, index: usize) -> Option<&CardInfo> {
        self.visible_cards().nth(index)
    }

    fn set_team_cards(&mut self, cards: Vec<CardInfo>) {
        self.team_cards = cards;
    }

    fn remove_owner_cards(
        &mut self,
        owner_uid: i64,
        team_type: i32,
        defeated: &[i64],
    ) -> Option<Vec<i64>> {
        if !Side::Attacker.is(team_type) {
            return self.remove_ai_owner_cards(owner_uid, defeated);
        }
        if !self.cleaned_owners.insert(owner_uid) {
            return None;
        }
        let removed = self.deck.remove_owner_cards(owner_uid);
        self.remove_stored_precasts(owner_uid);
        if !self.preserve_deck_count {
            self.deck_num = self.deck_num.saturating_sub(removed.undrawn).max(0);
            self.deck_capacity = self.deck_capacity.saturating_sub(removed.total).max(0);
        }
        self.team_cards.retain(|card| card.uid != Some(owner_uid));
        Some(Vec::new())
    }

    pub(crate) fn hand_mut(&mut self) -> &mut [CardInfo] {
        self.deck.hand_mut()
    }

    pub(crate) fn resync_hand(&mut self, hand: Vec<CardInfo>) {
        self.deck.replace_hand(hand);
    }

    pub fn reset(&mut self, hand: Vec<CardInfo>, draw_pile: Vec<CardInfo>, deck_num: i32) {
        let catalog = self.deck.attached_catalog();
        self.deck = CardDeck::with_draw_pile(hand, draw_pile);
        if let Some(catalog) = catalog {
            self.deck = std::mem::take(&mut self.deck).with_catalog(catalog);
        }
        self.team_cards.clear();
        self.prepared_ai_skills.clear();
        self.deck_num = deck_num;
        self.deck_capacity = deck_num;
        self.played.clear();
        self.completed_cast_ranks.clear();
        self.assist_actions.clear();
        self.ai_casters.clear();
        self.committed_hand.clear();
        self.restored_anchors.clear();
        self.refilled.clear();
        self.clear_action_phase();
        self.clear_opening_deal();
        self.queued_use_cards.clear();
        self.cast_channels.clear();
        self.played_history.clear();
        self.expiring_temporary.clear();
        self.pending_temporary.clear();
        self.persisting_temporary.clear();
        self.stored_precasts.clear();
        self.dealt_hand_limit_bonus = 0;
        self.refill_floor = 0;
        self.preserve_deck_count = false;
    }

    pub fn seed(&mut self, fight: &sonettobuf::Fight) {
        for entity in crate::engine::manager::entities(fight) {
            self.register_skill_groups(entity);
        }
    }

    pub(super) fn begin_round(&mut self) {
        self.played.clear();
        self.completed_cast_ranks.clear();
        self.assist_actions.clear();
        self.ai_casters.clear();
        self.committed_hand.clear();
        self.restored_anchors.clear();
        self.refilled.clear();
        self.clear_action_phase();
        self.close_opening_deal();
        self.queued_use_cards.clear();
        self.begin_precast_round();
        for card_id in std::mem::take(&mut self.pending_temporary) {
            if !self.expiring_temporary.contains(&card_id) {
                self.expiring_temporary.push(card_id);
            }
            if !self.persisting_temporary.contains(&card_id) {
                self.persisting_temporary.push(card_id);
            }
        }
    }

    pub fn queued_use_cards(&self) -> &[QueuedUseCard] {
        &self.queued_use_cards
    }

    pub fn completed_cast_ranks(&self) -> &[CompletedCastRank] {
        &self.completed_cast_ranks
    }

    pub(crate) fn queue_use_card(&mut self, card: QueuedUseCard) {
        self.queued_use_cards.push(card);
    }

    pub(crate) fn record_cast_channel(&mut self, buff_uid: i64, cards: Vec<CardInfo>) {
        self.cast_channels
            .insert(buff_uid, CastChannelState::Pending(cards));
    }

    pub fn cast_channel(&self, buff_uid: i64) -> Option<&CastChannelState> {
        self.cast_channels.get(&buff_uid)
    }

    pub(crate) fn resolve_cast_channel(&mut self, buff_uid: i64) -> bool {
        let Some(state) = self.cast_channels.get_mut(&buff_uid) else {
            return false;
        };
        *state = CastChannelState::Resolved;
        true
    }

    pub(crate) fn remove_cast_channel(&mut self, buff_uid: i64) -> bool {
        self.cast_channels.remove(&buff_uid).is_some()
    }

    fn replace_owner_skills(
        &mut self,
        owner_uid: i64,
        base_group1: &[i32],
        base_group2: &[i32],
        replacement_group1: &[i32],
        replacement_group2: &[i32],
    ) {
        self.deck.replace_owner_skills(
            owner_uid,
            base_group1,
            base_group2,
            replacement_group1,
            replacement_group2,
        );
        self.register_skill_group(owner_uid, replacement_group1);
        self.register_skill_group(owner_uid, replacement_group2);
    }

    pub fn deck_num(&self) -> i32 {
        self.deck_num
    }

    pub fn set_deck_num(&mut self, deck_num: i32) {
        self.deck_num = deck_num;
    }

    pub(crate) fn recycle_draw_pile(&mut self) -> Option<i32> {
        self.deck.recycle_draw_pile().then(|| {
            self.deck_num = self.deck_capacity;
            self.deck_num
        })
    }

    pub(crate) fn can_recycle_draw_pile(&self) -> bool {
        self.deck.can_recycle_draw_pile()
    }

    pub fn into_hand(self) -> Vec<CardInfo> {
        self.deck.into_hand()
    }

    pub fn played(&self) -> &[PlayedCard] {
        &self.played
    }

    pub fn assist_actions(&self) -> &[QueuedAssistAction] {
        &self.assist_actions
    }

    pub(crate) fn is_assist_action(&self, source_uid: i64, card_index: i32) -> bool {
        card_index > 0
            && self.assist_actions.iter().any(|assist| {
                assist.card_index == card_index && assist.card.uid == Some(source_uid)
            })
    }

    pub(crate) fn last_action_index(&self) -> i32 {
        self.played
            .iter()
            .map(|played| played.card_index)
            .chain(self.assist_actions.iter().map(|assist| assist.card_index))
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn queue_assist_action(&mut self, card: CardInfo) -> QueuedAssistAction {
        let action = QueuedAssistAction {
            card_index: self.last_action_index() + 1,
            card,
        };
        self.assist_actions.push(action.clone());
        action
    }

    pub(crate) fn acted_this_round(&self, owner_uid: i64) -> bool {
        self.ai_casters.contains(&owner_uid)
            || self
                .played
                .iter()
                .any(|played| played.caster_uid == owner_uid)
    }

    pub(crate) fn committed_hand(&self) -> &[CardInfo] {
        &self.committed_hand
    }

    pub(crate) fn invalidate_played(&mut self, card_index: i32, restore: bool) -> Option<CardInfo> {
        let index = self
            .played
            .iter()
            .position(|played| played.card_index == card_index)?;
        let card = self.played.remove(index).card;
        if restore {
            self.restore_played_card(card.clone());
        }
        Some(card)
    }

    pub fn refilled(&self) -> &[CardInfo] {
        &self.refilled
    }

    pub(crate) fn record_action_point_use(&mut self, card_index: i32, used: bool) {
        if let Some(played) = self
            .played
            .iter_mut()
            .find(|played| played.card_index == card_index)
        {
            played.uses_action_point = used;
        }
    }

    pub(crate) fn record_phase_refill(&mut self, stage: CardRefillStage, card: CardInfo) {
        self.action_phase.record_refill(stage, &card);
        self.record_refill(card);
    }

    pub(crate) fn record_refill(&mut self, card: CardInfo) {
        self.refilled.push(card);
    }

    pub fn generated(&self) -> &[CardInfo] {
        self.deck.generated()
    }

    pub fn draw_pile(&self) -> &[CardInfo] {
        self.deck.draw_pile()
    }

    pub(crate) fn redeal_pool(&self) -> Vec<CardInfo> {
        self.deck
            .draw_pile()
            .iter()
            .chain(self.deck.discard_pile().iter())
            .cloned()
            .collect()
    }

    pub(crate) fn ordered_draw(&self) -> Option<&CardInfo> {
        (self.deck.ordered_draws() > 0)
            .then(|| self.draw_pile().first())
            .flatten()
    }

    pub(crate) fn redealable_cards(&self) -> impl Iterator<Item = &CardInfo> {
        let catalog = self.deck.catalog();
        self.hand()
            .iter()
            .filter(move |card| is_redealable(card, catalog))
    }

    pub(crate) fn redealable_count(&self) -> usize {
        self.redealable_cards().count()
    }

    fn add_universal_cards(&mut self, count: i32, skill: UniversalCardSkill) {
        for _ in 0..count {
            self.deck.add_to_hand(CardInfo {
                uid: Some(0),
                skill_id: Some(skill.id()),
                temp_card: Some(false),
                ..Default::default()
            });
        }
    }

    fn use_universal(&mut self, universal_index: usize, target_index: usize) -> Option<i64> {
        if universal_index == target_index {
            return None;
        }
        let universal = self.hand().get(universal_index)?;
        let target = self.hand().get(target_index)?;
        let owner_uid = target.uid.filter(|uid| *uid != 0)?;
        let target_skill = target.skill_id?;
        if universal.skill_id != Some(UniversalCardSkill::RankOne.id())
            || self.card_skill_rank(target) != 1
            || deck::has_enchant_type(target, EnchantedType::Lorenz)
        {
            return None;
        }
        let next_skill = self.rank_up.get(&(owner_uid, target_skill)).copied()?;
        let mut result = target.clone();
        result.skill_id = Some(next_skill);
        self.deck
            .combine_universal(universal_index, target_index, result)?;
        Some(owner_uid)
    }

    fn redeal_keep_ranks(&mut self, replacements: Vec<CardInfo>) {
        let catalog = self.deck.catalog();
        let mut replacements = replacements.into_iter();
        for card in self
            .deck
            .hand_mut()
            .iter_mut()
            .filter(|card| is_redealable(card, catalog))
        {
            let Some(mut replacement) = replacements.next() else {
                break;
            };
            let rank = catalog
                .map(|catalog| catalog.card_skill_rank(card))
                .unwrap_or_else(|| card.card_effect.unwrap_or_default());
            let owner_uid = replacement.uid.unwrap_or_default();
            let skill_id = replacement.skill_id.unwrap_or_default();
            replacement.skill_id = Some(redeal_skill(&self.rank_up, owner_uid, skill_id, rank));
            replacement.energy = card.energy;
            replacement.enchants = std::mem::take(&mut card.enchants);
            *card = replacement;
        }
    }

    pub(crate) fn consume_draw_card(&mut self, card: &CardInfo) -> bool {
        self.deck.consume_draw_card(card)
    }

    pub(crate) fn deal_opening_cards(
        &mut self,
        cards: &[CardInfo],
        normal_deck_draws: usize,
    ) -> bool {
        if normal_deck_draws > cards.len() || !self.deck.deal_from_draw_pile(cards) {
            return false;
        }
        self.deck_num = self
            .deck_num
            .saturating_sub(i32::try_from(normal_deck_draws).unwrap_or(i32::MAX));
        true
    }

    pub fn draw(&mut self, count: usize) -> Vec<CardInfo> {
        self.deck.draw(count)
    }

    pub fn refill_to(
        &mut self,
        hand_size: usize,
        mut draw: impl FnMut() -> Option<CardInfo>,
    ) -> CardRefill {
        let mut refill = CardRefill::default();
        while self.normal_hand_len() < hand_size {
            let Some(card) = draw() else { break };
            self.deck.add_to_hand(card.clone());
            refill.drawn.push(card);
            refill
                .composed_owners
                .extend(self.deck.compose_adjacent(&self.rank_up));
        }
        refill
    }

    pub fn compose_adjacent(&mut self) -> Vec<i64> {
        self.deck.compose_adjacent(&self.rank_up)
    }

    pub fn add_basic_card_energy(&mut self, delta: i32, count: i32) {
        let catalog = self.deck.catalog();
        for card in self.deck.hand_mut().iter_mut().filter(|card| {
            !card.temp_card.unwrap_or_default()
                && (1..=3).contains(
                    &catalog
                        .map(|catalog| catalog.card_skill_rank(card))
                        .unwrap_or_else(|| card.card_effect.unwrap_or_default()),
                )
        }) {
            *card.energy.get_or_insert(0) += delta * count;
        }
    }

    pub fn clear_energy(&mut self) {
        for card in self.deck.hand_mut() {
            card.energy = Some(0);
        }
    }

    pub(super) fn register_skill_groups(&mut self, entity: &sonettobuf::FightEntityInfo) {
        let Some(owner_uid) = entity.uid else { return };
        self.register_skill_group(owner_uid, &entity.skill_group1);
        self.register_skill_group(owner_uid, &entity.skill_group2);
    }

    fn register_skill_group(&mut self, owner_uid: i64, skills: &[i32]) {
        for pair in skills.windows(2) {
            self.rank_up.insert((owner_uid, pair[0]), pair[1]);
        }
    }

    fn is_registered_skill_card(&self, owner_uid: i64, card: &CardInfo) -> bool {
        let Some(skill_id) = card.skill_id else {
            return false;
        };
        card.uid == Some(owner_uid)
            && self.rank_up.iter().any(|(&(uid, lower), &higher)| {
                uid == owner_uid && (lower == skill_id || higher == skill_id)
            })
    }

    fn consume_for_effect(&mut self, owner_uid: i64, indices: &[usize]) -> bool {
        if indices.windows(2).any(|pair| pair[0] >= pair[1])
            || indices.iter().any(|&index| {
                self.hand()
                    .get(index)
                    .is_none_or(|card| !self.is_registered_skill_card(owner_uid, card))
            })
        {
            return false;
        }
        for &index in indices.iter().rev() {
            self.deck
                .take_for_play(index)
                .expect("validated card index remains present");
        }
        true
    }

    pub fn add_to_hand(&mut self, card: CardInfo) -> CardInfo {
        self.add_to_hand_for(card.uid.unwrap_or_default(), card)
    }

    pub fn add_to_hand_for(&mut self, _target_uid: i64, card: CardInfo) -> CardInfo {
        self.deck.add_to_hand(card)
    }

    pub(super) fn set_ultimate_availability(&mut self, card: CardInfo, available: bool) -> bool {
        let present = self.deck.hand().iter().any(|current| {
            current.uid == card.uid
                && current.skill_id == card.skill_id
                && current.temp_card == card.temp_card
        });
        if present == available {
            return false;
        }
        if available {
            self.deck.add_to_hand(card.clone());
            self.record_refill(card);
            return true;
        }
        if self.deck.take_matching(&card).is_none() {
            return false;
        }
        if let Some(index) = self.refilled.iter().rposition(|refilled| {
            refilled.uid == card.uid
                && refilled.skill_id == card.skill_id
                && refilled.temp_card == card.temp_card
        }) {
            self.refilled.remove(index);
        }
        true
    }

    pub fn compose(&mut self, indices: &[usize], result: CardInfo) -> Option<CardInfo> {
        self.deck.compose(indices, result)
    }

    pub fn dissolve(&mut self, index: usize, replacement: Option<CardInfo>) -> Option<CardInfo> {
        self.deck.dissolve(index, replacement)
    }
}

fn redeal_skill(
    rank_up: &HashMap<(i64, i32), i32>,
    owner_uid: i64,
    mut skill_id: i32,
    rank: i32,
) -> i32 {
    for _ in 1..rank {
        let Some(next) = rank_up.get(&(owner_uid, skill_id)).copied() else {
            break;
        };
        skill_id = next;
    }
    skill_id
}

fn is_redealable(card: &CardInfo, catalog: Option<crate::catalog::BattleCatalog>) -> bool {
    let Some(skill_id) = card.skill_id else {
        return false;
    };
    !card.temp_card.unwrap_or_default()
        && card.uid.unwrap_or_default() != 0
        && card.card_type.unwrap_or_default() == sonettobuf::card_info::CardType::None as i32
        && !crate::engine::skill::effect::catalog::configured_is_big_skill(skill_id)
        && catalog.is_some_and(|catalog| {
            !catalog.is_special_power_card(skill_id) && !catalog.is_energy_card(skill_id)
        })
}

#[cfg(test)]
mod tests;

mod ai_queue;
mod play;
mod rank;
mod spellbox;
mod temporary;
