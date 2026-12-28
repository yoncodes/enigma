use super::{
    event::{drain_duration_at, drain_group_event_at},
    setup::{run_after_round_start_at, run_card_setup_at, run_setup_stage},
    *,
};
use crate::engine::{
    manager::buff::BuffDurationAdvance,
    skill::buff_act::effect_time::{
        ROUND_START_CARD_REACTION_DURATION, ROUND_START_CARD_SETTLED_DURATION,
    },
};

#[cfg(test)]
pub(crate) fn run(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let (mut result, settled) =
        run_phase(managers, pool, catalog, determinism, context, owner_uids)?;
    let event = BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundStartCard);
    let duration = run_event_durations(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &event,
        settled,
    )?;
    result.outcomes.extend(duration.outcomes);
    result.events.extend(duration.events);
    result.frames.extend(duration.frames);
    Ok(result)
}

pub(crate) fn run_phase(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<(DrainResult, Option<BuffDurationAdvance>), DrainError> {
    let event = BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundStartCard);
    let mut reaction = duration_snapshot(managers, owner_uids, ROUND_START_CARD_REACTION_DURATION);
    let settled = duration_snapshot(managers, owner_uids, ROUND_START_CARD_SETTLED_DURATION);
    let mut result = DrainResult::default();
    let buff_root = push_root(
        &mut result.frames,
        FrameOwner::Command,
        FrameTrigger::Active,
    );
    let mut result = drain_group_event_at(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &event,
        &[ReactionLane::BuffActs],
        Some(owner_uids),
        result,
        &buff_root,
        DefenderCardCleanupOwner::DeathAction,
    )?;
    let skill_root = push_root(
        &mut result.frames,
        FrameOwner::Command,
        FrameTrigger::Active,
    );
    let mut result = drain_group_event_at(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &event,
        &[ReactionLane::Skills],
        Some(owner_uids),
        result,
        &skill_root,
        DefenderCardCleanupOwner::DeathAction,
    )?;
    if let Some(advance) = reaction.take() {
        let next = drain_duration_at(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            &event,
            advance,
            skill_root.clone(),
            std::mem::take(&mut result.frames),
        )?;
        result.outcomes.extend(next.outcomes);
        result.events.extend(next.events);
        result.frames = next.frames;
    }
    result = run_after_round_start_at(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        result,
        &skill_root,
    )?;
    result.events.insert(0, event);
    Ok((result, settled))
}

pub(crate) fn run_card_setup_with_settled_duration(
    battle: BattleAccess<'_>,
    settled: Option<BuffDurationAdvance>,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let Some(advance) = settled else {
        return run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::CardSetup,
            0,
        );
    };
    let event = BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundStartCard);
    let mut frames = Vec::new();
    let root = push_root(&mut frames, FrameOwner::Command, FrameTrigger::Active);
    let duration = drain_duration_at(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &event,
        advance,
        root.clone(),
        frames,
    )?;
    run_card_setup_at(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        duration,
        &root,
    )
}

pub(crate) fn run_opening_threshold_and_card_skills(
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
    let mut result = run_skill_setup_stage_filtered(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        setup::SetupSelection {
            stage: SetupStage::RoundStart,
            priority: crate::engine::skill::rule::setup_priority::ROUND_START_THRESHOLD,
            owner_uids: None,
            excluded_owner_uids: &[],
        },
        false,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )?;
    let mut shared = run_buff_act_setup_stage_filtered(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        setup::SetupSelection {
            stage: SetupStage::RoundStart,
            priority: crate::engine::skill::rule::setup_priority::ROUND_START_THRESHOLD,
            owner_uids: None,
            excluded_owner_uids: &[],
        },
    )?;
    let event = BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundStartCard);
    let root = if let Some(index) = shared.frames.iter().rposition(|frame| {
        matches!(
            frame.owner,
            FrameOwner::SetupSide(SetupSide::Attacker) | FrameOwner::Command
        )
    }) {
        vec![index]
    } else {
        push_root(
            &mut shared.frames,
            FrameOwner::Command,
            FrameTrigger::Active,
        )
    };
    let event_index = shared.events.len();
    let mut shared = drain_group_event_at(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &event,
        &[ReactionLane::Skills],
        Some(owner_uids),
        shared,
        &root,
        DefenderCardCleanupOwner::DeathAction,
    )?;
    shared.events.insert(event_index, event);
    result.outcomes.extend(shared.outcomes);
    result.events.extend(shared.events);
    result.frames.extend(shared.frames);
    Ok(result)
}

pub(crate) fn opening_duration(
    managers: &BattleManagers,
    owner_uids: &[i64],
) -> Option<BuffDurationAdvance> {
    if owner_uids.is_empty() {
        return None;
    }
    duration_snapshot(managers, owner_uids, ROUND_START_CARD_REACTION_DURATION)
}

fn duration_snapshot(
    managers: &BattleManagers,
    owner_uids: &[i64],
    take_stage: i32,
) -> Option<BuffDurationAdvance> {
    let buff_uids = managers.buff.duration_buff_uids(take_stage, owner_uids);
    if buff_uids.is_empty() {
        return None;
    }
    BuffDurationAdvance::new(take_stage, owner_uids.to_vec(), Some(buff_uids))
}
