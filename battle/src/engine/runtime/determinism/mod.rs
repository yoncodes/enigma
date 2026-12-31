use std::collections::{HashMap, HashSet, VecDeque};

use sonettobuf::CardInfo;

use crate::engine::{
    manager::card::{CardPlayChoice, RefilledCardSource},
    skill::action::SkillRequest,
};

mod ai_hand;
mod bullet_chance;
mod catapult;
mod condition_outcomes;
mod conduit_aim;
mod conduit_chance;
mod hand_enchant;
mod paid_card_rank;
mod previous_card_repeat;
mod random_buff;
mod status_grant;
mod ultimate_repeat;
pub use bullet_chance::{BulletCharge, BulletConditionRoll};
pub use catapult::CatapultChoice;
pub use condition_outcomes::ConditionOutcomes;
pub use conduit_aim::{ConduitAimChoice, ConduitAimSlot};
pub use conduit_chance::ConduitConditionRoll;
pub use hand_enchant::{HandEnchantCard, HandEnchantChoice};
pub use paid_card_rank::PaidCardRankChoice;
pub use previous_card_repeat::PreviousCardRepeatRoll;
pub use random_buff::{CopiedBuffChoice, RandomBuffChoice, RandomBuffCopyChoice};
pub use status_grant::StatusGrantObservation;
pub use ultimate_repeat::UltimateRepeatTargets;

