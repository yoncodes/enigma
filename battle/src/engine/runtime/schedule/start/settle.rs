use super::policy::RoundStartVersionPolicy;
use super::*;
use crate::engine::fight::rules::Side;

pub(super) fn round_start_setup_owner_uids(owner_uids: &[i64], team: i32) -> Vec<i64> {
    let mut setup_owner_uids = owner_uids.to_vec();
    let side_owner_uid = match team {
        1 => crate::engine::fight::rules::ATTACKER_SIDE_UID,
        2 => crate::engine::fight::rules::DEFENDER_SIDE_UID,
        _ => return setup_owner_uids,
    };
    if !setup_owner_uids.contains(&side_owner_uid) {
        setup_owner_uids.push(side_owner_uid);
    }
    setup_owner_uids
}

fn settled_death_uids(result: &DrainResult) -> impl Iterator<Item = i64> + '_ {
    result.outcomes.iter().filter_map(|outcome| match outcome {
        RuleOutcome::DeathSettlement(death) => Some(death.transition().target_uid),
        _ => None,
    })
}

#[cfg(test)]
pub fn run_round_start_split(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    team_type: i32,
) -> Result<(DrainResult, DrainResult), DrainError> {
    let mut before = run_before_ai_round_start(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        team_type,
        &[],
        None,
    )?;
    let base_hand_size = crate::engine::manager::card::start::hand_size_from_count(
        pool.attacker_main
            .iter()
            .filter(|entity| managers.hp.current(entity.uid) > 0)
            .count(),
        managers.fight_version(),
    );
    let hand_size = crate::engine::mechanic::card::CardMechanic.normal_hand_limit(
        base_hand_size,
        managers,
        pool,
    );
    let (after, next_round, _, _) = run_round_start_after_ai_split(
        managers,
        pool,
        catalog,
        determinism,
        context,
        &[],
        hand_size,
    )?;
    append(&mut before, after);
    Ok((before, next_round))
}

pub fn run_before_ai_round_start(
    battle: BattleAccess<'_>,
    _team_type: i32,
    wave_entry_condition_uids: &[i64],
    action_phase_team: Option<i32>,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let window = if action_phase_team.is_some_and(|team| Side::Defender.is(team)) {
        crate::engine::manager::entity::DefenderEntryWindow::Immediate
    } else {
        managers.entity.defender_entry_window()
    };
    super::super::defender_entry::with_defender_entry_window(managers, window, |managers| {
        run_before_ai_round_start_body(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            wave_entry_condition_uids,
            action_phase_team,
        )
    })
}

