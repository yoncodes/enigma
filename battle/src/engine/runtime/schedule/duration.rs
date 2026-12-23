use super::*;

pub(super) fn action_queue_durations(
    managers: &BattleManagers,
    pool: &TargetPool,
    team: i32,
) -> Vec<BuffDurationAdvance> {
    use crate::engine::fight::rules::{ATTACKER_SIDE_UID, DEFENDER_SIDE_UID};

    let live = pool.runtime_view(managers);
    let (members, side) = match team {
        1 => (&live.attacker_all, ATTACKER_SIDE_UID),
        2 => (&live.defender_all, DEFENDER_SIDE_UID),
        _ => return Vec::new(),
    };
    let owner_uids = members
        .iter()
        .map(|entity| entity.uid)
        .chain(std::iter::once(side))
        .collect::<Vec<_>>();
    effect_time::duration_stages_for_event(EventKind::ActionQueueCommitted)
        .filter_map(|take_stage| {
            let buff_uids = managers.buff.duration_buff_uids(take_stage, &owner_uids);
            if buff_uids.is_empty() {
                return None;
            }
            BuffDurationAdvance::new(take_stage, owner_uids.clone(), Some(buff_uids))
        })
        .collect()
}

pub(super) fn run_round_start_side_clock(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
    settle_reaction_cycles: bool,
) -> Result<DrainResult, DrainError> {
    const SETUP: &[(SetupStage, i32)] = &[(SetupStage::RoundStart, -1)];
    let (side_owners, entity_owners): (Vec<i64>, Vec<i64>) = owner_uids
        .iter()
        .copied()
        .partition(|&uid| crate::engine::fight::rules::is_side_uid(uid));
    let mut result = DrainResult::default();
    if !side_owners.is_empty() {
        append(
            &mut result,
            drain::run_skill_setup_schedule(
                drain::BattleAccess::new(managers, pool, catalog, determinism, context),
                SETUP,
                Some(&side_owners),
                drain::SetupFrameContainer::Standalone,
            )?,
        );
    }
    if !entity_owners.is_empty() {
        append(
            &mut result,
            drain::run_skill_setup_schedule(
                drain::BattleAccess::new(managers, pool, catalog, determinism, context),
                SETUP,
                Some(&entity_owners),
                drain::SetupFrameContainer::Standalone,
            )?,
        );
    }
    let mut pre_clock = drain::run_buff_act_setup_stage_for_owners(
        drain::BattleAccess::new(managers, pool, catalog, determinism, context),
        SetupStage::RoundStart,
        -2,
        owner_uids,
    )?;
    if settle_reaction_cycles {
        super::promotion::settle_reaction_cycles(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &mut pre_clock,
        )?;
    }
    let timers = duration_snapshot(managers, &[crate::engine::fight::rules::ATTACKER_SIDE_UID]);
    let clock = drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        duration_advance_rule(effect_time::ROUND_START_INITIAL_DURATION, &timers),
    )?;
    if pre_clock.frames.is_empty() {
        append(&mut result, pre_clock);
        append(&mut result, clock);
    } else {
        let mut phase = begin_round_phase(RoundPhase::RoundStartSettlement);
        append_round_phase(&mut phase, pre_clock);
        append_round_phase(&mut phase, clock);
        append(&mut result, phase);
    }
    append(
        &mut result,
        drain::run_buff_act_setup_schedule_for_owners_in_round_phase(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SETUP,
            owner_uids,
        )?,
    );
    Ok(result)
}

pub(super) fn duration_advance_rule(take_stage: i32, snapshot: &[(i64, i64)]) -> Option<RuleOp> {
    (!snapshot.is_empty()).then(|| {
        RuleOp::Command(BattleCommand::BuffBatch(
            snapshot
                .iter()
                .map(|&(owner_uid, buff_uid)| duration_command(take_stage, owner_uid, buff_uid))
                .collect(),
        ))
    })
}

fn duration_command(take_stage: i32, owner_uid: i64, buff_uid: i64) -> BuffCommand {
    BuffCommand::AdvanceDuration(
        BuffDurationAdvance::new(take_stage, vec![owner_uid], Some(vec![buff_uid]))
            .expect("duration effect time is registered"),
    )
}

