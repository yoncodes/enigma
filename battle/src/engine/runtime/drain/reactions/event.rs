use super::*;

pub(in crate::engine::runtime::drain) struct ReactionAccess<'a> {
    pub pool: &'a TargetPool,
    pub managers: &'a BattleManagers,
    pub catalog: &'a SkillEffectCatalog,
    pub determinism: &'a mut RoundDeterminism,
}

#[derive(Clone, Copy)]
pub(in crate::engine::runtime::drain) struct EventFrame<'a> {
    pub parent_path: &'a [usize],
    pub reuse_path: &'a [usize],
    pub action_path: Option<&'a [usize]>,
    pub entry_halo_scope: Option<&'a [usize]>,
    pub current_skill: Option<(i64, i32, Option<i64>)>,
    pub ancestor_reactive_skills: &'a [(i64, i32)],
}

#[derive(Clone, Copy)]
pub(in crate::engine::runtime::drain) struct ReactionSelection<'a> {
    pub include_attack_consumption: bool,
    pub execute_unscoped_after_action: bool,
    pub publication_phase: crate::engine::event::subscription::PublicationPhase,
    pub owner_uids: Option<&'a [i64]>,
    pub lane: Option<ReactionLane>,
}

const ULTIMATE_AVAILABILITY_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "UltimateAvailability"),
};

pub(super) fn queued_entity_entry_followups(
    managers: &BattleManagers,
    pool: &TargetPool,
    event: &BattleEvent,
    entry_scope: Option<&[usize]>,
    parent_path: Option<&[usize]>,
) -> Result<Vec<QueuedOp>, DrainError> {
    use crate::engine::event::payload::EntityEntry;

    let BattleEvent::EntityEntered { target_uid, entry } = event else {
        return Ok(Vec::new());
    };
    let (frame_path, parent_path) = match entry_scope {
        Some(entry_scope) => (Some(entry_scope), None),
        None => (None, parent_path),
    };
    let halo = BattleCommand::Buff(BuffCommand::FanoutEntryHalos(BuffEntryHaloFanout::new(
        vec![*target_uid],
    )));
    let array = (*entry == EntityEntry::Summoned).then_some(BattleCommand::ArrayEntry {
        target_uid: *target_uid,
    });
    let entry_grants = crate::engine::skill::buff_act::add_buff_to_enter::entry_rule_ops(
        managers,
        pool,
        *target_uid,
    )
    .map_err(DrainError::MissingBuffActOp)?;
    Ok([Some(halo), array]
        .into_iter()
        .flatten()
        .map(RuleOp::Command)
        .chain(entry_grants)
        .map(|op| QueuedOp {
            op,
            trigger: SkillOpTrigger::Event(event.clone()),
            skill_execution: None,
            frame_path: frame_path.map(<[usize]>::to_vec),
            parent_path: parent_path.map(<[usize]>::to_vec),
            frame_group: None,
            independent_parent_group: None,
            frame_owner: Some(FrameOwner::EventRule),
            subscriber: None,
            caster_frame: None,
        })
        .collect())
}

fn queued_get_buff_triggers(
    managers: &BattleManagers,
    event: &BattleEvent,
    parent_path: &[usize],
) -> Vec<QueuedOp> {
    let change = match event {
        BattleEvent::BuffAdded(change) => change,
        BattleEvent::BuffChanged(change) if change.after_amount > change.before_amount => change,
        _ => return Vec::new(),
    };
    let target_model = managers.entity.model_id(change.target_uid);
    let current_amount = managers
        .buff
        .buff_id_amount(change.target_uid, change.buff_id);
    managers
        .battle_trigger
        .matching_get_buff_triggers(
            change.target_uid,
            target_model,
            change.buff_id,
            current_amount,
        )
        .into_iter()
        .map(|trigger_id| QueuedOp {
            op: RuleOp::Command(BattleCommand::FireBattleTrigger(
                crate::engine::manager::battle_trigger::FireBattleTriggerCommand { trigger_id },
            )),
            trigger: SkillOpTrigger::Event(event.clone()),
            skill_execution: None,
            frame_path: None,
            parent_path: Some(parent_path.to_vec()),
            frame_group: None,
            independent_parent_group: None,
            frame_owner: Some(FrameOwner::EventRule),
            subscriber: None,
            caster_frame: None,
        })
        .collect()
}

