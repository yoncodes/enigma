use crate::engine::fight::versions::FightVersion;

use super::super::reactions::terminal_owner_scope;
use super::*;

pub fn run_command_group(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    operations: impl IntoIterator<Item = RuleOp>,
) -> Result<DrainResult, DrainError> {
    run_command_group_as(
        managers,
        pool,
        catalog,
        determinism,
        context,
        FrameOwner::Command,
        operations,
    )
}

pub fn run_command_group_as(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner: FrameOwner,
    operations: impl IntoIterator<Item = RuleOp>,
) -> Result<DrainResult, DrainError> {
    let mut frames = Vec::new();
    let root = push_root(&mut frames, owner, FrameTrigger::Active);
    let mut queue = operations
        .into_iter()
        .map(|op| {
            let (frame_path, parent_path) = match op {
                RuleOp::Skill(_) => (None, Some(root.clone())),
                RuleOp::Command(_)
                | RuleOp::Publish(_)
                | RuleOp::SkillLifecycle(_)
                | RuleOp::ActionHandSettlement { .. }
                | RuleOp::ImmediateReservePromotion
                | RuleOp::DeathSettlement(_)
                | RuleOp::DeathEventGroupComplete(_)
                | RuleOp::SubscriberGroupComplete
                | RuleOp::TerminalSettlement
                | RuleOp::BeginSkillAction { .. }
                | RuleOp::PaySkillAction { .. }
                | RuleOp::DebitUltimate { .. }
                | RuleOp::PayDelegatedUltimate { .. }
                | RuleOp::PaidSkillStarted(_)
                | RuleOp::BuffFeatureMarker { .. }
                | RuleOp::EffectMarker { .. }
                | RuleOp::CopyPreview { .. }
                | RuleOp::SceneChange { .. }
                | RuleOp::BuffActTrigger(_)
                | RuleOp::BuffActInfoMarker(_)
                | RuleOp::MarkBuffActFired { .. }
                | RuleOp::ModifyActiveSkillTargets { .. }
                | RuleOp::ExpandActiveSkillTargets { .. }
                | RuleOp::FreezeActiveSkillRates
                | RuleOp::ApplyOpeningMight { .. }
                | RuleOp::NuoDiKaHit(_) => (Some(root.clone()), None),
            };
            QueuedOp {
                op,
                trigger: SkillOpTrigger::Active,
                skill_execution: None,
                frame_path,
                parent_path,
                frame_group: None,
                independent_parent_group: None,
                frame_owner: None,
                subscriber: None,
                caster_frame: None,
            }
        })
        .collect::<VecDeque<_>>();
    drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_owned_command_group(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    operations: impl IntoIterator<Item = (FrameOwner, RuleOp)>,
) -> Result<DrainResult, DrainError> {
    run_owned_command_group_as(
        managers,
        pool,
        catalog,
        determinism,
        context,
        FrameOwner::Command,
        operations,
    )
    .map(|(result, _)| result)
}

pub(super) fn run_owned_command_group_as(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner: FrameOwner,
    operations: impl IntoIterator<Item = (FrameOwner, RuleOp)>,
) -> Result<(DrainResult, FramePath), DrainError> {
    let mut frames = Vec::new();
    let root = push_root(&mut frames, owner, FrameTrigger::Active);
    let mut queue = operations
        .into_iter()
        .map(|(owner, op)| {
            let path = push_child(&mut frames, &root, owner, FrameTrigger::Active);
            QueuedOp {
                op,
                trigger: SkillOpTrigger::Active,
                skill_execution: None,
                frame_path: Some(path),
                parent_path: None,
                frame_group: None,
                independent_parent_group: None,
                frame_owner: None,
                subscriber: None,
                caster_frame: None,
            }
        })
        .collect::<VecDeque<_>>();
    drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
    .map(|result| (result, root))
}

pub fn run_setup_schedule(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    for &(stage, priority) in schedule {
        let stage_result = run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            stage,
            priority,
        )?;
        result.outcomes.extend(stage_result.outcomes);
        result.events.extend(stage_result.events);
        result.frames.extend(stage_result.frames);
    }
    Ok(result)
}

pub fn run_setup_schedule_for_owners_in_round_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_setup_schedule_with_container(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        schedule,
        Some(owner_uids),
        SetupFrameContainer::RoundPhase,
        DefenderCardCleanupOwner::ScheduledRoundPhase,
    )
}