pub(super) fn run_round_start_duration(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    snapshot: &[(i64, i64)],
) -> Result<DrainResult, DrainError> {
    let Some(ops) = expiry_ops(managers, snapshot) else {
        return drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            duration_advance_rule(effect_time::ROUND_START_DURATION, snapshot),
        );
    };
    drain::run_command_group(managers, pool, catalog, determinism, context, ops)
}

fn expiry_ops(managers: &BattleManagers, snapshot: &[(i64, i64)]) -> Option<Vec<RuleOp>> {
    let take_stage = effect_time::ROUND_START_DURATION;
    let settlements = managers.buff.settling_expiries(take_stage);
    if !snapshot.iter().any(|timer| settlements.contains(timer)) {
        return None;
    }
    let mut ops = Vec::new();
    for timers in snapshot.chunk_by(|a, b| settlements.contains(a) == settlements.contains(b)) {
        if settlements.contains(&timers[0]) {
            ops.extend(timers.iter().map(|&(owner, uid)| {
                RuleOp::Command(BattleCommand::Buff(duration_command(
                    take_stage, owner, uid,
                )))
            }));
        } else {
            ops.extend(duration_advance_rule(take_stage, timers));
        }
    }
    Some(ops)
}

pub(super) fn run_round_start_durations(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    snapshot: &[(i64, i64)],
) -> Result<DrainResult, DrainError> {
    let Some(ops) = expiry_ops(managers, snapshot) else {
        let stages = effect_time::ROUND_START_DURATION_STAGES
            .into_iter()
            .filter_map(|stage| duration_advance_rule(stage, snapshot));
        return drain::run(managers, pool, catalog, determinism, context, stages);
    };
    let mut result = drain::run_command_group(managers, pool, catalog, determinism, context, ops)?;
    append(
        &mut result,
        drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            duration_advance_rule(effect_time::ROUND_START_AFTER_REACTION_DURATION, snapshot),
        )?,
    );
    Ok(result)
}

pub(super) fn duration_snapshot(managers: &BattleManagers, owner_uids: &[i64]) -> Vec<(i64, i64)> {
    owner_uids
        .iter()
        .flat_map(|owner_uid| {
            let mut buff_uids = managers
                .buff
                .active_for(*owner_uid)
                .filter_map(|buff| buff.uid)
                .collect::<Vec<_>>();
            buff_uids.sort_unstable();
            buff_uids
                .into_iter()
                .map(|buff_uid| (*owner_uid, buff_uid))
                .collect::<Vec<_>>()
        })
        .collect()
}

pub(super) fn granted_timers(
    managers: &BattleManagers,
    owner_uids: &[i64],
    before: &[(i64, i64)],
) -> Vec<(i64, i64)> {
    duration_snapshot(managers, owner_uids)
        .into_iter()
        .filter(|timer| !before.contains(timer))
        .collect()
}

pub(super) fn timer_grants(result: &DrainResult) -> impl Iterator<Item = (i64, i64)> + '_ {
    result.events.iter().filter_map(|event| match event {
        BattleEvent::BuffAdded(grant) => Some((grant.target_uid, grant.buff_uid)),
        _ => None,
    })
}

pub(super) fn settlement_timers(
    managers: &BattleManagers,
    owner_uids: &[i64],
    original: &[(i64, i64)],
    grants: &[(i64, i64)],
) -> Vec<(i64, i64)> {
    if grants.is_empty() {
        return original.to_vec();
    }
    duration_snapshot(managers, owner_uids)
        .into_iter()
        .filter(|timer| original.contains(timer) || grants.contains(timer))
        .collect()
}

pub(super) fn run_owned_duration_advances(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    take_stage: i32,
    targets: Vec<crate::engine::manager::buff::BuffDurationTarget>,
) -> Result<DrainResult, DrainError> {
    drain::run_owned_command_group(
        managers,
        pool,
        catalog,
        determinism,
        context,
        owned_duration_ops(take_stage, targets),
    )
}

pub(super) fn owned_duration_ops(
    take_stage: i32,
    targets: Vec<crate::engine::manager::buff::BuffDurationTarget>,
) -> impl Iterator<Item = (FrameOwner, RuleOp)> {
    targets.into_iter().map(move |target| {
        let owner = FrameOwner::BuffDuration {
            owner_uid: target.owner_uid,
            buff_uid: target.buff_uid,
            take_stage,
        };
        let advance = duration_command(take_stage, target.owner_uid, target.buff_uid);
        (owner, RuleOp::Command(BattleCommand::Buff(advance)))
    })
}
