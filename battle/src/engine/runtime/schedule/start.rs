use super::*;
use crate::engine::fight::versions::FightVersion;
use policy::RoundStartVersionPolicy;

#[derive(Default)]
pub(super) struct RoundStartSettlementPlan {
    pub(super) capacity_groups: Vec<crate::engine::mechanic::shadow_cloak::CapacityRuleGroup>,
    pub(super) buff_owner_uids: Vec<i64>,
}

struct RoundStartConditions {
    result: DrainResult,
    granted_timers: Vec<(i64, i64)>,
}

impl RoundStartSettlementPlan {
    pub(super) fn new(
        capacity_groups: Vec<crate::engine::mechanic::shadow_cloak::CapacityRuleGroup>,
        mut buff_owner_uids: Vec<i64>,
    ) -> Self {
        for owner_uid in capacity_groups.iter().map(|group| group.owner_uid) {
            if !buff_owner_uids.contains(&owner_uid) {
                buff_owner_uids.push(owner_uid);
            }
        }
        Self {
            capacity_groups,
            buff_owner_uids,
        }
    }

    fn take_capacity(
        &mut self,
        owner_uid: i64,
    ) -> Option<crate::engine::mechanic::shadow_cloak::CapacityRuleGroup> {
        let index = self
            .capacity_groups
            .iter()
            .position(|group| group.owner_uid == owner_uid)?;
        Some(self.capacity_groups.remove(index))
    }

    fn require_settled(self) -> Result<(), DrainError> {
        if self.capacity_groups.is_empty() {
            return Ok(());
        }
        Err(
            crate::engine::mechanic::shadow_cloak::CapacityPlanError::UnsettledOwners {
                owner_uids: self
                    .capacity_groups
                    .into_iter()
                    .map(|group| group.owner_uid)
                    .collect(),
            }
            .into(),
        )
    }
}

pub(crate) struct RoundStart {
    pub(crate) steps: DrainResult,
    owner_uids: Vec<i64>,
}

pub fn run_start(
    battle_catalog: crate::catalog::BattleCatalog,
    battle: BattleAccess<'_>,
    card_setup: impl Into<OpeningSource>,
    hand_size: usize,
) -> Result<(DrainResult, Vec<sonettobuf::CardInfo>), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let policy = RoundStartVersionPolicy::for_version(managers.fight_version());
    let mut result = DrainResult::default();
    opening::run_conduit_initializations(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut result,
    )?;
    let mut state = opening::OpeningState::new(managers, pool, policy);
    opening::run_prelude_stages(
        battle_catalog,
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut state,
        &mut result,
    )?;
    let card_deal = match policy.version {
        FightVersion::V7 => run_start_v7(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            &mut state,
            &mut result,
            card_setup.into(),
            hand_size,
            policy,
        )?,
        FightVersion::V6 => run_start_v6(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            &mut state,
            &mut result,
            card_setup.into(),
            hand_size,
            policy,
        )?,
    };
    let dealt_cards = opening::run_opening_post_deal_tail(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut result,
        card_deal,
        policy,
    )?;
    Ok((result, dealt_cards))
}

