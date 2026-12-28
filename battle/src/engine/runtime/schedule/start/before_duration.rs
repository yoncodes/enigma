use super::policy::RoundStartVersionPolicy;
use super::*;
use crate::engine::fight::rules::Side;

pub(super) fn run_round_start_before_duration(
    battle: BattleAccess<'_>,
    team: i32,
    owner_uids: &[i64],
    split_settlement: bool,
    wave_entry_condition_uids: &[i64],
    action_phase_team: Option<i32>,
    opposing_round_start_owner_uids: &[i64],
) -> Result<
    (
        RoundStartConditions,
        RoundStartSettlementPlan,
        drain::SplitRoundStartLoss,
    ),
    DrainError,
> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let actor_timers = duration_snapshot(managers, owner_uids);
    let setup_owner_uids = round_start_setup_owner_uids(owner_uids, team);
    let field_ops = managers
        .field
        .states()
        .filter(|state| state.team == team)
        .filter_map(|state| {
            let thresholds = crate::engine::skill::behavior::magic_circle::field_thresholds(
                state.definition.field_id,
                state.team,
                managers,
            );
            (!thresholds.is_empty()).then_some(RuleOp::Command(BattleCommand::Field(
                crate::engine::manager::field::FieldCommand {
                    origin: state.origin,
                    team: state.team,
                    operation: crate::engine::manager::field::FieldOperation::ResolveLevel {
                        thresholds,
                    },
                },
            )))
        })
        .collect::<Vec<_>>();
    let mut result = drain::run(managers, pool, catalog, determinism, context, field_ops)?;
    let policy = RoundStartVersionPolicy::for_version(managers.fight_version());
    let track_condition_timers =
        policy.track_granted_settlement_timers && (split_settlement || action_phase_team.is_some());
    let mut condition_timers = if track_condition_timers {
        timer_grants(&result).collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    if Side::Attacker.is(team) && policy.version == crate::engine::fight::versions::FightVersion::V7
    {
        let mut initial_fields = drain::OpeningFields::default();
        append(
            &mut result,
            initial_fields.deploy(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &setup_owner_uids,
            )?,
        );
    }
    let defender_conditions = Side::Defender.is(team);
    let defender_condition_owners = defender_conditions
        .then(|| super::super::settlement::defender_round_owner_uids(pool, managers));
    let condition_owner_uids = defender_condition_owners
        .as_deref()
        .unwrap_or(&setup_owner_uids);
    let setup = if defender_conditions {
        ROUND_START_DEFENDER_BEFORE_DURATION_SETUP_V7
    } else {
        ROUND_START_BEFORE_DURATION_SETUP
    };
    for &(stage, priority) in setup {
        if split_settlement
            && stage == SetupStage::RoundStartCondition
            && priority == setup_priority::CONDITION_BEFORE_DURATION
        {
            continue;
        }
        if stage == SetupStage::RoundStartCondition
            && effect_time::ROUND_START_CONDITION_DURATION_STAGES.contains(&priority)
        {
            append(
                &mut result,
                drain::run(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    duration_advance_rule(priority, &actor_timers),
                )?,
            );
        }
        let pending_owner_uids = if stage == SetupStage::RoundStartCondition {
            condition_owner_uids.to_vec()
        } else if (stage, priority) == (SetupStage::RoundStart, -1) {
            setup_owner_uids
                .iter()
                .chain(opposing_round_start_owner_uids)
                .copied()
                .collect::<Vec<_>>()
        } else {
            setup_owner_uids.clone()
        };
        if Side::Attacker.is(team) && (stage, priority) == (SetupStage::RoundStart, -1) {
            append(
                &mut result,
                run_round_start_side_clock(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    &pending_owner_uids,
                    wave_entry_condition_uids,
                    policy.settle_round_start_reaction_cycles,
                )?,
            );
            continue;
        }
        let before_conditions = (track_condition_timers
            && stage == SetupStage::RoundStartCondition
            && matches!(
                priority,
                effect_time::ROUND_START_ACTOR_DURATION | setup_priority::CONDITION_BEFORE_DURATION
            ))
        .then(|| duration_snapshot(managers, owner_uids));
        let battle = BattleAccess::new(managers, pool, catalog, determinism, context);
        let entries = if action_phase_team == Some(team) && stage == SetupStage::RoundStartCondition
        {
            drain::run_side_round_start_condition(battle, team, priority, &pending_owner_uids)?
        } else {
            drain::run_setup_stage_for_owners(battle, stage, priority, &pending_owner_uids)?
        };
        append(&mut result, entries);
        if let Some(before) = before_conditions {
            condition_timers.extend(granted_timers(managers, owner_uids, &before));
        }
    }
    if !split_settlement {
        append(
            &mut result,
            drain::run_setup_stage_for_owners(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                SetupStage::RoundTransitionStart,
                0,
                &setup_owner_uids,
            )?,
        );
    }
    let lane = if split_settlement && policy.defer_after_reaction_channel_to_stage_104 {
        drain::ReactionLane::RoundStart(drain::RoundStartBuffLane::BeforeReactionDuration)
    } else if Side::Defender.is(team)
        && Side::Defender.is(action_phase_team)
        && policy.split_defender_action_phase_settlement
    {
        drain::ReactionLane::RoundStart(drain::RoundStartBuffLane::BeforeChannelResolution)
    } else {
        drain::ReactionLane::RoundStart(drain::RoundStartBuffLane::AllBeforeSettlement)
    };
    let periodic_defender_settlement = Side::Defender.is(team)
        && Side::Defender.is(action_phase_team)
        && only_periodic_cure(managers, owner_uids, lane);
    if split_settlement {
        let (mut losses, settlement_plan) = run_round_start_loss_mechanics_split(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            lane,
            Some(owner_uids),
        )?;
        let before_conditions =
            track_condition_timers.then(|| duration_snapshot(managers, owner_uids));
        let before_duration_conditions = drain::run_setup_stage_for_owners(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupStage::RoundStartCondition,
            setup_priority::CONDITION_BEFORE_DURATION,
            condition_owner_uids,
        )?;
        if let Some(before) = before_conditions {
            condition_timers.extend(granted_timers(managers, owner_uids, &before));
        }
        if !losses.losses.frames.is_empty() {
            append_opening_round_phase(&mut losses.losses, before_duration_conditions);
        } else {
            append(&mut losses.losses, before_duration_conditions);
        }
        append(
            &mut losses.losses,
            drain::run_setup_stage_for_owners(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                SetupStage::RoundTransitionStart,
                0,
                &setup_owner_uids,
            )?,
        );
        return Ok((
            RoundStartConditions {
                result,
                granted_timers: condition_timers,
            },
            settlement_plan,
            losses,
        ));
    }
    let (losses, settlement_plan) = run_round_start_loss_mechanics(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        lane,
        Some(owner_uids),
    )?;
    let mut round_start_event = begin_round_start_event();
    if periodic_defender_settlement {
        append(&mut result, losses);
    } else {
        append_round_phase(&mut round_start_event, losses);
    }
    append_round_phase(
        &mut round_start_event,
        run_round_start_after_loss_mechanics(
            managers,
            pool,
            catalog,
            determinism,
            context,
            owner_uids,
            settlement_plan,
        )?,
    );
    if action_phase_team.is_none() {
        append_round_phase(
            &mut round_start_event,
            run_round_start_durations(
                managers,
                pool,
                catalog,
                determinism,
                context,
                &actor_timers,
            )?,
        );
    }
    append_round_phase(
        &mut round_start_event,
        drain::run_setup_schedule(
            drain::BattleAccess::new(managers, pool, catalog, determinism, context),
            ROUND_START_EVENT_SETUP,
            drain::SetupScope {
                owner_uids: Some(&setup_owner_uids),
                frame_container: drain::SetupFrameContainer::RoundPhase,
                cleanup_owner: drain::DefenderCardCleanupOwner::DeathAction,
            },
        )?,
    );
    append(&mut result, round_start_event);
    Ok((
        RoundStartConditions {
            result,
            granted_timers: condition_timers,
        },
        RoundStartSettlementPlan::default(),
        drain::SplitRoundStartLoss::default(),
    ))
}

