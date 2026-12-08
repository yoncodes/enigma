use super::{
    event::{drain_duration_at, drain_group_event_at},
    setup::run_after_round_start_at,
    *,
};
use crate::engine::{
    fight::versions::FightVersion,
    manager::buff::BuffDurationAdvance,
    skill::buff_act::effect_time::{
        ROUND_START_CARD_REACTION_DURATION, ROUND_START_CARD_SETTLED_DURATION,
    },
};

pub(crate) fn run(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let event = BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundStartCard);
    let mut reaction = duration_snapshot(managers, owner_uids, ROUND_START_CARD_REACTION_DURATION);
    let settled = duration_snapshot(managers, owner_uids, ROUND_START_CARD_SETTLED_DURATION);
    let mut result = DrainResult::default();
    let root = push_root(
        &mut result.frames,
        FrameOwner::Command,
        FrameTrigger::Active,
    );
    let mut result = drain_group_event_at(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &event,
        &[ReactionLane::BuffActs, ReactionLane::Skills],
        Some(owner_uids),
        result,
        &root,
        DefenderCardCleanupOwner::DeathAction,
    )?;
    if managers.fight_version() == FightVersion::V7 {
        if let Some(advance) = reaction.take() {
            let next = drain_duration_at(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                &event,
                advance,
                root.clone(),
                std::mem::take(&mut result.frames),
            )?;
            result.outcomes.extend(next.outcomes);
            result.events.extend(next.events);
            result.frames = next.frames;
        }
        result = run_after_round_start_at(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            result,
            &root,
        )?;
    }
    result.events.insert(0, event.clone());
    let duration = run_event_durations(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &event,
        reaction.into_iter().chain(settled),
    )?;
    result.outcomes.extend(duration.outcomes);
    result.events.extend(duration.events);
    result.frames.extend(duration.frames);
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