fn run_start_v7(
    battle: BattleAccess<'_>,
    state: &mut opening::OpeningState,
    result: &mut DrainResult,
    card_setup: OpeningSource,
    hand_size: usize,
    policy: RoundStartVersionPolicy,
) -> Result<opening::OpeningCardDeal, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;

    append(
        result,
        drain::run_skill_setup_schedule(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            &[(
                SetupStage::OpeningRoundStart,
                setup_priority::OPENING_TUNING,
            )],
            None,
            drain::SetupFrameContainer::Standalone,
        )?,
    );
    append(
        result,
        state.opening_fields.deploy(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &state.setup_owner_uids,
        )?,
    );
    let opening_duration_snapshot = state.capture_opening_duration_snapshot(managers);
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::OpeningRoundStart,
            setup_priority::EARLY_ROUND_START,
        )?,
    );

    append(
        result,
        drain::run_opening_setup_stage_for_owners(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupStage::RoundStartCondition,
            setup_priority::CONDITION_OPENING,
            &state.condition_owner_uids,
            |subscriber| state.opening_fields.includes_remaining(subscriber),
        )?,
    );
    let before_actor_duration = duration_snapshot(managers, &state.owner_uids);
    append(
        result,
        drain::run_opening_setup_stage_for_owners(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupStage::RoundStartCondition,
            effect_time::ROUND_START_ACTOR_DURATION,
            &state.condition_owner_uids,
            |subscriber| state.opening_fields.includes_remaining(subscriber),
        )?,
    );
    append(
        result,
        drain::run_opening_setup_stage_for_owners(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupStage::RoundStartCondition,
            setup_priority::CONDITION_BEFORE_DURATION,
            &state.condition_owner_uids,
            |subscriber| state.opening_fields.includes_remaining(subscriber),
        )?,
    );
    state.opening_condition_timers =
        granted_timers(managers, &state.owner_uids, &before_actor_duration);

    let mut settlement = begin_round_phase(RoundPhase::RoundStartSettlement);
    append_opening_round_phase(
        &mut settlement,
        drain::run_buff_act_setup_schedule_in_opening_round_phase(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &[(SetupStage::RoundStart, setup_priority::ROUND_START_SKILL)],
            None,
        )?,
    );
    append_opening_round_phase(
        &mut settlement,
        drain::run_buff_act_setup_stage_for_owners(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupStage::RoundStart,
            setup_priority::ROUND_START_BUFF_ACT,
            &state.owner_uids,
        )?,
    );
    let timers = settlement_timers(
        managers,
        &state.owner_uids,
        &opening_duration_snapshot,
        &state.opening_condition_timers,
    );
    append_opening_round_phase(
        &mut settlement,
        run_round_start_duration(managers, pool, catalog, determinism, context, &timers)?,
    );
    append_opening_round_phase(
        &mut settlement,
        drain::run_grouped_owner_event(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::RoundStart,
            &state.owner_uids,
            drain::ReactionLane::Opening(drain::OpeningRoundStartLane::BeforeSkills),
        )?,
    );
    append_opening_round_phase(
        &mut settlement,
        drain::run_opening_settlement_skills_in_owner_order(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &state.owner_uids,
        )?,
    );
    append_opening_round_phase(
        &mut settlement,
        drain::run_buff_act_setup_schedule_in_opening_round_phase(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &[(SetupStage::OpeningBuffGate, setup_priority::DEFAULT)],
            Some(&state.owner_uids),
        )?,
    );
    append(
        result,
        opening::start_action_phase(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            settlement,
            &state.setup_owner_uids,
            &mut state.opening_late_ran,
        )?,
    );

    let (mut losses, settlement_plan) = run_round_start_loss_mechanics(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        drain::ReactionLane::Opening(drain::OpeningRoundStartLane::BeforeSettlement),
        None,
    )?;
    if !losses.frames.is_empty() {
        if !state.opening_late_ran {
            opening::append_parent_late_setup(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                &mut losses,
                &state.setup_owner_uids,
                &mut state.opening_late_ran,
            )?;
        }
        append(result, losses);
    }
    if settlement_plan.capacity_groups.is_empty() {
        append(
            result,
            run_round_start_after_loss_mechanics(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &state.owner_uids,
                settlement_plan,
            )?,
        );
    } else {
        let mut capacity_sync = begin_round_phase(RoundPhase::RoundStartCapacitySync);
        append_round_phase(
            &mut capacity_sync,
            run_round_start_owner_settlement(
                managers,
                pool,
                catalog,
                determinism,
                context,
                settlement_plan,
            )?,
        );
        append(result, capacity_sync);

        let mut settlement = begin_round_phase(RoundPhase::RoundStartSettlement);
        policy.append_opening_settlement(
            &mut settlement,
            run_round_start_skill_mechanics(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &state.owner_uids,
            )?,
        );
        append(result, settlement);
    }
    append(
        result,
        drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            duration_advance_rule(
                effect_time::ROUND_START_AFTER_REACTION_DURATION,
                &opening_duration_snapshot,
            ),
        )?,
    );

    let sync_setup = drain::run_opening_sync_setup_in_owner_order(
        managers,
        pool,
        catalog,
        determinism,
        context,
        &state.setup_owner_uids,
        state.opening_late_ran,
    )?;
    let mut sync = begin_round_phase(RoundPhase::RoundStartSync);
    append_opening_round_phase(&mut sync, sync_setup);
    append(result, sync);

    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::RoundStart,
            setup_priority::ROUND_START_POST_SYNC,
        )?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::RoundStart,
            setup_priority::ROUND_START_POST_SYNC_FOLLOWUP,
        )?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::OpeningSync,
            setup_priority::DEFAULT,
        )?,
    );
    let card_deal = opening::run_opening_card_setup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        result,
        &state.opening_ultimate_cards,
        card_setup,
        hand_size,
        policy,
    )?;
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::AfterRoundStart,
            setup_priority::DEFAULT,
        )?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::RoundStart,
            setup_priority::ROUND_START_THRESHOLD,
        )?,
    );
    Ok(card_deal)
}