fn only_periodic_cure(
    managers: &BattleManagers,
    owner_uids: &[i64],
    lane: drain::ReactionLane,
) -> bool {
    let subscribers =
        crate::engine::skill::subscriber::for_active_buffs(managers, EventKind::RoundStart);
    let mut pre_settlement = subscribers.iter().filter(|subscriber| {
        let key = subscriber.key;
        owner_uids.contains(&subscriber.owner_uid)
            && lane.accepts_buff_act(
                key.definition.opcode,
                key.definition.type_name,
                Some(subscriber.effect_time),
                key.timing,
            )
    });
    let periodic = |subscriber: &crate::engine::skill::subscriber::BuffActSubscriber| {
        buff_act::registry::find(
            subscriber.key.definition.opcode,
            subscriber.key.definition.type_name,
        )
        .is_some_and(|definition| {
            definition.runtime.schedule.round_start.recurring
                == buff_act::registry::RecurringRoundStart::OutsideRoundStartFrame
        }) && subscriber.effect_time == effect_time::ROUND_START_BEFORE_CONDITION_DURATION
    };
    pre_settlement.next().is_some_and(periodic) && pre_settlement.all(periodic)
}

fn round_start_loss_cleanup_owner(
    managers: &BattleManagers,
    lane: drain::ReactionLane,
) -> drain::DefenderCardCleanupOwner {
    if RoundStartVersionPolicy::for_version(managers.fight_version())
        .track_scheduled_death_card_cleanup
        && matches!(
            lane,
            drain::ReactionLane::RoundStart(drain::RoundStartBuffLane::BeforeReactionDuration)
        )
    {
        drain::DefenderCardCleanupOwner::ScheduledRoundPhase
    } else {
        drain::DefenderCardCleanupOwner::DeathAction
    }
}