pub fn run_setup_schedule_for_owners_in_round_phase_with_death_cleanup(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_setup_schedule_with_container(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        schedule,
        Some(owner_uids),
        SetupFrameContainer::RoundPhase,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_setup_schedule_for_owners_in_opening_round_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_setup_schedule_with_container(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        schedule,
        Some(owner_uids),
        SetupFrameContainer::OpeningRoundPhase,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_skill_setup_schedule_in_opening_round_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: Option<&[i64]>,
) -> Result<DrainResult, DrainError> {
    run_skill_setup_schedule_with_container(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        schedule,
        owner_uids,
        SetupFrameContainer::OpeningRoundPhase,
    )
}

pub fn run_opening_settlement_skills_in_owner_order(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    const SCHEDULE: &[(SetupStage, i32)] =
        &[(SetupStage::RoundStart, 1), (SetupStage::BuffGate, 0)];

    let mut result = DrainResult::default();
    for owner_uid in owner_uids {
        let owner_result = run_skill_setup_schedule_with_container(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SCHEDULE,
            Some(std::slice::from_ref(owner_uid)),
            SetupFrameContainer::OpeningRoundPhase,
        )?;
        result.outcomes.extend(owner_result.outcomes);
        result.events.extend(owner_result.events);
        result.frames.extend(owner_result.frames);
    }

    let remaining = run_skill_setup_stage_filtered(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        crate::engine::runtime::drain::entry::setup::SetupSelection {
            stage: SetupStage::RoundStart,
            priority: 1,
            owner_uids: None,
            excluded_owner_uids: owner_uids,
        },
        false,
        SetupFrameContainer::OpeningRoundPhase,
        DefenderCardCleanupOwner::DeathAction,
    )?;
    result.outcomes.extend(remaining.outcomes);
    result.events.extend(remaining.events);
    result.frames.extend(remaining.frames);
    Ok(result)
}

pub fn run_buff_act_setup_schedule_in_opening_round_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: Option<&[i64]>,
) -> Result<DrainResult, DrainError> {
    run_buff_act_setup_schedule(
        managers,
        pool,
        catalog,
        determinism,
        context,
        schedule,
        owner_uids,
    )
}

pub fn run_setup_schedule_in_owner_order_round_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    for &(stage, priority) in schedule {
        for owner_uid in owner_uids {
            let owner_result = run_setup_schedule_with_container(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                &[(stage, priority)],
                Some(std::slice::from_ref(owner_uid)),
                SetupFrameContainer::RoundPhase,
                DefenderCardCleanupOwner::ScheduledRoundPhase,
            )?;
            result.outcomes.extend(owner_result.outcomes);
            result.events.extend(owner_result.events);
            result.frames.extend(owner_result.frames);
        }
    }
    Ok(result)
}

