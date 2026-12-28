use super::*;

impl CardManager {
    pub(crate) fn record_cast_rank(&mut self, action: &crate::engine::skill::action::ActionEvent) {
        let Some(rank) = action.judged_rank else {
            return;
        };
        self.completed_cast_ranks.push(CompletedCastRank {
            caster_uid: action.source_uid,
            skill_id: action.skill_id,
            card_index: action.card_index,
            judged_rank: rank,
            ultimate_rank: action.ultimate_rank,
        });
        if action.card_index > 0
            && let Some(played) = self.played.iter_mut().find(|played| {
                played.card_index == action.card_index
                    && played.caster_uid == action.source_uid
                    && played.skill_id == action.skill_id
            })
            && played.judged_rank.is_none()
        {
            played.judged_rank = Some(rank);
            played.ultimate_rank = action.ultimate_rank;
        }
    }

    fn skill_rank(&self, skill_id: i32) -> i32 {
        self.deck
            .catalog()
            .map(|catalog| catalog.skill_rank(skill_id))
            .unwrap_or_default()
    }

    pub(super) fn card_skill_rank(&self, card: &CardInfo) -> i32 {
        self.deck
            .catalog()
            .map(|catalog| catalog.card_skill_rank(card))
            .unwrap_or_else(|| card.card_effect.unwrap_or_default())
    }

    pub(crate) fn hand_rank_up_candidates(&self, owner_uid: i64) -> Vec<usize> {
        self.hand()
            .iter()
            .enumerate()
            .filter(|(_, card)| card.uid == Some(owner_uid) && !card.temp_card.unwrap_or_default())
            .filter_map(|(hand_index, card)| {
                let skill_id = card.skill_id?;
                let next_skill_id = self.rank_up.get(&(owner_uid, skill_id))?;
                (self.skill_rank(*next_skill_id) > self.skill_rank(skill_id)).then_some(hand_index)
            })
            .collect()
    }

    pub fn total_played_rank(&self) -> i32 {
        self.played
            .iter()
            .map(|played| self.card_skill_rank(&played.card))
            .fold(0, i32::saturating_add)
    }