fn build_round_start_settlement_plan(
    managers: &BattleManagers,
    lane: drain::ReactionLane,
    buff_owner_uids: Option<&[i64]>,
    mut active_features: Vec<crate::engine::manager::buff::ActiveBuffFeature>,
    loss_result: &DrainResult,
) -> Result<RoundStartSettlementPlan, DrainError> {
    let loss_by_instance = raspberry_losses(loss_result);
    let buff_owner_uids = buff_owner_uids.map_or_else(
        || {
            active_features
                .iter()
                .map(|feature| feature.owner_uid)
                .fold(Vec::new(), |mut owners, owner_uid| {
                    if !owners.contains(&owner_uid) {
                        owners.push(owner_uid);
                    }
                    owners
                })
        },
        <[i64]>::to_vec,
    );
    if matches!(
        lane,
        drain::ReactionLane::Opening(
            drain::OpeningRoundStartLane::HealthSettlement
                | drain::OpeningRoundStartLane::BeforeSettlement
        )
    ) {
        active_features.retain(|feature| {
            feature.act_id().is_some_and(|opcode| {
                lane.accepts_buff_act(
                    opcode,
                    &feature.act_type,
                    Some(feature.effect_time),
                    crate::engine::event::subscription::ReactionTiming::Immediate,
                )
            })
        });
    }
    let capacity_groups = crate::engine::mechanic::shadow_cloak::capacity_rule_groups(
        managers,
        &active_features,
        &loss_by_instance,
    )?;
    Ok(RoundStartSettlementPlan::new(
        capacity_groups,
        buff_owner_uids,
    ))
}

pub(super) fn run_round_start_loss_mechanics_split(
    battle: BattleAccess<'_>,
    lane: drain::ReactionLane,
    buff_owner_uids: Option<&[i64]>,
) -> Result<(drain::SplitRoundStartLoss, RoundStartSettlementPlan), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let active_features = managers.buff.active_features(&managers.hp);
    let cleanup_owner = round_start_loss_cleanup_owner(managers, lane);
    let split = drain::run_round_start_loss_split(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        lane,
        buff_owner_uids,
        cleanup_owner,
    )?;
    let plan = build_round_start_settlement_plan(
        managers,
        lane,
        buff_owner_uids,
        active_features,
        &split.losses,
    )?;
    Ok((split, plan))
}

pub(super) fn run_round_start_loss_mechanics(
    battle: BattleAccess<'_>,
    lane: drain::ReactionLane,
    buff_owner_uids: Option<&[i64]>,
) -> Result<(DrainResult, RoundStartSettlementPlan), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let active_features = managers.buff.active_features(&managers.hp);
    let cleanup_owner = round_start_loss_cleanup_owner(managers, lane);
    let result = drain::run_group_event_lanes_with_cleanup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        BattleEvent::RoundStart,
        &[lane],
        buff_owner_uids,
        cleanup_owner,
    )?;
    let plan = build_round_start_settlement_plan(
        managers,
        lane,
        buff_owner_uids,
        active_features,
        &result,
    )?;
    Ok((result, plan))
}

pub(in super::super) fn raspberry_losses(
    result: &DrainResult,
) -> std::collections::HashMap<(i64, i64), i32> {
    let mut losses = std::collections::HashMap::new();
    for outcome in &result.outcomes {
        match outcome {
            RuleOutcome::Hp(execution) => record_raspberry_loss(&execution.changes, &mut losses),
            RuleOutcome::HpBatch(batch) => {
                for execution in batch {
                    record_raspberry_loss(&execution.changes, &mut losses);
                }
            }
            _ => {}
        }
    }
    losses
}

fn record_raspberry_loss(
    changes: &crate::engine::manager::hp::HpChanges,
    losses: &mut std::collections::HashMap<(i64, i64), i32>,
) {
    if !buff_act::raspberry::owns_loss(changes.origin) {
        return;
    }
    let Some(hp) = changes.hp.filter(|hp| hp.delta < 0) else {
        return;
    };
    let Some(hurt) = hp.hurt.filter(|hurt| hurt.buff_uid != 0) else {
        return;
    };
    let loss = losses.entry((hp.target_uid, hurt.buff_uid)).or_default();
    *loss = loss.saturating_add(hp.delta.saturating_abs());
}

pub(super) fn run_round_start_skill_mechanics(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    drain::run_group_event(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        BattleEvent::RoundStart,
        drain::ReactionLane::Skills,
        Some(owner_uids),
    )
}

pub(super) fn run_round_start_damage_heal_settlement(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    team: i32,
) -> Result<DrainResult, DrainError> {
    let live_pool = pool.runtime_view(managers);
    let ops = crate::engine::damage::heal_settlement::take_settlement_rule_ops(
        managers,
        &live_pool,
        catalog,
        determinism,
        context,
        team,
    );
    drain::run(managers, pool, catalog, determinism, context, ops)
}

pub(super) fn run_round_start_after_loss_mechanics(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
    settlement_plan: RoundStartSettlementPlan,
) -> Result<DrainResult, DrainError> {
    let mut result = run_round_start_owner_settlement(
        managers,
        pool,
        catalog,
        determinism,
        context,
        settlement_plan,
    )?;
    append(
        &mut result,
        run_round_start_skill_mechanics(managers, pool, catalog, determinism, context, owner_uids)?,
    );
    Ok(result)
}