fn queued_invalid_ultimate_removal(
    pool: &TargetPool,
    managers: &BattleManagers,
    event: &BattleEvent,
    reuse_path: &[usize],
) -> Option<QueuedOp> {
    let BattleEvent::ExPointChanged(change) = event else {
        return None;
    };
    let entity = pool
        .attacker_main
        .iter()
        .find(|entity| entity.uid == change.target_uid)?;
    let mechanic = crate::engine::mechanic::card::CardMechanic;
    if managers.hp.current(entity.uid) <= 0
        || mechanic.ultimate_ignores_limit(managers, entity.uid, entity.ex_skill)
    {
        return None;
    }
    let current = managers
        .card
        .hand()
        .iter()
        .find(|card| mechanic.is_dealt_ultimate(managers, card, entity))
        .cloned();
    if mechanic.ultimate_ready(managers, entity) {
        return None;
    }
    Some(QueuedOp {
        op: RuleOp::Command(BattleCommand::Card(CardCommand::SetUltimateAvailability(
            CardSetUltimateAvailability {
                origin: ULTIMATE_AVAILABILITY_ORIGIN,
                card: current?,
                available: false,
            },
        ))),
        trigger: SkillOpTrigger::Event(event.clone()),
        skill_execution: None,
        frame_path: Some(reuse_path.to_vec()),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: Some(FrameOwner::EventRule),
        subscriber: None,
        caster_frame: None,
    })
}

pub(in crate::engine::runtime::drain) fn queued_buff_act_feature_op(
    feature: crate::engine::manager::buff::ActiveBuffFeature,
    op: RuleOp,
    event: &BattleEvent,
    parent_path: &[usize],
) -> Result<QueuedOp, DrainError> {
    let key = required_buff_act_definition(feature.act_id(), &feature.act_type)?.key;
    Ok(QueuedOp {
        op,
        trigger: SkillOpTrigger::Event(event.clone()),
        skill_execution: None,
        frame_path: None,
        parent_path: Some(parent_path.to_vec()),
        frame_group: None,
        independent_parent_group: None,
        frame_owner: Some(FrameOwner::BuffAct {
            owner_uid: feature.owner_uid,
            source_uid: feature.source_uid,
            buff_uid: feature.buff_uid,
            buff_id: feature.buff_id,
            key,
        }),
        subscriber: Some(SubscriberContext::new(feature.owner_uid)),
        caster_frame: None,
    })
}