    pub fn resolving_ranks(&self) -> impl Iterator<Item = i32> + '_ {
        self.played
            .iter()
            .map(|played| self.card_skill_rank(&played.card))
            .chain(self.queued_ranks())
    }

    pub(crate) fn ap_area_ranks<'a>(
        &'a self,
        buffs: &'a crate::engine::manager::buff::BuffManager,
    ) -> impl Iterator<Item = i32> + 'a {
        use crate::engine::skill::buff_act::rank_judgment::incantation_rank;

        self.played
            .iter()
            .map(|played| match self.card_skill_rank(&played.card) {
                0 => played.ultimate_rank.unwrap_or_default(),
                rank => incantation_rank(buffs, played.caster_uid, rank),
            })
            .chain(self.queued_use_cards.iter().map(|queued| {
                incantation_rank(
                    buffs,
                    queued.card.uid.unwrap_or_default(),
                    self.card_skill_rank(&queued.card),
                )
            }))
    }

    fn queued_ranks(&self) -> impl Iterator<Item = i32> + '_ {
        self.queued_use_cards
            .iter()
            .map(|queued| self.card_skill_rank(&queued.card))
    }

    pub fn total_resolving_rank(&self) -> i32 {
        self.resolving_ranks().fold(0, i32::saturating_add)
    }

    pub fn total_resolving_rank_with_judged(
        &self,
        judge_ultimate: impl Fn(i64, i32) -> Option<i32>,
    ) -> i32 {
        let played = self
            .played
            .iter()
            .map(|played| match self.card_skill_rank(&played.card) {
                0 => played
                    .ultimate_rank
                    .or_else(|| judge_ultimate(played.caster_uid, played.skill_id))
                    .unwrap_or_default(),
                rank => rank,
            });
        let queued =
            self.queued_use_cards
                .iter()
                .map(|queued| match self.card_skill_rank(&queued.card) {
                    0 => queued
                        .card
                        .uid
                        .zip(queued.card.skill_id)
                        .and_then(|(uid, skill_id)| judge_ultimate(uid, skill_id))
                        .unwrap_or_default(),
                    rank => rank,
                });
        played.chain(queued).fold(0, i32::saturating_add)
    }

    pub fn resolve_played_ranks(&mut self) -> Vec<CardRankChange> {
        let catalog = self.deck.catalog();
        let history = &mut self.played_history;
        self.played
            .iter_mut()
            .filter_map(|played| Self::settle_played_rank(catalog, played, history))
            .collect()
    }

    pub(crate) fn rewrite_played_rank(
        &mut self,
        card_index: i32,
        levels: i32,
    ) -> Option<CardRankChange> {
        self.rank_up_played(card_index, levels, true)?;
        let played = self
            .played
            .iter_mut()
            .find(|played| played.card_index == card_index)?;
        Self::settle_played_rank(self.deck.catalog(), played, &mut self.played_history)
    }

    fn settle_played_rank(
        catalog: Option<crate::catalog::BattleCatalog>,
        played: &mut PlayedCard,
        history: &mut HashMap<i64, Vec<i32>>,
    ) -> Option<CardRankChange> {
        if !played.rank_change_pending {
            return None;
        }
        let old_rank = catalog
            .map(|catalog| catalog.skill_rank(played.card.skill_id.unwrap_or_default()))
            .unwrap_or_default();
        played.rank_change_pending = false;
        let new_rank = catalog
            .map(|catalog| catalog.skill_rank(played.skill_id))
            .unwrap_or_default();
        Self::commit_played_rank(played, history, new_rank);
        let mut resolved_card = played.card.clone();
        resolved_card.uid = Some(played.caster_uid);
        Some(CardRankChange {
            owner_uid: played.caster_uid,
            card_index: played.card_index,
            card: resolved_card,
            rewritten: std::mem::take(&mut played.rewritten),
            rank_delta: new_rank - old_rank,
        })
    }

    fn commit_played_rank(
        played: &mut PlayedCard,
        history: &mut HashMap<i64, Vec<i32>>,
        rank: i32,
    ) {
        played.card.skill_id = Some(played.skill_id);
        played.card.card_type = Some(rank);
        let skills = history
            .get_mut(&played.caster_uid)
            .expect("a played card has a history entry");
        skills[played.history_index] = played.skill_id;
    }

    pub(crate) fn next_rank(&self, owner: i64, skill: i32) -> Option<i32> {
        self.rank_up.get(&(owner, skill)).copied()
    }

    pub fn rank_up_played(&mut self, card_index: i32, levels: i32, rewritten: bool) -> Option<i32> {
        let played = self
            .played
            .iter()
            .find(|played| played.card_index == card_index)?;
        let owner_uid = played.caster_uid;
        let mut skill_id = played.skill_id;
        for _ in 0..levels.max(0) {
            let Some(next) = self.next_rank(owner_uid, skill_id) else {
                break;
            };
            skill_id = next;
        }
        let played = self
            .played
            .iter_mut()
            .find(|played| played.card_index == card_index)?;
        played.rank_change_pending |= played.skill_id != skill_id;
        played.rewritten |= rewritten && played.skill_id != skill_id;
        played.skill_id = skill_id;
        Some(skill_id)
    }

    pub(crate) fn available_played_rank_ups(&self, card_index: i32, limit: i32) -> i32 {
        let Some(played) = self
            .played
            .iter()
            .find(|played| played.card_index == card_index)
        else {
            return 0;
        };
        let mut skill_id = played.skill_id;
        let mut levels = 0;
        while levels < limit {
            let Some(next) = self.rank_up.get(&(played.caster_uid, skill_id)).copied() else {
                break;
            };
            if self.skill_rank(next) <= self.skill_rank(skill_id) {
                break;
            }
            skill_id = next;
            levels += 1;
        }
        levels
    }

    pub(crate) fn change_played_rank(
        &mut self,
        card_index: i32,
        levels: i32,
    ) -> Result<CardRankChange, CardRankFailure> {
        self.change_rank(card_index, levels, |played| {
            played.card.skill_id.unwrap_or(played.skill_id)
        })
    }

    pub(crate) fn change_queued_skill_rank(
        &mut self,
        card_index: i32,
        levels: i32,
    ) -> Result<CardRankChange, CardRankFailure> {
        self.change_rank(card_index, levels, |played| played.skill_id)
    }

    fn change_rank(
        &mut self,
        card_index: i32,
        levels: i32,
        rank_source: impl FnOnce(&PlayedCard) -> i32,
    ) -> Result<CardRankChange, CardRankFailure> {
        let Some(played_index) = self
            .played
            .iter()
            .position(|played| played.card_index == card_index)
        else {
            return Err(CardRankFailure {
                owner_uid: 0,
                card_index,
                card: Box::default(),
                requested_delta: levels,
            });
        };
        let catalog = self.deck.catalog();
        let owner_uid = self.played[played_index].card.uid.unwrap_or_default();
        let original = rank_source(&self.played[played_index]);
        let mut skill_id = original;
        for _ in 0..levels.unsigned_abs() {
            let next = if levels > 0 {
                self.rank_up.get(&(owner_uid, skill_id)).copied()
            } else {
                let current_rank = catalog
                    .map(|catalog| catalog.skill_rank(skill_id))
                    .unwrap_or_default();
                if current_rank > 1 {
                    self.rank_up.iter().find_map(|((uid, lower), higher)| {
                        (*uid == owner_uid
                            && *higher == skill_id
                            && catalog
                                .map(|catalog| catalog.skill_rank(*lower))
                                .unwrap_or_default()
                                == current_rank - 1)
                            .then_some(*lower)
                    })
                } else {
                    None
                }
            };
            let Some(next) = next else {
                break;
            };
            skill_id = next;
        }
        if skill_id == original {
            let played = &self.played[played_index];
            return Err(CardRankFailure {
                owner_uid,
                card_index,
                card: Box::new(played.card.clone()),
                requested_delta: levels,
            });
        }
        let old_rank = catalog
            .map(|catalog| catalog.skill_rank(original))
            .unwrap_or_default();
        let new_rank = catalog
            .map(|catalog| catalog.skill_rank(skill_id))
            .unwrap_or_default();
        let played = &mut self.played[played_index];
        played.skill_id = skill_id;
        Self::commit_played_rank(played, &mut self.played_history, new_rank);
        Ok(CardRankChange {
            owner_uid,
            card_index,
            card: played.card.clone(),
            rewritten: false,
            rank_delta: new_rank - old_rank,
        })
    }

    pub(super) fn rank_up_hand(
        &mut self,
        owner_uid: i64,
        hand_index: usize,
        target_rank: Option<i32>,
    ) -> Result<CardRankChange, CardCommandError> {
        let card = self
            .deck
            .hand()
            .get(hand_index)
            .filter(|card| card.uid == Some(owner_uid) && !card.temp_card.unwrap_or_default())
            .ok_or(CardCommandError::InvalidCommand)?;
        let skill_id = card.skill_id.ok_or(CardCommandError::InvalidCommand)?;
        let original_skill_id = skill_id;
        let mut skill_id = skill_id;
        let mut rank_delta = 0;
        while let Some(next) = self.rank_up.get(&(owner_uid, skill_id)).copied() {
            let next_rank = self.skill_rank(next);
            if next_rank <= self.skill_rank(skill_id) {
                break;
            }
            if target_rank.is_some_and(|target| next_rank > target) {
                break;
            }
            rank_delta += next_rank - self.skill_rank(skill_id);
            skill_id = next;
            if target_rank.is_none() {
                break;
            }
        }
        if skill_id == original_skill_id {
            return Err(CardCommandError::InvalidCommand);
        }
        let next_skill_id = skill_id;
        let card = self
            .deck
            .hand_mut()
            .get_mut(hand_index)
            .ok_or(CardCommandError::InvalidCommand)?;
        card.skill_id = Some(next_skill_id);
        Ok(CardRankChange {
            owner_uid,
            card_index: i32::try_from(hand_index)
                .ok()
                .and_then(|index| index.checked_add(1))
                .ok_or(CardCommandError::InvalidCommand)?,
            card: card.clone(),
            rewritten: false,
            rank_delta,
        })
    }

    fn rank_up_deck_range_plan(
        &self,
        pile: &[CardInfo],
        from: usize,
        to: usize,
        rank_delta: i32,
    ) -> Option<Vec<DeckRankUpStep>> {
        if rank_delta != 1 || from == 0 || from > to {
            return None;
        }
        let selected = pile.get(from.checked_sub(1)?..to)?;
        let mut plan = Vec::with_capacity(selected.len());
        for (offset, card) in selected.iter().enumerate() {
            let deck_index = from.checked_sub(1)?.checked_add(offset)?;
            let owner_uid = card.uid?;
            let skill_id = card.skill_id?;
            let next_skill_id = self.next_deck_rank(owner_uid, skill_id)?;
            let card_index = i32::try_from(deck_index).ok()?.checked_add(1)?;
            plan.push(DeckRankUpStep {
                deck_index,
                owner_uid,
                card_index,
                next_skill_id,
                rank_delta,
            });
        }
        Some(plan)
    }

    pub(super) fn next_deck_rank(&self, owner_uid: i64, skill_id: i32) -> Option<i32> {
        let next = self.rank_up.get(&(owner_uid, skill_id)).copied()?;
        (self.skill_rank(next) - self.skill_rank(skill_id) == 1).then_some(next)
    }

    pub(crate) fn rank_up_deck_range(
        &mut self,
        change: &CardDeckRankUpRange,
    ) -> Result<Vec<CardRankChange>, CardCommandError> {
        let mut deck = self.deck.clone();
        if !deck.order_draws(change.to, &change.draw_order) {
            return Err(CardCommandError::InvalidCommand);
        }
        let plan = self
            .rank_up_deck_range_plan(deck.draw_pile(), change.from, change.to, change.rank_delta)
            .ok_or(CardCommandError::InvalidCommand)?;
        let mut changes = Vec::with_capacity(plan.len());
        for step in plan {
            let card = deck
                .draw_pile_mut()
                .get_mut(step.deck_index)
                .ok_or(CardCommandError::InvalidCommand)?;
            card.skill_id = Some(step.next_skill_id);
            changes.push(CardRankChange {
                owner_uid: step.owner_uid,
                card_index: step.card_index,
                card: card.clone(),
                rewritten: false,
                rank_delta: step.rank_delta,
            });
        }
        self.deck = deck;
        Ok(changes)
    }
}