fn run_before_ai_round_start_body(
    battle: BattleAccess<'_>,
    wave_entry_condition_uids: &[i64],
    action_phase_team: Option<i32>,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result =
        super::super::sovereign::run_unlock(managers, pool, catalog, determinism, context)?;
    let owner_uids = pool.defender_action_owner_uids(&managers.hp);
    let round_start_duration_snapshot = duration_snapshot(managers, &owner_uids);
    let setup_owner_uids = round_start_setup_owner_uids(&owner_uids, 2);
    let (conditions, pending_settlement, split_losses) = run_round_start_before_duration(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        2,
        &owner_uids,
        false,
        wave_entry_condition_uids,
        action_phase_team,
        &[],
    )?;
    append(&mut result, conditions.result);
    debug_assert!(pending_settlement.capacity_groups.is_empty());
    debug_assert!(
        split_losses.losses.frames.is_empty() && split_losses.loss_reactions.frames.is_empty()
    );
    if let Some(team) = action_phase_team {
        let damage_heal_settlement = run_round_start_damage_heal_settlement(
            managers,
            pool,
            catalog,
            determinism,
            context,
            team,
        )?;
        append(&mut result, damage_heal_settlement);
        let policy = RoundStartVersionPolicy::for_version(managers.fight_version());
        let duration = if policy.track_granted_settlement_timers {
            let timers = settlement_timers(
                managers,
                &owner_uids,
                &round_start_duration_snapshot,
                &conditions.granted_timers,
            );
            let mut duration =
                run_round_start_duration(managers, pool, catalog, determinism, context, &timers)?;
            append(
                &mut duration,
                drain::run(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    duration_advance_rule(
                        effect_time::ROUND_START_AFTER_REACTION_DURATION,
                        &round_start_duration_snapshot,
                    ),
                )?,
            );
            duration
        } else {
            run_round_start_durations(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &round_start_duration_snapshot,
            )?
        };
        let split = Side::Defender.is(team) && policy.split_defender_action_phase_settlement;
        let late_setup = drain::run_side_round_start_late(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            team,
            &setup_owner_uids,
            split.then_some(drain::DefenderRoundStartPart::BeforePowerClear),
        )?;
        let mut action_phase = begin_round_phase(RoundPhase::ActionPhaseStart { team });
        append_round_phase(&mut action_phase, duration);
        append_round_phase(&mut action_phase, late_setup);
        append_round_phase(
            &mut action_phase,
            run_action_phase_start(managers, pool, catalog, determinism, context, team)?,
        );
        append(&mut result, action_phase);
        if split {
            append(
                &mut result,
                drain::run_side_round_start_late(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    team,
                    &setup_owner_uids,
                    Some(drain::DefenderRoundStartPart::AfterPowerClear),
                )?,
            );
            let channel_resolution = drain::run_group_event(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                BattleEvent::RoundStart,
                drain::ReactionLane::RoundStart(drain::RoundStartBuffLane::ChannelResolution),
                Some(&owner_uids),
            )?;
            if !channel_resolution.outcomes.is_empty() {
                append(&mut result, channel_resolution);
            }
        }
        if Side::Defender.is(team) && managers.field.get(team).is_some() {
            append(
                &mut result,
                drain::run_defender_array_sync(BattleAccess::new(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                ))?,
            );
        }
    } else {
        let defender_late_context = TargetContext {
            current_round: context
                .defender_start_round
                .unwrap_or_else(|| context.current_round.saturating_sub(1).max(0)),
            ..context
        };
        append(
            &mut result,
            drain::run_setup_stage_for_owners(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                SetupStage::RoundStartLate,
                0,
                &setup_owner_uids,
            )?,
        );
        append(
            &mut result,
            drain::run_setup_stage_for_owners(
                BattleAccess::new(managers, pool, catalog, determinism, defender_late_context),
                SetupStage::RoundStartLate,
                setup_priority::ROUND_START_INTERVAL,
                &setup_owner_uids,
            )?,
        );
    }
    let action_phase_reactions = drain::run_grouped_owner_event(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        BattleEvent::Kind(EventKind::DefenderActionPhaseStart),
        &setup_owner_uids,
        drain::ReactionLane::Skills,
    )?;
    if !action_phase_reactions.outcomes.is_empty() {
        append(&mut result, action_phase_reactions);
    }
    Ok(result)
}

#[cfg(test)]
pub fn run_round_start_after_ai_split(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    entering_uids: &[i64],
    hand_size: usize,
) -> Result<
    (
        DrainResult,
        DrainResult,
        Vec<sonettobuf::CardInfo>,
        Vec<sonettobuf::CardInfo>,
    ),
    DrainError,
> {
    let started = settle_round_start(managers, pool, catalog, determinism, context, entering_uids)?;
    deal_round_start(
        managers,
        pool,
        catalog,
        determinism,
        context,
        started,
        crate::engine::mechanic::card::DealLimit {
            hand_size,
            ..Default::default()
        },
    )
}

pub(crate) fn settle_round_start(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    entering_uids: &[i64],
) -> Result<RoundStart, DrainError> {
    settle_round_start_with_cues(
        managers,
        pool,
        catalog,
        determinism,
        context,
        entering_uids,
        [RoundCue::ChangeRound {
            round: context.current_round,
        }],
    )
}

pub(crate) fn settle_extra_round_start(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    entering_uids: &[i64],
) -> Result<RoundStart, DrainError> {
    settle_round_start_with_cues(
        managers,
        pool,
        catalog,
        determinism,
        context,
        entering_uids,
        [
            RoundCue::ChangeRound {
                round: context.current_round,
            },
            RoundCue::ExtraRoundGranted,
        ],
    )
}