type StartDeckSeed = (Vec<CardInfo>, Vec<CardInfo>, Vec<CardInfo>, usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillTargetChoice {
    pub skill_id: i32,
    pub source_uid: i64,
    pub target_code: i32,
    pub targets: Vec<i64>,
    pub additional_targets: Vec<i64>,
    pub crit_targets: Vec<i64>,
    pub additional_crit_targets: Vec<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiSkillChoice {
    pub source_uid: i64,
    pub skill_id: i32,
    pub target_uid: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelegatedCasterChoice {
    pub source_uid: i64,
    pub skill_id: i32,
    pub card_index: i32,
    pub child: Option<SkillRequest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrystalReuseChoice {
    pub source_uid: i64,
    pub skill_id: i32,
    pub result_skill_id: i32,
    pub success: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QteAllyBuffChoice {
    pub owner_uid: i64,
    pub buff_id: i32,
    pub granted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoxieReductionResistanceChoice {
    pub producer_id: i32,
    pub source_uid: i64,
    pub target_uid: i64,
    pub resisted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConditionRandomChoice {
    pub skill_id: i32,
    pub source_uid: i64,
    pub opcode: i32,
    pub roll: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandRankChoice {
    pub opcode: i32,
    pub owner_uid: i64,
    pub hand_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefillConversionChoice {
    pub hand_index: usize,
    pub source: RefilledCardSource,
    pub target_uid: i64,
    pub skill_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandCardChoice {
    pub skill_id: i32,
    pub opcode: i32,
    pub hand_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfusedTargetChoice {
    pub source_uid: i64,
    pub skill_id: i32,
    pub card_index: i32,
    pub target_uid: i64,
}

#[derive(Debug, Clone, Default)]
pub struct RoundDeterminism {
    pub skill_targets: Vec<SkillTargetChoice>,
    confused_targets: Vec<ConfusedTargetChoice>,
    conduit_aims: VecDeque<ConduitAimChoice>,
    start_decks: VecDeque<StartDeckSeed>,
    card_draws: VecDeque<CardInfo>,
    spellbox_draws: Vec<(i64, i32)>,
    crystal_cards: VecDeque<CardInfo>,
    card_plays: VecDeque<CardPlayChoice>,
    condition_random_choices: Vec<ConditionRandomChoice>,
    bullet_condition_rolls: Vec<BulletConditionRoll>,
    ultimate_repeat_targets: Vec<UltimateRepeatTargets>,
    status_grants: Vec<StatusGrantObservation>,
    condition_outcomes: Vec<ConditionOutcomes>,
    conduit_condition_rolls: Vec<ConduitConditionRoll>,
    previous_card_repeat_rolls: Vec<PreviousCardRepeatRoll>,
    hidden_crit_choices: HashMap<(i32, i64), VecDeque<bool>>,
    indirect_heal_crit_choices: HashMap<(i32, i64, i64), VecDeque<bool>>,
    periodic_origin_crits: HashMap<(i32, i64, i64), bool>,
    scheduled_dot_crit_choices: HashMap<(i32, i64, i64), VecDeque<bool>>,
    shell_moxie_choices: VecDeque<bool>,
    crystal_reuse_choices: VecDeque<CrystalReuseChoice>,
    qte_ally_buff_choices: VecDeque<QteAllyBuffChoice>,
    delegated_caster_choices: HashMap<(i64, i32, i32), Option<SkillRequest>>,
    moxie_reduction_resistance_choices: VecDeque<MoxieReductionResistanceChoice>,
    additional_crit_choices: HashMap<(i32, i64, i64), VecDeque<bool>>,
    next_ai_card_snapshots: VecDeque<Vec<CardInfo>>,
    ai_hand: ai_hand::AiHandDeterminism,
    ai_skill_snapshots: VecDeque<Vec<AiSkillChoice>>,
    random_skill_choices: VecDeque<i32>,
    scripted_random_skills: HashSet<i32>,
    random_buff_choices: VecDeque<i32>,
    random_buff_pools: VecDeque<RandomBuffChoice>,
    random_buff_copies: VecDeque<RandomBuffCopyChoice>,
    catapult_choices: Vec<CatapultChoice>,
    hand_rank_choices: VecDeque<HandRankChoice>,
    paid_card_ranks: VecDeque<PaidCardRankChoice>,
    hand_card_choices: VecDeque<HandCardChoice>,
    hand_enchant_choices: Vec<HandEnchantChoice>,
    refill_conversion_choices: VecDeque<RefillConversionChoice>,
    card_energy_allocations: VecDeque<Vec<CardInfo>>,
    clue_positions: VecDeque<(i32, i64, i32, i32)>,
    permille_rolls: VecDeque<i32>,
    crit_seed: u64,
    crit_roll_index: u64,
    card_seed: u64,
    card_roll_index: u64,
    lua_random_state: Option<[u64; 4]>,
}

impl RoundDeterminism {
    pub fn with_seed(seed: u64) -> Self {
        Self {
            crit_seed: seed,
            card_seed: seed,
            ..Default::default()
        }
    }

    pub fn enqueue_start_decks(&mut self, ai_deck: Vec<CardInfo>, player_deck: Vec<CardInfo>) {
        self.start_decks
            .push_back((ai_deck, player_deck, Vec::new(), 0));
    }

    pub fn enqueue_opening_seed(
        &mut self,
        ai_deck: Vec<CardInfo>,
        player_deck: Vec<CardInfo>,
        card_draws: Vec<CardInfo>,
        reserved_ultimate_slots: usize,
    ) {
        self.start_decks
            .push_back((ai_deck, player_deck, card_draws, reserved_ultimate_slots));
    }

    pub fn take_start_decks(&mut self) -> Option<StartDeckSeed> {
        self.start_decks.pop_front()
    }

    pub fn enqueue_card_draws(&mut self, cards: Vec<CardInfo>) {
        self.card_draws.extend(cards);
    }

    pub fn has_queued_card_draw(&self) -> bool {
        !self.card_draws.is_empty()
    }

    pub(crate) fn replace_spellbox_draws(&mut self, draws: Vec<(i64, i32)>) {
        self.spellbox_draws = draws;
    }

    pub(crate) fn spellbox_draw(&self, position: usize) -> Option<(i64, i32)> {
        self.spellbox_draws.get(position).copied()
    }

    pub fn clear_card_draws(&mut self) {
        self.card_draws.clear();
    }

    pub fn draw_cards(&mut self, candidates: &[CardInfo], count: usize) -> Vec<CardInfo> {
        (0..count)
            .filter_map(|_| {
                if let Some(candidate) = self.take_card_draw(candidates) {
                    return Some(candidate);
                }
                let index =
                    random_index(self.card_seed, &mut self.card_roll_index, candidates.len())?;
                Some(candidates[index].clone())
            })
            .collect()
    }

    pub fn deal_cards(
        &mut self,
        candidates: &[CardInfo],
        basics: &[CardInfo],
        count: usize,
    ) -> Vec<CardInfo> {
        let mut cards = self.draw_cards(candidates, count);
        crate::engine::manager::card::draw::cover_basics(basics, &mut cards);
        cards
    }

    pub fn redeal_cards(
        &mut self,
        candidates: &[CardInfo],
        basics: &[CardInfo],
        count: usize,
    ) -> Vec<CardInfo> {
        use crate::engine::manager::card::draw::same_card;

        if candidates.is_empty() || count == 0 {
            return Vec::new();
        }
        let mut unique_pool = Vec::new();
        for candidate in candidates {
            if !unique_pool
                .iter()
                .any(|existing| same_card(existing, candidate))
            {
                unique_pool.push(candidate.clone());
            }
        }
        let mut cycle: Vec<CardInfo> = Vec::new();
        let mut cards = Vec::with_capacity(count);
        for _ in 0..count {
            if let Some(queued) = self.take_card_draw(candidates) {
                if let Some(index) = cycle.iter().position(|entry| same_card(entry, &queued)) {
                    cycle.remove(index);
                }
                cards.push(queued);
                continue;
            }
            if cycle.is_empty() {
                cycle = unique_pool.clone();
            }
            let previous = cards.last();
            let eligible: Vec<usize> = (0..cycle.len())
                .filter(|&index| previous.is_none_or(|prev| !same_card(prev, &cycle[index])))
                .collect();
            let pick_pool = if eligible.is_empty() {
                (0..cycle.len()).collect()
            } else {
                eligible
            };
            let Some(choice) =
                random_index(self.card_seed, &mut self.card_roll_index, pick_pool.len())
            else {
                break;
            };
            cards.push(cycle.remove(pick_pool[choice]));
        }
        crate::engine::manager::card::draw::cover_basics(basics, &mut cards);
        cards
    }

    pub(crate) fn take_card_draw(&mut self, candidates: &[CardInfo]) -> Option<CardInfo> {
        let queued = self.card_draws.pop_front()?;
        candidates
            .iter()
            .find(|candidate| candidate.uid == queued.uid && candidate.skill_id == queued.skill_id)
            .cloned()
    }

    pub fn enqueue_crystal_cards(&mut self, cards: impl IntoIterator<Item = CardInfo>) {
        self.crystal_cards.extend(cards);
    }

    pub fn take_crystal_card(&mut self, skill_ids: &[i32]) -> Option<CardInfo> {
        let index = self.crystal_cards.iter().position(|card| {
            card.skill_id
                .is_some_and(|skill_id| skill_ids.contains(&skill_id))
        })?;
        self.crystal_cards.remove(index)
    }

    pub fn enqueue_card_plays(&mut self, choices: Vec<CardPlayChoice>) {
        self.card_plays.extend(choices);
    }

    pub(crate) fn card_play_skill_ids(&self) -> impl Iterator<Item = i32> + '_ {
        self.card_plays
            .iter()
            .filter_map(|choice| choice.played.skill_id)
            .filter(|skill_id| *skill_id > 0)
    }

    pub fn take_card_play(&mut self) -> Option<CardPlayChoice> {
        self.card_plays.pop_front()
    }

    pub fn enqueue_condition_random_choices(&mut self, choices: Vec<ConditionRandomChoice>) {
        self.condition_random_choices.extend(choices);
    }

    pub fn replace_condition_random_choices(
        &mut self,
        choices: impl IntoIterator<Item = ConditionRandomChoice>,
    ) {
        self.condition_random_choices.clear();
        self.condition_random_choices.extend(choices);
    }

    pub fn enqueue_hidden_crits(
        &mut self,
        skill_id: i32,
        source_uid: i64,
        choices: impl IntoIterator<Item = bool>,
    ) {
        self.hidden_crit_choices
            .entry((skill_id, source_uid))
            .or_default()
            .extend(choices);
    }

    pub fn enqueue_additional_crits(
        &mut self,
        skill_id: i32,
        source_uid: i64,
        target_uid: i64,
        choices: impl IntoIterator<Item = bool>,
    ) {
        self.additional_crit_choices
            .entry((skill_id, source_uid, target_uid))
            .or_default()
            .extend(choices);
    }

    pub fn enqueue_indirect_heal_crits(
        &mut self,
        choices: impl IntoIterator<Item = ((i32, i64, i64), bool)>,
    ) {
        for (key, is_crit) in choices {
            self.indirect_heal_crit_choices
                .entry(key)
                .or_default()
                .push_back(is_crit);
        }
    }

    pub fn clear_crit_choices(&mut self) {
        self.hidden_crit_choices.clear();
        self.indirect_heal_crit_choices.clear();
        self.periodic_origin_crits.clear();
        self.scheduled_dot_crit_choices.clear();
        self.additional_crit_choices.clear();
    }

    pub(crate) fn replace_periodic_origin_crits(
        &mut self,
        choices: impl IntoIterator<Item = ((i32, i64, i64), bool)>,
    ) {
        self.periodic_origin_crits = choices.into_iter().collect();
    }

    pub fn enqueue_scheduled_dot_crits(
        &mut self,
        choices: impl IntoIterator<Item = ((i32, i64, i64), bool)>,
    ) {
        for (key, is_crit) in choices {
            self.scheduled_dot_crit_choices
                .entry(key)
                .or_default()
                .push_back(is_crit);
        }
    }

    pub(crate) fn replace_scheduled_dot_crits(
        &mut self,
        choices: impl IntoIterator<Item = ((i32, i64, i64), bool)>,
    ) {
        self.scheduled_dot_crit_choices.clear();
        self.enqueue_scheduled_dot_crits(choices);
    }

    pub fn replace_shell_moxie_choices(&mut self, choices: impl IntoIterator<Item = bool>) {
        self.shell_moxie_choices.clear();
        self.shell_moxie_choices.extend(choices);
    }

    pub(crate) fn replace_skill_target_choices(
        &mut self,
        choices: impl IntoIterator<Item = SkillTargetChoice>,
    ) {
        self.skill_targets.clear();
        self.enqueue_skill_target_choices(choices);
    }

    pub fn enqueue_skill_target_choices(
        &mut self,
        choices: impl IntoIterator<Item = SkillTargetChoice>,
    ) {
        for choice in choices {
            let crits = choice
                .targets
                .iter()
                .map(|target_uid| choice.crit_targets.contains(target_uid))
                .collect::<Vec<_>>();
            self.enqueue_hidden_crits(choice.skill_id, choice.source_uid, crits);
            for target_uid in &choice.additional_targets {
                self.additional_crit_choices
                    .entry((choice.skill_id, choice.source_uid, *target_uid))
                    .or_default()
                    .push_back(choice.additional_crit_targets.contains(target_uid));
            }
            self.skill_targets.push(choice);
        }
    }

    pub fn roll_hidden_crit(
        &mut self,
        skill_id: i32,
        source_uid: i64,
        target_uid: i64,
        chance: i32,
    ) -> bool {
        self.hidden_crit_choices
            .get_mut(&(skill_id, source_uid))
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| self.roll_crit(skill_id, source_uid, target_uid, chance))
    }

    pub(crate) fn roll_periodic_origin_crit(
        &mut self,
        carrier_id: i32,
        source_uid: i64,
        target_uid: i64,
        chance: i32,
    ) -> bool {
        let natural = self.roll_crit(carrier_id, source_uid, target_uid, chance);
        self.periodic_origin_crits
            .remove(&(carrier_id, source_uid, target_uid))
            .unwrap_or(natural)
    }

    pub(crate) fn roll_scheduled_dot_crit(
        &mut self,
        skill_id: i32,
        source_uid: i64,
        target_uid: i64,
        chance: i32,
    ) -> bool {
        self.scheduled_dot_crit_choices
            .get_mut(&(skill_id, source_uid, target_uid))
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| self.roll_crit(skill_id, source_uid, target_uid, chance))
    }

    pub(crate) fn validate_periodic_crit(
        &mut self,
        key: (i32, i64, i64),
        is_unique: impl FnOnce() -> bool,
    ) {
        if self.periodic_origin_crits.contains_key(&key) && !is_unique() {
            self.periodic_origin_crits.remove(&key);
        }
    }

    pub fn roll_additional_crit(
        &mut self,
        skill_id: i32,
        action_source_uid: i64,
        credited_source_uid: i64,
        target_uid: i64,
        chance: i32,
    ) -> bool {
        self.additional_crit_choices
            .get_mut(&(skill_id, action_source_uid, target_uid))
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| self.roll_crit(skill_id, credited_source_uid, target_uid, chance))
    }

    pub fn roll_indirect_heal_crit(
        &mut self,
        producer_id: i32,
        source_uid: i64,
        target_uid: i64,
        chance: i32,
    ) -> bool {
        self.indirect_heal_crit_choices
            .get_mut(&(producer_id, source_uid, target_uid))
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| self.roll_crit(producer_id, source_uid, target_uid, chance))
    }

    pub fn roll_shell_moxie(&mut self, chance: i32) -> bool {
        self.shell_moxie_choices
            .pop_front()
            .unwrap_or_else(|| self.roll_permille(chance))
    }

    pub fn roll_crystal_reuse(
        &mut self,
        source_uid: i64,
        skill_id: i32,
        result_skill_id: i32,
        chance: i32,
    ) -> bool {
        if let Some(index) = self.crystal_reuse_choices.iter().position(|choice| {
            choice.source_uid == source_uid
                && choice.skill_id == skill_id
                && choice.result_skill_id == result_skill_id
        }) {
            return self
                .crystal_reuse_choices
                .remove(index)
                .expect("matched crystal reuse choice remains queued")
                .success;
        }
        self.roll_permille(chance)
    }

    pub fn roll_qte_ally_buff(&mut self, owner_uid: i64, buff_id: i32, chance: i32) -> bool {
        if let Some(index) = self
            .qte_ally_buff_choices
            .iter()
            .position(|choice| choice.owner_uid == owner_uid && choice.buff_id == buff_id)
        {
            return self
                .qte_ally_buff_choices
                .remove(index)
                .expect("matched QTE ally buff choice remains queued")
                .granted;
        }
        self.roll_permille(chance)
    }

    pub fn roll_moxie_reduction_resistance(
        &mut self,
        producer_id: i32,
        source_uid: i64,
        target_uid: i64,
        chance: i32,
    ) -> bool {
        if let Some(index) = self
            .moxie_reduction_resistance_choices
            .iter()
            .position(|choice| {
                choice.producer_id == producer_id
                    && choice.source_uid == source_uid
                    && choice.target_uid == target_uid
            })
        {
            return self
                .moxie_reduction_resistance_choices
                .remove(index)
                .expect("matched Moxie reduction resistance choice remains queued")
                .resisted;
        }
        self.roll_crit(producer_id, source_uid, target_uid, chance)
    }

    pub fn replace_moxie_reduction_resistance_choices(
        &mut self,
        choices: impl IntoIterator<Item = MoxieReductionResistanceChoice>,
    ) {
        self.moxie_reduction_resistance_choices.clear();
        self.moxie_reduction_resistance_choices.extend(choices);
    }

    pub fn replace_delegated_caster_choices(
        &mut self,
        choices: impl IntoIterator<Item = DelegatedCasterChoice>,
    ) {
        self.delegated_caster_choices.clear();
        for choice in choices {
            self.delegated_caster_choices
                .entry((choice.source_uid, choice.skill_id, choice.card_index))
                .and_modify(|child| *child = None)
                .or_insert(choice.child);
        }
    }

    pub(crate) fn take_delegated_caster(
        &mut self,
        source_uid: i64,
        skill_id: i32,
        card_index: i32,
    ) -> Option<SkillRequest> {
        self.delegated_caster_choices
            .remove(&(source_uid, skill_id, card_index))?
    }

    pub fn replace_crystal_reuse_choices(
        &mut self,
        choices: impl IntoIterator<Item = CrystalReuseChoice>,
    ) {
        self.crystal_reuse_choices.clear();
        self.crystal_reuse_choices.extend(choices);
    }

    pub fn replace_qte_ally_buff_choices(
        &mut self,
        choices: impl IntoIterator<Item = QteAllyBuffChoice>,
    ) {
        self.qte_ally_buff_choices.clear();
        self.qte_ally_buff_choices.extend(choices);
    }

    /// Consumes a captured additional-damage observation for a formula whose critical result is
    /// inherited from its resolved main hit rather than rolled independently.
    pub fn consume_additional_crit_observation(
        &mut self,
        skill_id: i32,
        action_source_uid: i64,
        target_uid: i64,
    ) {
        self.additional_crit_choices
            .get_mut(&(skill_id, action_source_uid, target_uid))
            .and_then(VecDeque::pop_front);
    }

    pub fn condition_random_roll(&mut self, skill_id: i32, source_uid: i64, opcode: i32) -> i32 {
        if let Some(index) = self.condition_random_choices.iter().position(|choice| {
            choice.skill_id == skill_id
                && choice.source_uid == source_uid
                && choice.opcode == opcode
        }) {
            return self
                .condition_random_choices
                .remove(index)
                .roll
                .clamp(0, 999);
        }
        self.take_condition_outcome(skill_id, source_uid, opcode)
            .unwrap_or_else(|| self.lua_random_index(1000).unwrap_or_default() as i32)
    }

    pub fn roll_permille(&mut self, chance: i32) -> bool {
        let roll = self
            .permille_rolls
            .pop_front()
            .map(|roll| roll.clamp(0, 999))
            .unwrap_or_else(|| self.lua_random_index(1000).unwrap_or_default() as i32);
        chance >= 1000 || (chance > 0 && roll < chance)
    }

    pub fn enqueue_permille_rolls(&mut self, rolls: impl IntoIterator<Item = i32>) {
        self.permille_rolls.extend(rolls);
    }

    pub fn enqueue_next_ai_card_snapshot(&mut self, cards: Vec<CardInfo>) {
        if !cards.is_empty() {
            self.next_ai_card_snapshots.push_back(cards);
        }
    }

    pub fn take_next_ai_card_snapshot(&mut self) -> Option<Vec<CardInfo>> {
        self.next_ai_card_snapshots.pop_front()
    }

    pub fn enqueue_opening_ai_hand(&mut self, cards: Vec<CardInfo>) {
        self.ai_hand.enqueue_opening_hand(cards);
    }

    pub fn take_opening_ai_hand(&mut self) -> Option<Vec<CardInfo>> {
        self.ai_hand.take_opening_hand()
    }

    pub fn replace_ai_card_draws(&mut self, cards: impl IntoIterator<Item = CardInfo>) {
        self.ai_hand.replace_draws(cards);
    }

    pub fn take_ai_card_draw(&mut self, candidates: &[CardInfo]) -> Option<CardInfo> {
        self.ai_hand.take_draw(candidates)
    }

    pub fn enqueue_ai_play_indices(&mut self, indices: Vec<Option<usize>>) {
        self.ai_hand.enqueue_play_indices(indices);
    }

    pub fn replace_ai_play_indices(&mut self, indices: Vec<Option<usize>>) {
        self.ai_hand.replace_play_indices(indices);
    }

    pub fn take_ai_play_indices(&mut self) -> Option<Vec<Option<usize>>> {
        self.ai_hand.take_play_indices()
    }

    pub fn draw_random_ai_card(&mut self, candidates: &[CardInfo]) -> Option<CardInfo> {
        let index = random_index(
            self.card_seed ^ 0x9E37_79B9_7F4A_7C15,
            self.ai_hand.roll_index_mut(),
            candidates.len(),
        )?;
        Some(candidates[index].clone())
    }

    pub fn enqueue_ai_skills(&mut self, skills: Vec<AiSkillChoice>) {
        if !skills.is_empty() {
            self.ai_skill_snapshots.push_back(skills);
        }
    }

    pub fn take_ai_skills(&mut self) -> Option<Vec<AiSkillChoice>> {
        self.ai_skill_snapshots.pop_front()
    }

    pub fn enqueue_random_skills(&mut self, skills: impl IntoIterator<Item = i32>) {
        let skills = skills.into_iter().collect::<Vec<_>>();
        self.scripted_random_skills.extend(skills.iter().copied());
        self.random_skill_choices.extend(skills);
    }

    pub fn take_random_skill(&mut self, candidates: &[i32]) -> Option<i32> {
        candidates
            .contains(self.random_skill_choices.front()?)
            .then(|| self.random_skill_choices.pop_front())
            .flatten()
    }

    pub fn has_scripted_random_skill(&self, candidates: &[i32]) -> bool {
        candidates
            .iter()
            .any(|skill_id| self.scripted_random_skills.contains(skill_id))
    }

    pub fn enqueue_random_buffs(&mut self, buffs: impl IntoIterator<Item = i32>) {
        self.random_buff_choices.extend(buffs);
    }

    pub fn take_random_buff(&mut self, candidates: &[i32]) -> Option<i32> {
        candidates
            .contains(self.random_buff_choices.front()?)
            .then(|| self.random_buff_choices.pop_front())
            .flatten()
    }

    /// Observed hands after each weighted card-energy allocation, in wire order.
    pub fn replace_card_energy_allocations(
        &mut self,
        hands: impl IntoIterator<Item = Vec<CardInfo>>,
    ) {
        self.card_energy_allocations = hands.into_iter().collect();
    }

    pub(crate) fn take_card_energy_allocation(
        &mut self,
        accepts: impl Fn(&[CardInfo]) -> bool,
    ) -> Option<Vec<CardInfo>> {
        let index = self
            .card_energy_allocations
            .iter()
            .position(|hand| accepts(hand))?;
        self.card_energy_allocations.remove(index)
    }

    pub fn replace_clue_positions(
        &mut self,
        positions: impl IntoIterator<Item = (i32, i64, i32, i32)>,
    ) {
        self.clue_positions = positions.into_iter().collect();
    }

    pub(crate) fn take_clue_position(
        &mut self,
        team_type: i32,
        entity_uid: i64,
        clue_id: i32,
        candidates: &[i32],
    ) -> Option<i32> {
        let index = self
            .clue_positions
            .iter()
            .position(|&(team, uid, id, pos)| {
                team == team_type && uid == entity_uid && id == clue_id && candidates.contains(&pos)
            })?;
        self.clue_positions.remove(index).map(|(_, _, _, pos)| pos)
    }

    pub fn enqueue_hand_rank_choices(&mut self, choices: impl IntoIterator<Item = HandRankChoice>) {
        self.hand_rank_choices.extend(choices);
    }

    pub fn replace_hand_rank_choices(&mut self, choices: impl IntoIterator<Item = HandRankChoice>) {
        self.hand_rank_choices = choices.into_iter().collect();
    }

    pub fn take_hand_rank_choice(
        &mut self,
        opcode: i32,
        owner_uid: i64,
        candidates: &[usize],
    ) -> Option<usize> {
        let index = self.hand_rank_choices.iter().position(|choice| {
            choice.opcode == opcode
                && choice.owner_uid == owner_uid
                && candidates.contains(&choice.hand_index)
        })?;
        self.hand_rank_choices
            .remove(index)
            .map(|choice| choice.hand_index)
    }

    pub fn enqueue_hand_card_choices(&mut self, choices: impl IntoIterator<Item = HandCardChoice>) {
        self.hand_card_choices.extend(choices);
    }

    pub fn replace_hand_card_choices(&mut self, choices: impl IntoIterator<Item = HandCardChoice>) {
        self.hand_card_choices.clear();
        self.hand_card_choices.extend(choices);
    }

    pub fn take_hand_card_choice(
        &mut self,
        skill_id: i32,
        opcode: i32,
        candidates: &[usize],
    ) -> Option<usize> {
        let index = self.hand_card_choices.iter().position(|choice| {
            choice.skill_id == skill_id
                && choice.opcode == opcode
                && candidates.contains(&choice.hand_index)
        })?;
        self.hand_card_choices
            .remove(index)
            .map(|choice| choice.hand_index)
    }

    pub fn take_skill_targets(
        &mut self,
        skill_id: i32,
        source_uid: i64,
        target_code: i32,
    ) -> Option<Vec<i64>> {
        self.skill_targets
            .iter()
            .find(|choice| {
                choice.skill_id == skill_id
                    && choice.source_uid == source_uid
                    && (choice.target_code == target_code
                        || (choice.target_code == -1 && target_code != 0))
            })
            .map(|choice| choice.targets.clone())
    }

    pub fn take_skill_target_choice(
        &mut self,
        skill_id: i32,
        source_uid: i64,
        target_code: i32,
    ) -> Option<SkillTargetChoice> {
        let index = self.skill_targets.iter().position(|choice| {
            choice.skill_id == skill_id
                && choice.source_uid == source_uid
                && (choice.target_code == target_code
                    || (choice.target_code == -1 && target_code != 0))
        })?;
        Some(self.skill_targets.remove(index))
    }

    pub fn replace_confused_targets(
        &mut self,
        choices: impl IntoIterator<Item = ConfusedTargetChoice>,
    ) {
        self.confused_targets = choices.into_iter().collect();
    }

    pub(crate) fn choose_confused_target(
        &mut self,
        source_uid: i64,
        skill_id: i32,
        card_index: i32,
        candidates: &[i64],
    ) -> Option<i64> {
        if candidates.is_empty() {
            return None;
        }
        if let Some(index) = self.confused_targets.iter().position(|choice| {
            choice.source_uid == source_uid
                && choice.skill_id == skill_id
                && choice.card_index == card_index
                && candidates.contains(&choice.target_uid)
        }) {
            return Some(self.confused_targets.remove(index).target_uid);
        }
        self.card_random_index(candidates.len())
            .map(|index| candidates[index])
    }

    pub fn roll_crit(
        &mut self,
        skill_id: i32,
        source_uid: i64,
        target_uid: i64,
        chance: i32,
    ) -> bool {
        let mut value = (skill_id as u64)
            ^ (source_uid as u64).rotate_left(17)
            ^ (target_uid as u64).rotate_left(37)
            ^ self.crit_seed
            ^ self.crit_roll_index;
        self.crit_roll_index = self.crit_roll_index.wrapping_add(1);
        value ^= value >> 30;
        value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value ^= value >> 27;
        value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^= value >> 31;
        (value % 1000) < chance.clamp(0, 1000) as u64
    }

    pub fn replace_refill_conversion_choices(
        &mut self,
        choices: impl IntoIterator<Item = RefillConversionChoice>,
    ) {
        self.refill_conversion_choices = choices.into_iter().collect();
    }

    pub(crate) fn refill_conversion_index(
        &mut self,
        hand_index: usize,
        source: RefilledCardSource,
        candidates: &[CardInfo],
    ) -> Option<usize> {
        if let Some(index) = self
            .refill_conversion_choices
            .iter()
            .position(|choice| choice.hand_index == hand_index)
            && let Some(recorded) = self.refill_conversion_choices.remove(index)
            && recorded.source == source
            && let Some(index) = candidates.iter().position(|candidate| {
                candidate.uid == Some(recorded.target_uid)
                    && candidate.skill_id == Some(recorded.skill_id)
            })
        {
            return Some(index);
        }
        self.card_random_index(candidates.len())
    }

    pub fn card_random_index(&mut self, len: usize) -> Option<usize> {
        random_index(self.card_seed, &mut self.card_roll_index, len)
    }

    pub fn lua_random_index(&mut self, len: usize) -> Option<usize> {
        if len == 0 {
            return None;
        }
        let state = self.lua_random_state.get_or_insert_with(|| {
            let mut state = [0, 0xff, 0, 0];
            for _ in 0..16 {
                lua_next_random(&mut state);
            }
            state
        });
        Some((lua_next_random(state) % len as u64) as usize)
    }
}

fn random_index(seed: u64, roll_index: &mut u64, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let mut value = seed
        .wrapping_add(*roll_index)
        .wrapping_add(0x9e37_79b9_7f4a_7c15);
    *roll_index = roll_index.wrapping_add(1);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    Some(((value ^ (value >> 31)) % len as u64) as usize)
}

fn lua_next_random(state: &mut [u64; 4]) -> u64 {
    let result = state[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
    let t = state[1] << 17;
    state[2] ^= state[0];
    state[3] ^= state[1];
    state[1] ^= state[2];
    state[0] ^= state[3];
    state[2] ^= t;
    state[3] = state[3].rotate_left(45);
    result
}

#[cfg(test)]
mod tests;
