use sonettobuf::Fight;

use super::*;
use crate::engine::mechanic::card::{CardMechanic, RefillLimit};

#[derive(Default)]
pub(crate) struct RefillSlots {
    committed: usize,
    played: Vec<i32>,
}

pub(crate) struct PostActionRefillPlan {
    pub(crate) hand_size: usize,
    pub(crate) needs_deal: bool,
}

impl RefillSlots {
    pub(crate) fn capture(managers: &BattleManagers, pool: &TargetPool) -> Self {
        let card_mechanic = CardMechanic;
        let ignores_draw_limit = card_mechanic.round_draw_waiver(managers);
        let version7 =
            crate::engine::fight::versions::round_start_setup_layout(managers.fight_version())
                == Some(crate::engine::fight::versions::RoundStartSetupLayout::Version7);
        let exempt_ultimate =
            |card| card_mechanic.entity_ultimate_ignores_limit(managers, pool, card);
        Self {
            committed: managers
                .card
                .committed_hand()
                .iter()
                .filter(|card| {
                    !(card.temp_card.unwrap_or_default()
                        || ignores_draw_limit(card)
                        || (version7 && exempt_ultimate(card)))
                })
                .count(),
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
        let base_hand_size = limit.current(fight, managers);
        let eligible_hand_len = CardMechanic.refill_hand_len(managers, pool);
        let replacement_target = if managers.card.played().is_empty() {
            base_hand_size
        } else {
            let opening_deficit = base_hand_size.saturating_sub(self.committed);
            eligible_hand_len
                .saturating_add(self.replacements(managers))
                .saturating_add(opening_deficit)
                .max(base_hand_size)
        };
        PostActionRefillPlan {
            hand_size: if limit.is_reduced_by_buff() {
                base_hand_size
            } else {
                replacement_target
            },
            needs_deal: eligible_hand_len < replacement_target,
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
