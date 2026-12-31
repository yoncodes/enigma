use super::*;
use crate::engine::{event::kind::EventKind, manager::buff::BuffDurationAdvance};

pub fn run_event(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    event: BattleEvent,
) -> Result<DrainResult, DrainError> {
    let current_pool = subscriber_view(pool, managers, &event);
    let mut initial = dispatch_reactions(
        &current_pool,
        managers,
        catalog,
        determinism,
        ReactionDispatch {
            execute_unscoped_after_action: context.current_round > 0,
            ..ReactionDispatch::for_event(&event)
        },
        None,
    )?;
    initial.assign_subscriber_death_groups(None);
    let initial = initial.into_ordered();
    run_event_queue(
        managers,
        pool,
        catalog,
        determinism,
        context,
        event,
        initial,
    )
}

pub fn run_group_event(
    battle: BattleAccess<'_>,
    event: BattleEvent,
    lane: ReactionLane,
    owner_uids: Option<&[i64]>,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    run_group_event_lanes(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        event,
        &[lane],
        owner_uids,
    )
}

pub(crate) fn run_round_start_card_duration(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    advances: impl IntoIterator<Item = BuffDurationAdvance>,
) -> Result<DrainResult, DrainError> {
    run_event_durations(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &BattleEvent::Kind(EventKind::RoundStartCard),
        advances,
    )
}

pub(crate) fn run_event_durations(
    battle: BattleAccess<'_>,
    event: &BattleEvent,
    advances: impl IntoIterator<Item = BuffDurationAdvance>,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result = DrainResult::default();
    for advance in advances {
        let mut frames = Vec::new();
        let scope = push_root(
            &mut frames,
            FrameOwner::EventRule,
            FrameTrigger::Event(event.clone()),
        );
        let settled = drain_duration_at(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            event,
            advance,
            scope,
            frames,
        )?;
        result.outcomes.extend(settled.outcomes);
        result.events.extend(settled.events);
        result.frames.extend(settled.frames);
    }
    Ok(result)
}