pub(super) fn route_skill_start_settlement(
    event: &BattleEvent,
    reuse_path: Option<&[usize]>,
    reactions: &mut [QueuedOp],
) -> Option<QueuedOp> {
    let BattleEvent::SkillEffectStarted(started) = event else {
        return None;
    };
    let origin = started.hand_settlement?;
    let reaction = reactions.iter_mut().rev().find(|queued| {
        queued
            .subscriber
            .as_ref()
            .is_some_and(|subscriber| subscriber.owner_uid == started.source_uid)
            && matches!(queued.op, RuleOp::Skill(_))
    });
    let Some(reaction) = reaction else {
        let reuse_path = reuse_path?;
        return Some(QueuedOp {
            op: RuleOp::ActionHandSettlement { origin },
            trigger: SkillOpTrigger::Event(event.clone()),
            skill_execution: None,
            frame_path: Some(reuse_path.to_vec()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        });
    };
    let RuleOp::Skill(invocation) = &mut reaction.op else {
        unreachable!("actor reaction filter only selects skill invocations");
    };
    invocation.action_hand_settlement = Some(origin);
    None
}

pub(in crate::engine::runtime::drain) fn dispatch_event_groups(
    access: ReactionAccess<'_>,

    drain_state: &mut DrainState,
    event_groups: &[Vec<BattleEvent>],
    frame: EventFrame<'_>,

    selection: ReactionSelection<'_>,

    death_groups: Option<&[DeathEventGroup]>,
    field_transfer_owner: Option<&[usize]>,
) -> Result<ReactionBatch, DrainError> {
    let ReactionAccess {
        pool,
        managers,
        catalog,
        determinism,
    } = access;
    let EventFrame {
        parent_path,
        action_path,
        ..
    } = frame;
    let ReactionSelection {
        publication_phase,
        lane,
        ..
    } = selection;
    let mut all_events = event_groups.iter().flatten().cloned().collect::<Vec<_>>();
    drain_state.bind_shared_damage(action_path, &mut all_events);
    let settled_defeating_charges = if selection.include_attack_consumption
        && publication_phase == crate::engine::event::subscription::PublicationPhase::AfterPublish
        && !matches!(lane, Some(ReactionLane::Skills))
    {
        drain_state.defeating_hit_charges.settled_in(&all_events)
    } else {
        Vec::new()
    };
    let batch_id = drain_state.next_event_batch_id();
    drain_state.team_exits.record(batch_id, &all_events);
    let mut state = EventBatchState {
        batch_id,
        field_transfer_owner,
        paid_assist_grants: drain_state.assist_actions.grants(parent_path).to_vec(),
        settled_defeating_charges,
        ..Default::default()
    };
    let mut unscoped_reactions = super::super::state::ActionReactions::default();
    let action_open = action_path.is_some_and(|path| drain_state.action_in_progress(path));
    let action_reactions =
        action_path.map_or(&mut unscoped_reactions, |path| drain_state.reactions(path));
    state.hit_passives_pending = action_open && !action_reactions.hit_passives_released;
    let mut reactions = ReactionBatch::default();
    let mut scheduled_death_completions = Vec::<crate::engine::manager::hp::PendingDeath>::new();
    let mut event_offset = 0;
    for events in event_groups {
        let events = &all_events[event_offset..event_offset + events.len()];
        event_offset += events.len();
        let mut group = dispatch_event_batch_inner(
            ReactionAccess {
                pool,
                managers,
                catalog,
                determinism,
            },
            events,
            &all_events,
            frame,
            selection,
            &mut state,
            action_reactions,
        )?;
        if publication_phase == crate::engine::event::subscription::PublicationPhase::AfterPublish
            && lane.is_none()
            && let Some(death_groups) = death_groups
        {
            for event in events {
                let BattleEvent::EntityDied(event) = event else {
                    continue;
                };
                let Some(completion) = death_groups
                    .iter()
                    .find(|group| {
                        let death = group.death();
                        let transition = death.transition();
                        !scheduled_death_completions.contains(&death)
                            && transition.source_uid == event.source_uid
                            && transition.target_uid == event.target_uid
                    })
                    .copied()
                else {
                    continue;
                };
                scheduled_death_completions.push(completion.death());
                group
                    .after_publish
                    .push(queued_death_event_group_completion(
                        completion,
                        event,
                        action_path.unwrap_or(parent_path),
                    ));
            }
        }
        reactions.append(group);
    }
    reactions.assign_subscriber_death_groups(action_path);
    Ok(reactions)
}

#[cfg(test)]
pub(in crate::engine::runtime::drain) fn dispatch_event_batch(
    access: ReactionAccess<'_>,

    events: &[BattleEvent],
    frame: EventFrame<'_>,

    selection: ReactionSelection<'_>,
) -> Result<ReactionBatch, DrainError> {
    let ReactionAccess {
        pool,
        managers,
        catalog,
        determinism,
    } = access;
    let EventFrame {
        parent_path,
        reuse_path,
        action_path,
        current_skill,
        ancestor_reactive_skills,
        ..
    } = frame;
    let ReactionSelection {
        include_attack_consumption,
        execute_unscoped_after_action,
        publication_phase,
        owner_uids,
        ..
    } = selection;
    let mut events = events.to_vec();
    DrainState::default().bind_shared_damage(None, &mut events);
    let mut reactions = dispatch_event_batch_inner(
        ReactionAccess {
            pool,
            managers,
            catalog,
            determinism,
        },
        &events,
        &events,
        EventFrame {
            parent_path,
            reuse_path,
            action_path,
            entry_halo_scope: None,
            current_skill,
            ancestor_reactive_skills,
        },
        ReactionSelection {
            include_attack_consumption,
            execute_unscoped_after_action,
            publication_phase,
            owner_uids,
            lane: None,
        },
        &mut EventBatchState::default(),
        &mut super::super::state::ActionReactions::default(),
    )?;
    reactions.assign_subscriber_death_groups(action_path);
    Ok(reactions)
}

#[derive(Default)]
struct EventBatchState<'a> {
    batch_id: u64,
    field_transfer_owner: Option<&'a [usize]>,
    paid_assist_grants: Vec<i64>,
    queued_attack_consumption: bool,
    settled_defeating_charges: Vec<i64>,
    hit_passives_pending: bool,
    fired_once_per_batch_target:
        std::collections::HashSet<crate::engine::event::dispatcher::OncePerTargetKey>,
    fired_once_per_event_batch:
        std::collections::HashSet<crate::engine::event::dispatcher::ReactionMultiplicityKey>,
}