pub fn run_opening_sync_setup_in_owner_order(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
    exclude_parent_late: bool,
) -> Result<DrainResult, DrainError> {
    run_sync_setup_in_owner_order(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        owner_uids,
        &[(SetupStage::BuffSync, 0), (SetupStage::RoundStartLate, 0)],
        if exclude_parent_late {
            SetupSkillFilter::ExcludeParent
        } else {
            SetupSkillFilter::All
        },
        true,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_opening_parent_late_setup(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_sync_setup_in_owner_order(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        owner_uids,
        &[(SetupStage::RoundStartLate, 0)],
        SetupSkillFilter::ParentOnly,
        false,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_round_sync_setup_in_owner_order(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_sync_setup_in_owner_order(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        owner_uids,
        &[(SetupStage::BuffSync, 0), (SetupStage::RoundStartLate, 0)],
        SetupSkillFilter::All,
        true,
        SetupFrameContainer::RoundPhase,
        DefenderCardCleanupOwner::ScheduledRoundPhase,
    )
}

fn run_sync_setup_in_owner_order(
    battle: BattleAccess<'_>,
    owner_uids: &[i64],
    schedule: &[(SetupStage, i32)],
    late_skill_filter: SetupSkillFilter<'_>,
    include_late_buff_acts: bool,
    frame_container: SetupFrameContainer,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result = DrainResult::default();
    for owner_uid in owner_uids {
        for &(stage, priority) in schedule {
            let skill_filter = if stage == SetupStage::RoundStartLate {
                late_skill_filter
            } else {
                SetupSkillFilter::All
            };
            let owner_result = run_skill_then_buff_act_setup_stage_filtered(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                crate::engine::runtime::drain::entry::setup::SetupSelection {
                    stage,
                    priority,
                    owner_uids: Some(std::slice::from_ref(owner_uid)),
                    excluded_owner_uids: &[],
                },
                false,
                skill_filter,
                stage != SetupStage::RoundStartLate || include_late_buff_acts,
                frame_container,
                cleanup_owner,
            )?;
            result.outcomes.extend(owner_result.outcomes);
            result.events.extend(owner_result.events);
            result.frames.extend(owner_result.frames);
        }
    }

    for &(stage, priority) in schedule {
        let skill_filter = if stage == SetupStage::RoundStartLate {
            late_skill_filter
        } else {
            SetupSkillFilter::All
        };
        let remaining = run_skill_then_buff_act_setup_stage_filtered(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage,
                priority,
                owner_uids: (stage == SetupStage::RoundStartLate).then_some([].as_slice()),
                excluded_owner_uids: owner_uids,
            },
            stage == SetupStage::RoundStartLate,
            skill_filter,
            stage != SetupStage::RoundStartLate || include_late_buff_acts,
            frame_container,
            cleanup_owner,
        )?;
        result.outcomes.extend(remaining.outcomes);
        result.events.extend(remaining.events);
        result.frames.extend(remaining.frames);
    }
    Ok(result)
}

pub fn run_skill_setup_schedule(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
) -> Result<DrainResult, DrainError> {
    run_skill_setup_schedule_with_container(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        schedule,
        None,
        SetupFrameContainer::Standalone,
    )
}

pub(crate) fn run_skill_setup_schedule_for_owners(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_skill_setup_schedule_with_container(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        schedule,
        Some(owner_uids),
        SetupFrameContainer::Standalone,
    )
}

pub(crate) fn run_round_start_event_setup(
    battle: BattleAccess<'_>,
    owner_uids: &[i64],
    event_schedule: &[(SetupStage, i32)],
    version: FightVersion,
) -> Result<DrainResult, DrainError> {
    match version {
        FightVersion::V6 => run_setup_schedule_in_owner_order_round_phase(
            battle.managers,
            battle.pool,
            battle.catalog,
            battle.determinism,
            battle.context,
            event_schedule,
            owner_uids,
        ),
        FightVersion::V7 => run_owner_events_then_transitions(battle, owner_uids),
    }
}

fn run_owner_events_then_transitions(
    battle: BattleAccess<'_>,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    const OWNER_SCHEDULE: &[(SetupStage, i32)] =
        &[(SetupStage::RoundStart, 1), (SetupStage::BuffGate, 0)];
    const TRANSITION_SCHEDULE: &[(SetupStage, i32)] = &[(SetupStage::RoundTransitionStart, 1)];

    let mut result = DrainResult::default();
    for owner_uid in owner_uids {
        let owner_result = run_setup_schedule_with_container(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            OWNER_SCHEDULE,
            Some(std::slice::from_ref(owner_uid)),
            SetupFrameContainer::RoundPhase,
            DefenderCardCleanupOwner::ScheduledRoundPhase,
        )?;
        result.outcomes.extend(owner_result.outcomes);
        result.events.extend(owner_result.events);
        result.frames.extend(owner_result.frames);
    }
    for owner_uid in owner_uids {
        let owner_result = run_setup_schedule_with_container(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            TRANSITION_SCHEDULE,
            Some(std::slice::from_ref(owner_uid)),
            SetupFrameContainer::RoundPhase,
            DefenderCardCleanupOwner::ScheduledRoundPhase,
        )?;
        result.outcomes.extend(owner_result.outcomes);
        result.events.extend(owner_result.events);
        result.frames.extend(owner_result.frames);
    }
    Ok(result)
}

pub fn run_buff_act_setup_schedule_for_owners_in_round_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_buff_act_setup_schedule(
        managers,
        pool,
        catalog,
        determinism,
        context,
        schedule,
        Some(owner_uids),
    )
}

fn run_setup_schedule_with_container(
    battle: BattleAccess<'_>,
    schedule: &[(SetupStage, i32)],
    owner_uids: Option<&[i64]>,
    frame_container: SetupFrameContainer,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result = DrainResult::default();
    for &(stage, priority) in schedule {
        let stage_result = run_skill_then_buff_act_setup_stage_filtered(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage,
                priority,
                owner_uids,
                excluded_owner_uids: &[],
            },
            false,
            SetupSkillFilter::All,
            true,
            frame_container,
            cleanup_owner,
        )?;
        result.outcomes.extend(stage_result.outcomes);
        result.events.extend(stage_result.events);
        result.frames.extend(stage_result.frames);
    }
    Ok(result)
}

fn run_skill_setup_schedule_with_container(
    battle: BattleAccess<'_>,
    schedule: &[(SetupStage, i32)],
    owner_uids: Option<&[i64]>,
    frame_container: SetupFrameContainer,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result = DrainResult::default();
    for &(stage, priority) in schedule {
        let stage_result = run_skill_setup_stage_filtered(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage,
                priority,
                owner_uids,
                excluded_owner_uids: &[],
            },
            false,
            frame_container,
            DefenderCardCleanupOwner::DeathAction,
        )?;
        result.outcomes.extend(stage_result.outcomes);
        result.events.extend(stage_result.events);
        result.frames.extend(stage_result.frames);
    }
    Ok(result)
}

pub(crate) fn run_round_start_buff_setup(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
) -> Result<DrainResult, DrainError> {
    let owners = terminal_owner_scope(pool, managers, None);
    run_buff_act_setup_schedule(
        managers,
        pool,
        catalog,
        determinism,
        context,
        schedule,
        owners.as_deref(),
    )
}

fn run_buff_act_setup_schedule(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    schedule: &[(SetupStage, i32)],
    owner_uids: Option<&[i64]>,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    for &(stage, priority) in schedule {
        let stage_result = run_buff_act_setup_stage_filtered(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage,
                priority,
                owner_uids,
                excluded_owner_uids: &[],
            },
        )?;
        result.outcomes.extend(stage_result.outcomes);
        result.events.extend(stage_result.events);
        result.frames.extend(stage_result.frames);
    }
    Ok(result)
}