pub(super) fn drain_duration_at(
    battle: BattleAccess<'_>,
    event: &BattleEvent,
    advance: BuffDurationAdvance,
    scope: FramePath,
    frames: Vec<SemanticFrame>,
) -> Result<DrainResult, DrainError> {
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Buff(
            crate::engine::manager::buff::BuffCommand::AdvanceDuration(advance),
        )),
        trigger: SkillOpTrigger::Event(event.clone()),
        skill_execution: None,
        frame_path: Some(scope),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);
    drain_queue(
        battle,
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_group_event_lanes(
    battle: BattleAccess<'_>,
    event: BattleEvent,
    lanes: &[ReactionLane],
    owner_uids: Option<&[i64]>,
) -> Result<DrainResult, DrainError> {
    run_group_event_lanes_with_cleanup(
        battle,
        event,
        lanes,
        owner_uids,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub(in crate::engine::runtime) fn run_group_event_lanes_with_cleanup(
    battle: BattleAccess<'_>,
    event: BattleEvent,
    lanes: &[ReactionLane],
    owner_uids: Option<&[i64]>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    drain_group_event(battle, event, lanes, owner_uids, cleanup_owner)
}

pub(in crate::engine::runtime) fn run_attacker_round_end_skills(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_group_event_lanes_with_cleanup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        BattleEvent::Kind(EventKind::RoundEnd),
        &[ReactionLane::Skills],
        Some(owner_uids),
        DefenderCardCleanupOwner::ScheduledRoundPhase,
    )
}

fn drain_group_event(
    battle: BattleAccess<'_>,
    event: BattleEvent,
    lanes: &[ReactionLane],
    owner_uids: Option<&[i64]>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    let root = push_root(
        &mut result.frames,
        FrameOwner::Command,
        FrameTrigger::Active,
    );
    let mut result = drain_group_event_at(
        battle,
        &event,
        lanes,
        owner_uids,
        result,
        &root,
        cleanup_owner,
    )?;
    result.events.insert(0, event);
    Ok(result)
}

pub(super) fn drain_group_event_at(
    battle: BattleAccess<'_>,
    event: &BattleEvent,
    lanes: &[ReactionLane],
    owner_uids: Option<&[i64]>,
    mut result: DrainResult,
    root: &FramePath,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    for &lane in lanes {
        if lane == ReactionLane::Skills
            && let Some(owner_uids) = owner_uids
        {
            for owner_uid in owner_uids {
                let scope = push_child(
                    &mut result.frames,
                    root,
                    FrameOwner::EventRule,
                    FrameTrigger::Event(event.clone()),
                );
                let next = drain_group_event_lane(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    event,
                    lane,
                    Some(std::slice::from_ref(owner_uid)),
                    &scope,
                    std::mem::take(&mut result.frames),
                    cleanup_owner,
                )?;
                result.outcomes.extend(next.outcomes);
                result.events.extend(next.events);
                result.frames = next.frames;
            }
            continue;
        }
        let scope = match lane {
            ReactionLane::Skills => push_child(
                &mut result.frames,
                root,
                FrameOwner::EventRule,
                FrameTrigger::Event(event.clone()),
            ),
            ReactionLane::BuffActs | ReactionLane::RoundStart(_) | ReactionLane::Opening(_) => {
                root.clone()
            }
        };
        let next = drain_group_event_lane(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            event,
            lane,
            owner_uids,
            &scope,
            std::mem::take(&mut result.frames),
            cleanup_owner,
        )?;
        result.outcomes.extend(next.outcomes);
        result.events.extend(next.events);
        result.frames = next.frames;
    }
    Ok(result)
}

pub(in crate::engine::runtime) fn run_round_start_loss_split(
    battle: BattleAccess<'_>,
    lane: ReactionLane,
    owner_uids: Option<&[i64]>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<super::super::round_start_loss::SplitRoundStartLoss, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let event = BattleEvent::RoundStart;
    let mut frames = Vec::new();
    let scope = push_root(&mut frames, FrameOwner::Command, FrameTrigger::Active);
    let current_pool = subscriber_view(pool, managers, &event);
    let mut reactions = dispatch_reactions(
        &current_pool,
        managers,
        catalog,
        determinism,
        ReactionDispatch {
            frame: ReactionFrame {
                parent_path: Some(&scope),
                ..ReactionFrame::for_event(&event)
            },
            lane: Some(lane),
            owner_uids,
            execute_unscoped_after_action: context.current_round > 0,
            ..ReactionDispatch::for_event(&event)
        },
        None,
    )?;
    reactions.assign_subscriber_death_groups(None);
    let mut queue = reactions.into_ordered().into();
    let mut split = super::super::round_start_loss::run_split(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        cleanup_owner,
    )?;
    split.losses.events.insert(0, event);
    Ok(split)
}

fn drain_group_event_lane(
    battle: BattleAccess<'_>,
    event: &BattleEvent,
    lane: ReactionLane,
    owner_uids: Option<&[i64]>,
    scope: &FramePath,
    frames: Vec<SemanticFrame>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let current_pool = subscriber_view(pool, managers, event);
    let mut reactions = dispatch_reactions(
        &current_pool,
        managers,
        catalog,
        determinism,
        ReactionDispatch {
            frame: ReactionFrame {
                parent_path: Some(scope),
                ..ReactionFrame::for_event(event)
            },
            lane: Some(lane),
            owner_uids,
            execute_unscoped_after_action: context.current_round > 0,
            ..ReactionDispatch::for_event(event)
        },
        None,
    )?;
    reactions.assign_subscriber_death_groups(None);
    let mut queue = reactions.into_ordered().into();
    if matches!(event, BattleEvent::RoundStart) && lane.batches_round_start_losses() {
        return super::super::round_start_loss::run(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            &mut queue,
            frames,
            cleanup_owner,
        );
    }
    drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        cleanup_owner,
    )
}

pub fn run_grouped_owner_event(
    battle: BattleAccess<'_>,
    event: BattleEvent,
    owner_uids: &[i64],
    lane: ReactionLane,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    run_grouped_owner_event_lanes(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        event,
        owner_uids,
        &[lane],
    )
}

pub fn run_grouped_owner_event_lanes(
    battle: BattleAccess<'_>,
    event: BattleEvent,
    owner_uids: &[i64],
    lanes: &[ReactionLane],
) -> Result<DrainResult, DrainError> {
    run_grouped_owner_event_lanes_with_cleanup(
        battle,
        event,
        owner_uids,
        lanes,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub(in crate::engine::runtime) fn run_grouped_owner_event_lanes_with_cleanup(
    battle: BattleAccess<'_>,
    event: BattleEvent,
    owner_uids: &[i64],
    lanes: &[ReactionLane],
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    let root = push_root(
        &mut result.frames,
        FrameOwner::Command,
        FrameTrigger::Active,
    );
    run_grouped_owner_event_at(
        battle,
        event,
        owner_uids,
        lanes,
        result,
        root,
        cleanup_owner,
    )
}

#[cfg(test)]
pub(in crate::engine::runtime) fn run_settlement_tail(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
    operations: impl IntoIterator<Item = (FrameOwner, RuleOp)>,
) -> Result<DrainResult, DrainError> {
    run_settlement_tail_with_cleanup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        owner_uids,
        operations,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub(in crate::engine::runtime) fn run_settlement_tail_with_cleanup(
    battle: BattleAccess<'_>,
    owner_uids: &[i64],
    operations: impl IntoIterator<Item = (FrameOwner, RuleOp)>,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let (result, root) = super::schedule::run_owned_command_group_as_with_cleanup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        FrameOwner::RoundPhase(RoundPhase::AfterOwnerSettlement),
        operations,
        cleanup_owner,
    )?;
    let result = run_grouped_owner_event_at(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundEndAfterSettlement),
        owner_uids,
        &[ReactionLane::Skills],
        result,
        root.clone(),
        cleanup_owner,
    )?;
    run_grouped_owner_event_at(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundEndAfterOwnerSettlement),
        owner_uids,
        &[ReactionLane::Skills],
        result,
        root,
        cleanup_owner,
    )
}

fn run_grouped_owner_event_at(
    battle: BattleAccess<'_>,
    event: BattleEvent,
    owner_uids: &[i64],
    lanes: &[ReactionLane],
    mut result: DrainResult,
    root: FramePath,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let event_index = result.events.len();
    managers.buff.begin_transaction();
    let result = (|| {
        for &lane in lanes {
            let batch_round_end_buff_act_deaths =
                event.kind() == EventKind::RoundEnd && lane == ReactionLane::BuffActs;
            let mut lane_state = batch_round_end_buff_act_deaths
                .then(|| DrainState::new(context).with_defender_card_cleanup_owner(cleanup_owner));
            let lane_death_group = batch_round_end_buff_act_deaths.then(|| {
                std::rc::Rc::new(std::cell::RefCell::new(SubscriberDeathGroup::default()))
            });
            for owner_uid in owner_uids {
                let scope = match lane {
                    ReactionLane::Skills => push_child(
                        &mut result.frames,
                        &root,
                        FrameOwner::EventRule,
                        FrameTrigger::Event(event.clone()),
                    ),
                    _ => root.clone(),
                };
                let current_pool = subscriber_view(pool, managers, &event);
                let mut reactions = dispatch_reactions(
                    &current_pool,
                    managers,
                    catalog,
                    determinism,
                    ReactionDispatch {
                        frame: ReactionFrame {
                            parent_path: Some(&scope),
                            ..ReactionFrame::for_event(&event)
                        },
                        lane: Some(lane),
                        owner_uids: Some(std::slice::from_ref(owner_uid)),
                        execute_unscoped_after_action: context.current_round > 0,
                        ..ReactionDispatch::for_event(&event)
                    },
                    None,
                )?;
                let mut queue: VecDeque<_> = if let Some(group) = &lane_death_group {
                    let mut ordered = reactions.into_ordered();
                    for operation in &mut ordered {
                        if let Some(subscriber) = &mut operation.subscriber {
                            subscriber.group = Some(group.clone());
                        }
                    }
                    ordered.into()
                } else {
                    reactions.assign_subscriber_death_groups(None);
                    reactions.into_ordered().into()
                };
                if lane == ReactionLane::Skills && event.kind() == EventKind::SmallRoundEnd {
                    for operation in &mut queue {
                        if let Some(subscriber) = &mut operation.subscriber {
                            subscriber.settlement_owner = Some(scope.clone());
                        }
                    }
                }
                let next = if let Some(state) = lane_state.as_mut() {
                    drain_state_queue(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        &mut queue,
                        std::mem::take(&mut result.frames),
                        state,
                    )?
                } else {
                    drain_queue(
                        BattleAccess::new(managers, pool, catalog, determinism, context),
                        &mut queue,
                        std::mem::take(&mut result.frames),
                        cleanup_owner,
                    )?
                };
                result.outcomes.extend(next.outcomes);
                result.events.extend(next.events);
                result.frames = next.frames;
            }
            if let (Some(mut state), Some(group)) = (lane_state, lane_death_group) {
                let deaths = state
                    .take_subscriber_deaths(&group)
                    .into_iter()
                    .filter(|(death, _)| managers.hp.is_current_death(*death))
                    .collect::<Vec<_>>();
                if !deaths.is_empty() {
                    let batch_frame = push_child(
                        &mut result.frames,
                        &root,
                        FrameOwner::EventRule,
                        FrameTrigger::Event(event.clone()),
                    );
                    let mut settlements = VecDeque::new();
                    for (death, parent_path) in &deaths {
                        if let Some(cleanup) = queued_defeated_entity_halo_cleanup(
                            managers,
                            death.transition(),
                            parent_path,
                        ) {
                            settlements.push_back(cleanup);
                        }
                        settlements
                            .push_back(queued_death_event_group_settlement(*death, &batch_frame));
                    }
                    if let Some((death, parent_path)) = deaths.first() {
                        let death = death.transition();
                        settlements.push_back(queued_terminal_settlement(
                            BattleEvent::EntityDied(
                                crate::engine::event::payload::EntityDiedEvent {
                                    source_uid: death.source_uid,
                                    target_uid: death.target_uid,
                                },
                            ),
                            parent_path,
                        ));
                    }
                    let next = drain_state_queue(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        &mut settlements,
                        std::mem::take(&mut result.frames),
                        &mut state,
                    )?;
                    result.outcomes.extend(next.outcomes);
                    result.events.extend(next.events);
                    result.frames = next.frames;
                }
            }
        }
        result.events.insert(event_index, event);
        Ok(result)
    })();
    managers.buff.end_transaction();
    result
}

pub fn run_owner_event(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    event: BattleEvent,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let current_pool = subscriber_view(pool, managers, &event);
    let initial = dispatch_owner_reactions(
        &current_pool,
        managers,
        catalog,
        determinism,
        &event,
        owner_uids,
    )?;
    run_event_queue(
        managers,
        pool,
        catalog,
        determinism,
        context,
        event,
        initial,
    )
}

fn subscriber_view(
    pool: &TargetPool,
    managers: &BattleManagers,
    event: &BattleEvent,
) -> TargetPool {
    match event {
        BattleEvent::EntityDied(death) => {
            pool.runtime_view_including(managers, Some(death.target_uid))
        }
        _ => pool.runtime_view(managers),
    }
}

fn run_event_queue(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    event: BattleEvent,
    initial: Vec<QueuedOp>,
) -> Result<DrainResult, DrainError> {
    let mut queue = initial.into();
    let mut result = drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        Vec::new(),
        DefenderCardCleanupOwner::DeathAction,
    )?;
    result.events.insert(0, event);
    Ok(result)
}
