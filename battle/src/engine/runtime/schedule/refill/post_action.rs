use crate::engine::fight::versions::FightVersion;
use sonettobuf::Fight;

use super::*;
use crate::engine::mechanic::card::{BorrowedRefill, CardMechanic, RefillLimit};

#[derive(Default)]
pub(crate) struct RefillSlots {
    committed: usize,
    played: Vec<i32>,
}

pub(crate) struct PostActionRefillPlan {
    pub(crate) hand_size: usize,
    pub(crate) needs_deal: bool,
    ordinary_hand_size: Option<usize>,
}

impl PostActionRefillPlan {
    pub(crate) fn borrowed_after_deal(
        &self,
        managers: &BattleManagers,
        pool: &TargetPool,
    ) -> BorrowedRefill {
        self.ordinary_hand_size
            .map(|size| BorrowedRefill::after_deal(managers, pool, size))
            .unwrap_or_default()
    }
}

impl RefillSlots {
    pub(crate) fn capture(managers: &BattleManagers, pool: &TargetPool) -> Self {
        let card_mechanic = CardMechanic;
        let ignores_draw_limit = card_mechanic.round_draw_waiver(managers);
        let fight_version = managers.fight_version();
        let exempt_ultimate =
            |card| card_mechanic.entity_ultimate_ignores_limit(managers, pool, card);
        let committed =
            if managers.card.played().is_empty() && managers.card.dealt_hand_limit_bonus() != 0 {
                card_mechanic.refill_hand_len(managers, pool)
            } else {
                managers
                    .card
                    .committed_hand()
                    .iter()
                    .filter(|card| {
                        !(card.temp_card.unwrap_or_default()
                            || ignores_draw_limit(card)
                            || (fight_version == FightVersion::V7 && exempt_ultimate(card)))
                    })
                    .count()
            };
        Self {
            committed,
            played: managers
                .card
                .played()
                .iter()
                .filter(|played| {
                    !played.card.temp_card.unwrap_or_default()
                        && played.hand_index.is_some()
                        && !ignores_draw_limit(&played.card)
                        && !exempt_ultimate(&played.card)
                })
                .map(|played| played.card_index)
                .collect(),
        }
    }

    pub(in crate::engine::runtime::schedule) fn replacements(
        &self,
        managers: &BattleManagers,
    ) -> usize {
        managers
            .card
            .played()
            .iter()
            .filter(|played| played.uses_action_point && self.played.contains(&played.card_index))
            .count()
    }

    pub(crate) fn plan(
        &self,
        fight: &Fight,
        managers: &BattleManagers,
        pool: &TargetPool,
        limit: &RefillLimit,
    ) -> PostActionRefillPlan {
        let deal_limit = limit.current(fight, managers);
        let eligible_hand_len = CardMechanic.refill_hand_len(managers, pool);
        let is_v7 = managers.fight_version() == FightVersion::V7;
        let old_slots = if is_v7 {
            managers.card.dealt_hand_limit_bonus()
        } else {
            0
        };
        let reduced_by_buff = limit.is_reduced_by_buff();
        let replaces_played = !managers.card.played().is_empty();
        let paid_replacements = self.replacements(managers);
        let expired_slots = |hand_size, renewed_slots| {
            self.committed
                .saturating_sub(hand_size)
                .min(old_slots.saturating_sub(renewed_slots))
        };
        let replacement_target = |hand_size: usize, renewed_slots| {
            if replaces_played {
                let deficit = hand_size.saturating_sub(self.committed);
                let retired = expired_slots(hand_size, renewed_slots);
                eligible_hand_len
                    .saturating_add(paid_replacements.saturating_sub(retired))
                    .saturating_add(deficit)
                    .max(hand_size)
            } else {
                hand_size
            }
        };
        let target = replacement_target(deal_limit.hand_size, deal_limit.skill_slots);
        let ordinary_hand_size = (is_v7 && deal_limit.skill_slots != 0).then(|| {
            let base = deal_limit.hand_size - deal_limit.skill_slots;
            let ordinary_target = if reduced_by_buff {
                base
            } else {
                replacement_target(base, 0)
            };
            let held_bonus = expired_slots(base, 0).saturating_sub(paid_replacements);
            ordinary_target.max(eligible_hand_len.saturating_sub(held_bonus))
        });
        PostActionRefillPlan {
            hand_size: if reduced_by_buff {
                deal_limit.hand_size
            } else {
                target
            },
            needs_deal: eligible_hand_len < target,
            ordinary_hand_size,
        }
    }
}

#[cfg(test)]
mod tests;

pub fn run_post_action_refill(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    target_hand_len: usize,
    team_type: i32,
) -> Result<DrainResult, DrainError> {
    super::run_card_refill(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        target_hand_len,
        team_type,
        CardRefillStage::AfterActions,
        Vec::new(),
    )
}