pub(crate) fn settle_standard_round_start_after_extra_round(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    entering_uids: &[i64],
    extra_round_flag_delta: i32,
) -> Result<RoundStart, DrainError> {
    settle_round_start_with_cues(
        managers,
        pool,
        catalog,
        determinism,
        context,
        entering_uids,
        [
            RoundCue::ChangeRound {
                round: context.current_round,
            },
            RoundCue::ExtraRoundCleared {
                delta: extra_round_flag_delta,
            },
        ],
    )
}

fn settle_round_start_with_cues(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    entering_uids: &[i64],
    round_cues: impl IntoIterator<Item = RoundCue>,
) -> Result<RoundStart, DrainError> {
    // These mechanics are the first actions of the next round, even though they are projected in
    // the preceding BeginRound reply. Their reactions use the next round's fresh quotas.
    managers.begin_reaction_round();
    let live_pool = pool.runtime_view(managers);
    let mut owner_uids = live_pool
        .attacker_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    owner_uids.extend(live_pool.assist_boss(crate::engine::fight::rules::ATTACKER_SIDE_UID));
    let setup_owner_uids = round_start_setup_owner_uids(&owner_uids, 1);
    let mut duration_owner_uids = owner_uids.clone();
    duration_owner_uids.push(crate::engine::manager::emitter::UID);
    let round_start_duration_snapshot = duration_snapshot(managers, &duration_owner_uids);
    let policy = RoundStartVersionPolicy::for_version(managers.fight_version());
    let mut fight_steps = DrainResult::default();
    push_cues(&mut fight_steps.frames, round_cues);
    if !entering_uids.is_empty() {
        append(
            &mut fight_steps,
            run_wave_entry_setup(managers, pool, catalog, determinism, context, entering_uids)?,
        );
    }
    append(
        &mut fight_steps,
        drain::run_setup_stage_for_owners(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupStage::RoundStart,
            setup_priority::ROUND_START_CHANNEL_CLOCK,
            &owner_uids,
        )?,
    );
    let defender_round_start_owner_uids = if policy.include_defender_round_start_owners {
        let mut defender_owner_uids = live_pool
            .defender_main
            .iter()
            .filter(|entity| managers.hp.current(entity.uid) > 0)
            .map(|entity| entity.uid)
            .collect::<Vec<_>>();
        defender_owner_uids
            .extend(live_pool.assist_boss(crate::engine::fight::rules::DEFENDER_SIDE_UID));
        round_start_setup_owner_uids(&defender_owner_uids, 2)
    } else {
        Vec::new()
    };
    let (conditions, settlement_plan, mut split_losses) = run_round_start_before_duration(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        1,
        &owner_uids,
        true,
        entering_uids,
        None,
        &defender_round_start_owner_uids,
    )?;
    let mut granted_timers = conditions.granted_timers;
    if policy.track_granted_settlement_timers {
        granted_timers.extend(timer_grants(&split_losses.losses));
        granted_timers.extend(timer_grants(&split_losses.loss_reactions));
    }
    if policy.settle_round_start_reaction_cycles {
        promotion::settle_reaction_cycles(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &mut split_losses.losses,
        )?;
        if !split_losses.loss_reactions.frames.is_empty() {
            promotion::settle_reaction_cycles(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &mut split_losses.loss_reactions,
            )?;
        }
    }
    let mut pre_sync_defeated = Vec::new();
    if policy.track_scheduled_death_card_cleanup {
        pre_sync_defeated.extend(settled_death_uids(&split_losses.losses));
        pre_sync_defeated.extend(settled_death_uids(&split_losses.loss_reactions));
    }
    let damage_heal_settlement = run_round_start_damage_heal_settlement(
        managers,
        pool,
        catalog,
        determinism,
        context,
        Side::Attacker.team_type(),
    )?;
    let has_damage_heal_settlement = !damage_heal_settlement.outcomes.is_empty()
        || damage_heal_settlement
            .frames
            .iter()
            .any(|frame| !frame.items.is_empty());
    append(&mut fight_steps, conditions.result);
    append(&mut fight_steps, split_losses.losses);
    let mut settlement = begin_round_phase(RoundPhase::RoundStartSettlement);
    if has_damage_heal_settlement {
        if !split_losses.loss_reactions.frames.is_empty() {
            let mut loss_phase = begin_round_phase(RoundPhase::RoundStartLossReactions);
            append_round_phase(&mut loss_phase, split_losses.loss_reactions);
            append(&mut fight_steps, loss_phase);
        }
        append(&mut fight_steps, damage_heal_settlement);
    } else if !split_losses.loss_reactions.frames.is_empty() {
        append_round_phase(&mut settlement, split_losses.loss_reactions);
    }
    let buff_setup = drain::run_buff_act_setup_stage_for_owners(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        SetupStage::RoundStart,
        2,
        &owner_uids,
    )?;
    if policy.track_granted_settlement_timers {
        granted_timers.extend(timer_grants(&buff_setup));
    }
    append_round_phase(&mut settlement, buff_setup);
    append_round_phase(
        &mut settlement,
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
    if policy.track_granted_settlement_timers {
        let timers = settlement_timers(
            managers,
            &duration_owner_uids,
            &round_start_duration_snapshot,
            &granted_timers,
        );
        append_round_phase(
            &mut settlement,
            run_round_start_duration(managers, pool, catalog, determinism, context, &timers)?,
        );
    } else {
        let duration = run_round_start_durations(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &round_start_duration_snapshot,
        )?;
        append_round_phase(&mut settlement, duration);
    }
    let event_setup = drain::run_round_start_event_setup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &setup_owner_uids,
        ROUND_START_EVENT_SETUP,
        policy.version,
    )?;
    let mut scheduled_card_cleanup = Vec::new();
    if policy.track_scheduled_death_card_cleanup {
        scheduled_card_cleanup.extend(settled_death_uids(&event_setup));
    }
    append_round_phase(&mut settlement, event_setup);
    if policy.owner_scoped_settlement_setup {
        append_round_phase(
            &mut settlement,
            drain::run_buff_act_setup_schedule_for_owners_in_round_phase(
                managers,
                pool,
                catalog,
                determinism,
                context,
                ROUND_START_SETTLEMENT_SETUP,
                &setup_owner_uids,
            )?,
        );
    } else {
        append_round_phase(
            &mut settlement,
            drain::run_setup_schedule(
                drain::BattleAccess::new(managers, pool, catalog, determinism, context),
                ROUND_START_SETTLEMENT_SETUP,
                drain::SetupScope::default(),
            )?,
        );
    }
    if policy.defer_after_reaction_channel_to_stage_104 {
        append_round_phase(
            &mut settlement,
            run_action_phase_start(managers, pool, catalog, determinism, context, 1)?,
        );
    }
    let pre_sync_card_cleanup = if policy.track_scheduled_death_card_cleanup {
        let mut owners = pool
            .attacker_all
            .iter()
            .chain(pool.defender_all.iter())
            .map(|entity| entity.uid)
            .filter(|uid| {
                pre_sync_defeated.contains(uid)
                    && !managers
                        .entity
                        .has_pending_reserve_promotion(*uid, &managers.hp)
            })
            .collect::<Vec<_>>();
        for uid in pre_sync_defeated {
            if !owners.contains(&uid)
                && !managers
                    .entity
                    .has_pending_reserve_promotion(uid, &managers.hp)
            {
                owners.push(uid);
            }
        }
        if owners.is_empty() {
            DrainResult::default()
        } else {
            run_entity_card_cleanup(managers, pool, catalog, determinism, context, owners)?
        }
    } else {
        DrainResult::default()
    };
    let mut sync_phase = begin_round_phase(RoundPhase::RoundStartSync);
    if policy.defer_after_reaction_channel_to_stage_104 {
        append_round_phase(
            &mut sync_phase,
            drain::run_group_event(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                BattleEvent::RoundStart,
                drain::ReactionLane::RoundStart(drain::RoundStartBuffLane::AfterReactionDuration),
                Some(&owner_uids),
            )?,
        );
        append_round_phase(
            &mut sync_phase,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                duration_advance_rule(
                    effect_time::ROUND_START_AFTER_REACTION_DURATION,
                    &round_start_duration_snapshot,
                ),
            )?,
        );
    }
    let (sync_setup, late_setup) = if policy.unified_round_sync_setup {
        (
            drain::run_round_sync_setup_in_owner_order(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &setup_owner_uids,
            )?,
            DrainResult::default(),
        )
    } else {
        (
            drain::run_setup_schedule_in_owner_order_round_phase(
                managers,
                pool,
                catalog,
                determinism,
                context,
                ROUND_START_VERSION6_SYNC_SETUP,
                &setup_owner_uids,
            )?,
            drain::run_setup_schedule(
                drain::BattleAccess::new(managers, pool, catalog, determinism, context),
                &[
                    (SetupStage::RoundStartLate, 0),
                    (
                        SetupStage::RoundStartLate,
                        setup_priority::ROUND_START_INTERVAL,
                    ),
                ],
                drain::SetupScope {
                    owner_uids: Some(&setup_owner_uids),
                    frame_container: drain::SetupFrameContainer::RoundPhase,
                    cleanup_owner: drain::DefenderCardCleanupOwner::ScheduledRoundPhase,
                },
            )?,
        )
    };
    if policy.track_scheduled_death_card_cleanup {
        scheduled_card_cleanup.extend(settled_death_uids(&sync_setup));
    }
    append_round_phase(&mut sync_phase, sync_setup);
    let channel_resolution = if policy.defer_after_reaction_channel_to_stage_104 {
        let resolution = drain::run_group_event(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::RoundStart,
            drain::ReactionLane::RoundStart(drain::RoundStartBuffLane::ChannelResolution),
            Some(&owner_uids),
        )?;
        if policy.track_scheduled_death_card_cleanup {
            scheduled_card_cleanup.extend(settled_death_uids(&resolution));
        }
        resolution
    } else {
        DrainResult::default()
    };
    let deferred_settlement_setup = if policy.unified_round_sync_setup {
        drain::run_skill_setup_schedule(
            drain::BattleAccess::new(managers, pool, catalog, determinism, context),
            ROUND_START_SETTLEMENT_SETUP,
            None,
            drain::SetupFrameContainer::Standalone,
        )?
    } else {
        DrainResult::default()
    };
    let mut defeated_owners = pool
        .attacker_all
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) <= 0)
        .map(|entity| entity.uid)
        .chain(
            pool.defender_all
                .iter()
                .filter(|entity| managers.hp.current(entity.uid) <= 0)
                .map(|entity| entity.uid),
        )
        .collect::<Vec<_>>();
    for uid in scheduled_card_cleanup {
        if !defeated_owners.contains(&uid)
            && !managers
                .entity
                .has_pending_reserve_promotion(uid, &managers.hp)
        {
            defeated_owners.push(uid);
        }
    }
    let card_cleanup = run_entity_card_cleanup(
        managers,
        pool,
        catalog,
        determinism,
        context,
        defeated_owners,
    )?;
    append(&mut fight_steps, settlement);
    append(&mut fight_steps, pre_sync_card_cleanup);
    if policy.unified_round_sync_setup {
        append_round_phase(&mut sync_phase, late_setup);
        append(&mut fight_steps, sync_phase);
        if !channel_resolution.outcomes.is_empty() {
            append(&mut fight_steps, channel_resolution);
        }
        append(&mut fight_steps, deferred_settlement_setup);
    } else {
        append(&mut fight_steps, sync_phase);
        append(&mut fight_steps, late_setup);
    }
    append(&mut fight_steps, card_cleanup);
    Ok(RoundStart {
        steps: fight_steps,
        owner_uids,
    })
}

pub(in super::super) fn run_round_start_owner_settlement(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    mut settlement_plan: RoundStartSettlementPlan,
) -> Result<DrainResult, DrainError> {
    managers.buff.begin_transaction();
    let owner_settlement: Result<DrainResult, DrainError> = (|| {
        let mut result = DrainResult::default();
        for owner_uid in std::mem::take(&mut settlement_plan.buff_owner_uids) {
            if let Some(group) = settlement_plan.take_capacity(owner_uid) {
                append(
                    &mut result,
                    drain::run_command_group(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        group.operations,
                    )?,
                );
            }
            append(
                &mut result,
                drain::run_group_event(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    BattleEvent::RoundStart,
                    drain::ReactionLane::RoundStart(drain::RoundStartBuffLane::AfterSettlement),
                    Some(std::slice::from_ref(&owner_uid)),
                )?,
            );
        }
        settlement_plan.require_settled()?;
        Ok(result)
    })();
    managers.buff.end_transaction();
    owner_settlement
}