fn run_start_v6(
    battle: BattleAccess<'_>,
    state: &mut opening::OpeningState,
    result: &mut DrainResult,
    card_setup: OpeningSource,
    hand_size: usize,
    policy: RoundStartVersionPolicy,
) -> Result<opening::OpeningCardDeal, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;

    let opening_duration_snapshot = state.capture_opening_duration_snapshot(managers);
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::RoundStart,
            setup_priority::EARLY_ROUND_START,
        )?,
    );
    for priority in [
        setup_priority::CONDITION_OPENING,
        setup_priority::CONDITION_ACTOR_DURATION,
        setup_priority::CONDITION_BEFORE_DURATION,
    ] {
        append(
            result,
            drain::run_opening_setup_stage_for_owners(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                SetupStage::RoundStartCondition,
                priority,
                &state.setup_owner_uids,
                |_| true,
            )?,
        );
    }
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::RoundStart,
            setup_priority::ROUND_START_SKILL,
        )?,
    );

    let stage_result = drain::run_buff_act_setup_stage_for_owners(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        SetupStage::RoundStart,
        setup_priority::ROUND_START_BUFF_ACT,
        &state.owner_uids,
    )?;
    let mut settlement = begin_round_phase(RoundPhase::RoundStartSettlement);
    policy.append_opening_settlement(&mut settlement, stage_result);
    let (losses, settlement_plan) = run_round_start_loss_mechanics(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        drain::ReactionLane::RoundStart(drain::RoundStartBuffLane::AllBeforeSettlement),
        None,
    )?;
    policy.append_opening_settlement(&mut settlement, losses);
    if settlement_plan.capacity_groups.is_empty() {
        let after_loss = run_round_start_after_loss_mechanics(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &state.owner_uids,
            settlement_plan,
        )?;
        policy.append_opening_settlement(&mut settlement, after_loss);
    } else {
        append(result, settlement);
        let mut capacity_sync = begin_round_phase(RoundPhase::RoundStartCapacitySync);
        append_round_phase(
            &mut capacity_sync,
            run_round_start_owner_settlement(
                managers,
                pool,
                catalog,
                determinism,
                context,
                settlement_plan,
            )?,
        );
        append(result, capacity_sync);

        let mut next_settlement = begin_round_phase(RoundPhase::RoundStartSettlement);
        policy.append_opening_settlement(
            &mut next_settlement,
            run_round_start_skill_mechanics(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &state.owner_uids,
            )?,
        );
        settlement = next_settlement;
    }

    append_round_phase(
        &mut settlement,
        run_round_start_durations(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &opening_duration_snapshot,
        )?,
    );
    append_round_phase(
        &mut settlement,
        drain::run_setup_schedule(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            &[(SetupStage::BuffGate, setup_priority::DEFAULT)],
            drain::SetupScope {
                owner_uids: Some(&state.owner_uids),
                frame_container: drain::SetupFrameContainer::OpeningRoundPhase,
                cleanup_owner: drain::DefenderCardCleanupOwner::DeathAction,
            },
        )?,
    );
    append_round_phase(
        &mut settlement,
        drain::run_buff_act_setup_schedule_in_opening_round_phase(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &[(SetupStage::OpeningBuffGate, setup_priority::DEFAULT)],
            Some(&state.owner_uids),
        )?,
    );
    opening::append_v6_conduit_reset(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut settlement,
    )?;
    append(result, settlement);

    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::BuffSync,
            setup_priority::DEFAULT,
        )?,
    );
    append(
        result,
        drain::run_opening_setup_stage_for_owners(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupStage::RoundStartLate,
            setup_priority::DEFAULT,
            &state.setup_owner_uids,
            |_| true,
        )?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::RoundStart,
            setup_priority::ROUND_START_POST_SYNC,
        )?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::RoundStart,
            setup_priority::ROUND_START_POST_SYNC_FOLLOWUP,
        )?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::OpeningSync,
            setup_priority::DEFAULT,
        )?,
    );
    let card_deal = opening::run_opening_card_setup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        result,
        &state.opening_ultimate_cards,
        card_setup,
        hand_size,
        policy,
    )?;
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::AfterRoundStart,
            setup_priority::DEFAULT,
        )?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::RoundStart,
            setup_priority::ROUND_START_THRESHOLD,
        )?,
    );
    Ok(card_deal)
}

mod before_duration;
mod deal;
mod opening;
mod opening_health;
mod policy;
mod settle;

#[cfg(test)]
pub(super) use before_duration::raspberry_losses;
use before_duration::run_round_start_after_loss_mechanics;
use before_duration::run_round_start_before_duration;
use before_duration::run_round_start_damage_heal_settlement;
use before_duration::run_round_start_loss_mechanics;
use before_duration::run_round_start_skill_mechanics;
pub(crate) use deal::deal_round_start;
pub use deal::{OpeningSource, finished_round_cards, run_finished_round_transition};
use settle::round_start_setup_owner_uids;
pub use settle::run_before_ai_round_start;
#[cfg(test)]
pub use settle::run_round_start_after_ai_split;
pub(super) use settle::run_round_start_owner_settlement;
#[cfg(test)]
pub use settle::run_round_start_split;
pub(crate) use settle::{settle_extra_round_start, settle_round_start};
