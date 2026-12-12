use super::*;
use crate::engine::fight::versions::FightVersion;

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

fn append_opening_settlement(
    settlement: &mut DrainResult,
    next: DrainResult,
    fight_version: FightVersion,
) {
    if fight_version == FightVersion::V7 {
        append_opening_round_phase(settlement, next);
    } else {
        append_round_phase(settlement, next);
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
    let mut opening_ultimate_cards: Option<Vec<sonettobuf::CardInfo>> = None;
    let mut result = DrainResult::default();
    let conduit_initializations = managers
        .conduit
        .initialization_commands()
        .into_iter()
        .map(|command| RuleOp::Command(BattleCommand::Conduit(command)))
        .collect::<Vec<_>>();
    if !conduit_initializations.is_empty() {
        append(
            &mut result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                conduit_initializations,
            )?,
        );
    }
    let mut card_setup = Some(card_setup.into());
    let mut dealt_cards = None;
    let mut opening_hand_limit = None;
    let mut opening_draws = Vec::new();
    let owner_uids = pool
        .attacker_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    let setup_owner_uids = round_start_setup_owner_uids(&owner_uids, 1);
    let existing_duration_snapshot = duration_snapshot(managers, &owner_uids);
    let mut opening_duration_snapshot = None;
    let mut opening_condition_timers = Vec::new();
    let mut opening_duration_captured = false;
    let mut opening_settlement = None;
    let mut opening_late_ran = false;
    let mut opening_fields = drain::OpeningFields::default();
    let fight_version = managers.fight_version();
    let mut condition_owner_uids = setup_owner_uids.clone();
    if fight_version == FightVersion::V7 {
        condition_owner_uids
            .extend(pool.assist_boss(crate::engine::fight::rules::ATTACKER_SIDE_UID));
    }
    for (stage, priority) in START.iter().copied() {
        let opening_round_start =
            fight_version == FightVersion::V7 && (stage, priority) == (SetupStage::RoundStart, -1);
        if opening_round_start {
            append(
                &mut result,
                drain::run_skill_setup_schedule(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    &[(SetupStage::OpeningRoundStart, -2)],
                    None,
                    drain::SetupFrameContainer::Standalone,
                )?,
            );
            append(
                &mut result,
                opening_fields.deploy(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    &setup_owner_uids,
                )?,
            );
        }
        if fight_version == FightVersion::V7 && stage == SetupStage::BuffSync {
            let sync_setup = drain::run_opening_sync_setup_in_owner_order(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &setup_owner_uids,
                opening_late_ran,
            )?;
            let mut sync = begin_round_phase(RoundPhase::RoundStartSync);
            append_opening_round_phase(&mut sync, sync_setup);
            append(&mut result, sync);
            continue;
        }
        if fight_version == FightVersion::V7 && stage == SetupStage::RoundStartLate {
            continue;
        }
        if stage == SetupStage::RoundStart && !opening_duration_captured {
            opening_duration_snapshot = Some(
                duration_snapshot(managers, &owner_uids)
                    .into_iter()
                    .filter(|entry| !existing_duration_snapshot.contains(entry))
                    .collect::<Vec<_>>(),
            );
            opening_duration_captured = true;
        }
        if fight_version == FightVersion::V7 && stage == SetupStage::RoundStart && priority == 1 {
            opening_settlement = Some(begin_round_phase(RoundPhase::RoundStartSettlement));
        }
        if stage == SetupStage::BuffGate {
            let mut settlement = opening_settlement
                .take()
                .expect("opening schedule runs the state reset before the buff gate");
            if fight_version != FightVersion::V7 {
                let duration_snapshot = opening_duration_snapshot
                    .take()
                    .expect("opening schedule reaches round start before the buff gate");
                append_round_phase(
                    &mut settlement,
                    run_round_start_durations(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        &duration_snapshot,
                    )?,
                );
            }
            if fight_version == FightVersion::V7 {
                let pre_skill_settlement = drain::run_grouped_owner_event(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    BattleEvent::RoundStart,
                    &owner_uids,
                    drain::ReactionLane::OpeningBeforeSkills,
                )?;
                append_opening_round_phase(&mut settlement, pre_skill_settlement);
                let skill_setup = drain::run_opening_settlement_skills_in_owner_order(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    &owner_uids,
                )?;
                append_opening_round_phase(&mut settlement, skill_setup);
            } else {
                append_round_phase(
                    &mut settlement,
                    drain::run_setup_schedule(
                        drain::BattleAccess::new(managers, pool, catalog, determinism, context),
                        &[(stage, priority)],
                        drain::SetupScope {
                            owner_uids: Some(&owner_uids),
                            frame_container: drain::SetupFrameContainer::OpeningRoundPhase,
                            cleanup_owner: drain::DefenderCardCleanupOwner::DeathAction,
                        },
                    )?,
                );
            }
            let opening_buff_gate = drain::run_buff_act_setup_schedule_in_opening_round_phase(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &[(SetupStage::OpeningBuffGate, priority)],
                Some(&owner_uids),
            )?;
            if fight_version == FightVersion::V7 {
                append_opening_round_phase(&mut settlement, opening_buff_gate);
            } else {
                append_round_phase(&mut settlement, opening_buff_gate);
            }
            if fight_version == FightVersion::V7 {
                append(
                    &mut result,
                    opening::start_action_phase(
                        BattleAccess::new(managers, pool, catalog, determinism, context),
                        settlement,
                        &setup_owner_uids,
                        &mut opening_late_ran,
                    )?,
                );
                let (mut losses, settlement_plan) = run_round_start_loss_mechanics(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    drain::ReactionLane::OpeningBuffActsBeforeSettlement,
                    None,
                )?;
                if !losses.frames.is_empty() {
                    if !opening_late_ran {
                        opening::append_parent_late_setup(
                            BattleAccess::new(managers, pool, catalog, determinism, context),
                            &mut losses,
                            &setup_owner_uids,
                            &mut opening_late_ran,
                        )?;
                    }
                    append(&mut result, losses);
                }
                if settlement_plan.capacity_groups.is_empty() {
                    append(
                        &mut result,
                        run_round_start_after_loss_mechanics(
                            managers,
                            pool,
                            catalog,
                            determinism,
                            context,
                            &owner_uids,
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
                    append(&mut result, capacity_sync);

                    let mut settlement = begin_round_phase(RoundPhase::RoundStartSettlement);
                    append_opening_settlement(
                        &mut settlement,
                        run_round_start_skill_mechanics(
                            managers,
                            pool,
                            catalog,
                            determinism,
                            context,
                            &owner_uids,
                        )?,
                        fight_version,
                    );
                    append(&mut result, settlement);
                }
                let duration_snapshot = opening_duration_snapshot
                    .take()
                    .expect("Version7 advances late duration after round-start reactions");
                append(
                    &mut result,
                    drain::run(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        duration_advance_rule(
                            effect_time::ROUND_START_AFTER_REACTION_DURATION,
                            &duration_snapshot,
                        ),
                    )?,
                );
            } else {
                let reset = managers
                    .conduit
                    .opening_reset_commands()
                    .into_iter()
                    .map(|command| RuleOp::Command(BattleCommand::Conduit(command)))
                    .collect::<Vec<_>>();
                if !reset.is_empty() {
                    append_round_phase(
                        &mut settlement,
                        drain::run(managers, pool, catalog, determinism, context, reset)?,
                    );
                }
                append(&mut result, settlement);
            }
            continue;
        }
        if stage == SetupStage::CardSetup {
            let (mut setup, configured) = match card_setup
                .take()
                .expect("start schedule has one CardSetup stage")
            {
                OpeningSource::Standard(setup) => (setup, false),
                OpeningSource::Configured(setup) => (setup, true),
            };
            let card_mechanic = crate::engine::mechanic::card::CardMechanic;
            let opening_ultimate_cards = opening_ultimate_cards
                .take()
                .expect("opening schedule includes BattleStart");
            let opening_ultimate_cards = match fight_version {
                FightVersion::V7 => {
                    deal::v7_opening_ultimates(managers, pool, &opening_ultimate_cards)
                }
                FightVersion::V6 => opening_ultimate_cards,
            };
            let (opening_team_cards, opening_dealt_ultimates): (Vec<_>, Vec<_>) =
                opening_ultimate_cards.into_iter().partition(|card| {
                    fight_version != FightVersion::V7
                        && card_mechanic.ultimate_ignores_limit(
                            managers,
                            card.uid.unwrap_or_default(),
                            card.skill_id.unwrap_or_default(),
                        )
                });
            let raw_hand_size = hand_size;
            let limit = card_mechanic.opening_deal_limit(raw_hand_size, managers, pool);
            let hand_size = limit.hand_size;
            opening_hand_limit = Some(limit);
            setup.hand.retain(|card| {
                pool.entity(card.uid.unwrap_or_default())
                    .is_none_or(|entity| !card_mechanic.is_ultimate(managers, card, entity))
            });
            if !configured {
                let ultimate_slots = opening_dealt_ultimates
                    .iter()
                    .filter(|card| card_mechanic.counts_toward_hand_limit(card, managers, pool))
                    .count();
                let seeded_normal_limit = hand_size.saturating_sub(ultimate_slots);
                let mut normal_cards = 0;
                setup.hand.retain(|card| {
                    if !card_mechanic.counts_toward_hand_limit(card, managers, pool) {
                        return true;
                    }
                    normal_cards += 1;
                    if normal_cards <= seeded_normal_limit {
                        true
                    } else {
                        if normal_cards > raw_hand_size {
                            opening_draws.push(card.clone());
                        }
                        false
                    }
                });
            }
            setup.hand.splice(0..0, opening_dealt_ultimates);
            let free_deal_count = setup
                .hand
                .iter()
                .filter(|card| card_mechanic.counts_toward_hand_limit(card, managers, pool))
                .count();
            let initial_deck_num = setup.deck_num;
            let supplemental =
                determinism.draw_cards(&setup.draw_pile, hand_size.saturating_sub(free_deal_count));
            let normal_deck_draws = supplemental
                .iter()
                .filter(|card| !card_mechanic.is_device_card(managers, card))
                .count();
            append(
                &mut result,
                drain::run(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    [RuleOp::Command(BattleCommand::Card(CardCommand::Setup(
                        setup,
                    )))],
                )?,
            );
            let supplemental = (!supplemental.is_empty()).then_some(
                crate::engine::manager::card::CardOpeningDraw {
                    origin: super::refill::OPENING_DRAW_ORIGIN,
                    cards: supplemental,
                    normal_deck_draws,
                },
            );
            if fight_version == FightVersion::V7 {
                push_cue(&mut result.frames, RoundCue::EnterFightDeal);
                let (deal, cards) = super::refill::settle_opening_deal(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    supplemental,
                )?;
                if configured {
                    let count = card_mechanic.refill_hand_len(managers, pool);
                    if count > hand_size {
                        return Err(DrainError::ConfiguredOpeningHandTooLarge {
                            count,
                            limit: hand_size,
                        });
                    }
                }
                dealt_cards = Some(cards);
                append(&mut result, deal);
            } else {
                if let Some(draw) = supplemental {
                    append(
                        &mut result,
                        drain::run(
                            managers,
                            pool,
                            catalog,
                            determinism,
                            context,
                            [RuleOp::Command(BattleCommand::Card(
                                CardCommand::DealOpening(draw),
                            ))],
                        )?,
                    );
                }
                if !opening_team_cards.is_empty() {
                    append(
                        &mut result,
                        drain::run(
                            managers,
                            pool,
                            catalog,
                            determinism,
                            context,
                            [RuleOp::Command(BattleCommand::Card(
                                CardCommand::SetTeamCards(
                                    crate::engine::manager::card::CardSetTeamCards {
                                        origin: CommandOrigin {
                                            domain: RuleDomain::Lifecycle,
                                            key: DefinitionKey::new(0, "OpeningTeamCards"),
                                        },
                                        cards: opening_team_cards,
                                    },
                                ),
                            ))],
                        )?,
                    );
                }
                managers.card.begin_opening_deal(fight_version);
                dealt_cards = Some(managers.card.hand().to_vec());
                push_cue(&mut result.frames, RoundCue::EnterFightDeal);
                let mut deck_counts = Vec::new();
                if initial_deck_num > 0 {
                    deck_counts.push(RoundCue::DeckCount {
                        count: initial_deck_num,
                        team_type: 1,
                    });
                }
                deck_counts.push(RoundCue::DeckCount {
                    count: managers.card.deck_num(),
                    team_type: 1,
                });
                push_cues(&mut result.frames, deck_counts);
            }
        }
        let before_conditions = (fight_version == FightVersion::V7
            && (stage, priority)
                == (
                    SetupStage::RoundStartCondition,
                    effect_time::ROUND_START_ACTOR_DURATION,
                ))
            .then(|| duration_snapshot(managers, &owner_uids));
        let stage_result = if matches!(
            stage,
            SetupStage::RoundStartCondition | SetupStage::RoundStartLate
        ) {
            let active_owners = if stage == SetupStage::RoundStartCondition {
                &condition_owner_uids
            } else {
                &setup_owner_uids
            };
            drain::run_opening_setup_stage_for_owners(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                stage,
                priority,
                active_owners,
                |subscriber| opening_fields.includes_remaining(subscriber),
            )?
        } else if stage == SetupStage::RoundStart && priority == 2 {
            drain::run_buff_act_setup_stage_for_owners(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                stage,
                priority,
                &owner_uids,
            )?
        } else if fight_version == FightVersion::V7
            && stage == SetupStage::RoundStart
            && priority == 1
        {
            drain::run_buff_act_setup_schedule_in_opening_round_phase(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &[(stage, priority)],
                None,
            )?
        } else {
            drain::run_setup_stage(
                managers,
                pool,
                catalog,
                determinism,
                context,
                if opening_round_start {
                    SetupStage::OpeningRoundStart
                } else {
                    stage
                },
                priority,
            )?
        };
        if let Some(before) = before_conditions {
            opening_condition_timers = granted_timers(managers, &owner_uids, &before);
        }
        if stage == SetupStage::RoundStart && priority == 2 {
            let settlement = opening_settlement
                .get_or_insert_with(|| begin_round_phase(RoundPhase::RoundStartSettlement));
            append_opening_settlement(settlement, stage_result, fight_version);
        } else if fight_version == FightVersion::V7
            && stage == SetupStage::RoundStart
            && priority == 1
        {
            append_opening_round_phase(
                opening_settlement
                    .as_mut()
                    .expect("Version7 opens settlement before the late setup lane"),
                stage_result,
            );
        } else {
            append(&mut result, stage_result);
        }
        if matches!(stage, SetupStage::BattleStart | SetupStage::EnterFight) {
            let card_mechanic = crate::engine::mechanic::card::CardMechanic;
            let frozen = opening_ultimate_cards.take().unwrap_or_default();
            let normal = card_mechanic.normal_ultimate_cards(pool, managers);
            let special = card_mechanic.special_team_cards(pool, managers, &[]);
            opening_ultimate_cards = Some(
                pool.attacker_main
                    .iter()
                    .filter_map(|entity| {
                        frozen
                            .iter()
                            .chain(&normal)
                            .chain(&special)
                            .find(|card| card.uid == Some(entity.uid))
                            .cloned()
                    })
                    .collect(),
            );
        }
        if stage == SetupStage::EnterFight {
            append(
                &mut result,
                run_wave_start_triggers(
                    battle_catalog,
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    1,
                )?,
            );
        }
        if stage == SetupStage::RoundStart && priority == 2 {
            if fight_version == FightVersion::V7 {
                let timers = settlement_timers(
                    managers,
                    &owner_uids,
                    opening_duration_snapshot
                        .as_deref()
                        .expect("Version7 captures duration before the opening setup lanes"),
                    &opening_condition_timers,
                );
                let duration = run_round_start_duration(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    &timers,
                )?;
                append_opening_round_phase(
                    opening_settlement
                        .as_mut()
                        .expect("Version7 keeps settlement open through duration setup"),
                    duration,
                );
                continue;
            }
            let (losses, settlement_plan) = run_round_start_loss_mechanics(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                drain::ReactionLane::BuffActsBeforeSettlement,
                None,
            )?;
            let settlement = opening_settlement
                .as_mut()
                .expect("opening round has a settlement phase");
            append_opening_settlement(settlement, losses, fight_version);
            if settlement_plan.capacity_groups.is_empty() {
                let after_loss = run_round_start_after_loss_mechanics(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    &owner_uids,
                    settlement_plan,
                )?;
                append_opening_settlement(settlement, after_loss, fight_version);
            } else {
                append(
                    &mut result,
                    opening_settlement
                        .take()
                        .expect("opening round has a pre-capacity settlement phase"),
                );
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
                append(&mut result, capacity_sync);

                let mut settlement = begin_round_phase(RoundPhase::RoundStartSettlement);
                append_opening_settlement(
                    &mut settlement,
                    run_round_start_skill_mechanics(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        &owner_uids,
                    )?,
                    fight_version,
                );
                opening_settlement = Some(settlement);
            }
        }
    }
    let opening_hand_limit = opening_hand_limit.expect("start schedule has one CardSetup stage");
    let opening_refill = super::run_opening_hand_refill(
        managers,
        pool,
        catalog,
        determinism,
        context,
        opening_hand_limit.hand_size,
        super::OpeningRefillSeed {
            draws: opening_draws,
        },
    )?;
    let dealt_slots = if opening_hand_limit.skill_slots != 0 && fight_version == FightVersion::V7 {
        opening_hand_limit.dealt_skill_slots(
            crate::engine::mechanic::card::CardMechanic.refill_hand_len(managers, pool),
            0,
        )
    } else {
        0
    };
    determinism.clear_card_draws();
    append(&mut result, opening_refill);
    let owner_uids = pool
        .attacker_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    let reaction_duration = if fight_version == FightVersion::V7 {
        drain::opening_round_start_card_duration(managers, &owner_uids)
    } else {
        None
    };
    let card_duration = if fight_version == FightVersion::V7 {
        buff_act::add_sp_temp_card::opening_duration(managers, &owner_uids)
    } else {
        None
    };
    append(
        &mut result,
        drain::run_group_event(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::Kind(EventKind::RoundStartCard),
            drain::ReactionLane::BuffActs,
            Some(&owner_uids),
        )?,
    );
    append(
        &mut result,
        drain::run_group_event(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::Kind(EventKind::RoundStartCard),
            drain::ReactionLane::Skills,
            Some(&owner_uids),
        )?,
    );
    append(
        &mut result,
        super::sovereign::run_unlock(managers, pool, catalog, determinism, context)?,
    );
    append(
        &mut result,
        drain::run_round_start_card_duration(
            managers,
            pool,
            catalog,
            determinism,
            context,
            reaction_duration.into_iter().chain(card_duration),
        )?,
    );
    append(
        &mut result,
        run_card_energy_allocation(managers, pool, catalog, determinism, context, 1)?,
    );
    append(
        &mut result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::EnterBattleStatic,
            0,
        )?,
    );
    push_cue(
        &mut result.frames,
        RoundCue::DeckCount {
            count: managers.card.deck_num(),
            team_type: 1,
        },
    );
    dealt_cards
        .as_mut()
        .expect("start schedule has one CardSetup stage")
        .extend_from_slice(managers.card.refilled());
    if managers.card.has_hand_limit_to_settle(dealt_slots) {
        append(
            &mut result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::Card(
                    CardCommand::ClearHandLimit {
                        origin: HAND_LIMIT_CLEANUP_ORIGIN,
                        dealt_slots,
                    },
                ))],
            )?,
        );
    }
    append(
        &mut result,
        run_ai_preparation(managers, pool, catalog, determinism, context)?,
    );
    Ok((
        result,
        dealt_cards.expect("start schedule has one CardSetup stage"),
    ))
}

mod before_duration;
mod deal;
mod opening;
mod opening_health;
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
pub(crate) use settle::settle_round_start;