fn dispatch_event_batch_inner(
    access: ReactionAccess<'_>,

    events: &[BattleEvent],
    attack_events: &[BattleEvent],
    frame: EventFrame<'_>,

    selection: ReactionSelection<'_>,

    state: &mut EventBatchState<'_>,
    action_reactions: &mut super::super::state::ActionReactions,
) -> Result<ReactionBatch, DrainError> {
    let ReactionAccess {
        pool,
        managers,
        catalog,
        determinism,
    } = access;
    let EventFrame {
        parent_path,
        reuse_path,
        action_path,
        entry_halo_scope,
        current_skill,
        ancestor_reactive_skills,
    } = frame;
    let ReactionSelection {
        include_attack_consumption,
        execute_unscoped_after_action,
        publication_phase,
        owner_uids,
        lane,
    } = selection;
    let scoped_owner_uids = terminal_owner_scope(pool, managers, owner_uids);
    let owner_uids = scoped_owner_uids.as_deref();
    let current_skill_target = current_skill.and_then(|(_, _, target_uid)| target_uid);
    let after_publish =
        publication_phase == crate::engine::event::subscription::PublicationPhase::AfterPublish;
    let runs_buff_acts = !matches!(lane, Some(ReactionLane::Skills));
    let attacked_targets = if include_attack_consumption && after_publish && runs_buff_acts {
        ordered_hit_entities(attack_events, |hit| hit.target_uid)
    } else {
        Vec::new()
    };
    let mut reactions = ReactionBatch::default();
    for event in events {
        if after_publish
            && lane.is_none()
            && owner_uids.is_none_or(|owners| {
                event
                    .target_uid()
                    .is_none_or(|target_uid| owners.contains(&target_uid))
            })
        {
            if let Some(sync) = queued_invalid_ultimate_removal(pool, managers, event, reuse_path) {
                reactions.after_publish.push(sync);
            }
            reactions
                .after_publish
                .extend(queued_get_buff_triggers(managers, event, parent_path));
        }
        if after_publish && !state.queued_attack_consumption && matches!(event, BattleEvent::Hit(_))
        {
            for target_uid in attacked_targets
                .iter()
                .filter(|uid| owner_uids.is_none_or(|owners| owners.contains(uid)))
            {
                let damage_types = attack_events
                    .iter()
                    .filter_map(|event| match event {
                        BattleEvent::Hit(hit) if hit.target_uid == *target_uid => {
                            pool.entity(hit.source_uid).map(|_| {
                                crate::engine::skill::buff_act::emitter_damage_type::source_type(
                                    hit.source_uid,
                                    pool,
                                    managers,
                                )
                            })
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                for (feature, op) in
                    crate::engine::skill::buff_act::be_attacked_consumption_rule_ops(
                        managers,
                        *target_uid,
                        &damage_types,
                        current_skill
                            .is_some_and(|(_, skill_id, _)| catalog.is_big_skill(skill_id)),
                    )
                {
                    if state.settled_defeating_charges.contains(&feature.buff_uid) {
                        continue;
                    }
                    reactions.after_publish.push(queued_buff_act_feature_op(
                        feature,
                        op,
                        event,
                        parent_path,
                    )?);
                }
            }
            state.queued_attack_consumption = true;
        }
        let reentry_skill = current_skill.filter(|_| {
            matches!(
                event.kind(),
                crate::engine::event::kind::EventKind::BuffAdded
                    | crate::engine::event::kind::EventKind::BuffRejected
                    | crate::engine::event::kind::EventKind::AllyAction
            )
        });
        let mut multiplicity = crate::engine::event::dispatcher::DispatchMultiplicity {
            once_per_batch_target: &mut state.fired_once_per_batch_target,
            once_per_action_target: &mut action_reactions.buff_targets,
            once_per_event_batch: &mut state.fired_once_per_event_batch,
            once_per_action: &mut action_reactions.skills,
            event_batch_id: state.batch_id,
            action_path,
            paid_assist_grants: &state.paid_assist_grants,
        };
        let dispatched = dispatch_reactions(
            pool,
            managers,
            catalog,
            determinism,
            ReactionDispatch {
                frame: ReactionFrame {
                    event,
                    parent_path: Some(parent_path),
                    reuse_path: Some(if matches!(event, BattleEvent::FieldTransferred { .. }) {
                        state.field_transfer_owner.unwrap_or(reuse_path)
                    } else {
                        reuse_path
                    }),
                    action_path,
                    reentry_skill,
                    current_skill_target,
                    ancestor_reactive_skills,
                },
                entry_halo_scope,
                lane,
                owner_uids,
                execute_unscoped_after_action,
                publication_phase: Some(publication_phase),
                hit_passives_pending: state.hit_passives_pending,
            },
            Some(&mut multiplicity),
        )?;
        reactions.append(dispatched);
    }
    Ok(reactions)
}

pub(in crate::engine::runtime::drain) fn ordered_hit_entities(
    events: &[BattleEvent],
    select: impl Fn(&crate::engine::event::payload::HitEvent) -> i64,
) -> Vec<i64> {
    let mut entities = Vec::new();
    for event in events {
        let BattleEvent::Hit(hit) = event else {
            continue;
        };
        let uid = select(hit);
        if !entities.contains(&uid) {
            entities.push(uid);
        }
    }
    entities
}
