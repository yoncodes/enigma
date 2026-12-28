pub(super) mod before;

use super::*;

#[derive(Clone, Copy)]
pub(super) struct Scope<'a> {
    pub(super) context: TargetContext,
    pub(super) trigger: &'a SkillOpTrigger,
    pub(super) frame_path: &'a FramePath,
    pub(super) event_scope: &'a FramePath,
    pub(super) action_scope: Option<&'a FramePath>,
    pub(super) entry_halo_scope: &'a FramePath,
    pub(super) field_transfer_owner: Option<&'a [usize]>,
    pub(super) field_level_grant: Option<&'a super::super::field_level::Grant>,
    pub(super) current_skill: Option<(i64, i32, Option<i64>)>,
    pub(super) ancestor_reactive_skills: &'a [(i64, i32)],
    pub(super) fanout_output_owner: OutputOwner,
    pub(super) layer_halo_fanout_output_owner: OutputOwner,
    pub(super) entry_halo_fanout: bool,
}

pub(super) fn record(
    access: DrainAccess<'_>,
    scope: Scope<'_>,
    outcome: &RuleOutcome,
    replacement: Option<&BuffReplacementParts>,
    events: &[BattleEvent],
    fanout: Vec<BuffFanoutResult>,
) -> Result<(), DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    let Scope {
        context,
        trigger,
        frame_path,
        event_scope,
        action_scope,
        entry_halo_scope,
        current_skill,
        ancestor_reactive_skills,
        fanout_output_owner,
        layer_halo_fanout_output_owner,
        entry_halo_fanout,
        ..
    } = scope;
    if let RuleOutcome::SkillLifecycle(
        crate::engine::skill::action::SkillLifecycle::ActionCompleted(action),
    ) = outcome
        && action.mode == crate::engine::skill::action::SkillExecutionMode::Active
        && frame_path.len() == 1
        && action.card_index > 0
        && catalog.prepares_action_queue(action.skill_id)
        && managers.card.played().iter().any(|card| {
            card.card_index == action.card_index
                && card.caster_uid == action.source_uid
                && card.skill_id == action.skill_id
        })
    {
        crate::engine::runtime::record::push_frame_cue(
            &mut result.frames,
            frame_path,
            crate::engine::runtime::record::RoundCue::CastStep,
        );
    }
    let (leading_fanout, fanout): (Vec<_>, Vec<_>) = fanout
        .into_iter()
        .partition(|fanout| fanout.precedes_carrier_change());
    let mut adopted_event_rule = false;
    for fanout in leading_fanout {
        let parent = output_frame_path(layer_halo_fanout_output_owner, event_scope);
        let fanout_path = allocate_fanout_frame(
            &mut result.frames,
            &parent,
            &fanout,
            frame_trigger(trigger),
            entry_halo_fanout,
            &mut adopted_event_rule,
        );
        if fanout.allies.iter().all(|ally| ally.replaced.is_empty()) {
            push_change(
                &mut result.frames,
                &fanout_path,
                crate::engine::runtime::change::BattleChange::BuffFanout(Box::new(fanout)),
            );
            continue;
        }
        let mut lead = fanout;
        let allies = std::mem::take(&mut lead.allies);
        for ally in allies {
            let part = |publish_part| {
                let mut part = lead.clone();
                let mut ally = ally.clone();
                ally.part = publish_part;
                part.allies = vec![ally];
                crate::engine::runtime::change::BattleChange::BuffFanout(Box::new(part))
            };
            if ally.replaced.is_empty() {
                push_change(
                    &mut result.frames,
                    &fanout_path,
                    part(crate::engine::manager::buff::BuffPublishPart::Whole),
                );
                continue;
            }
            push_change(
                &mut result.frames,
                &fanout_path,
                part(crate::engine::manager::buff::BuffPublishPart::Lead),
            );
            let removal_events = events
                .iter()
                .filter(|event| {
                    matches!(event, BattleEvent::BuffRemoved(change)
                        if ally.replaced.iter().any(|removed| removed.buff.uid == Some(change.buff_uid)))
                })
                .cloned()
                .collect::<Vec<_>>();
            let removal_reactions = dispatch_event_groups(
                ReactionAccess {
                    pool,
                    managers,
                    catalog,
                    determinism,
                },
                state,
                &[removal_events],
                EventFrame {
                    parent_path: event_scope,
                    reuse_path: &fanout_path,
                    action_path: action_scope.map(Vec::as_slice),
                    entry_halo_scope: Some(entry_halo_scope),
                    current_skill,
                    ancestor_reactive_skills,
                },
                ReactionSelection {
                    execute_unscoped_after_action: context.current_round > 0,
                    publication_phase:
                        crate::engine::event::subscription::PublicationPhase::BeforePublish,
                    owner_uids: None,
                    lane: None,
                },
                None,
                None,
            )?;
            if !removal_reactions.before_publish.is_empty() {
                drain_nested_queue(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    removal_reactions.before_publish.into(),
                    result,
                    state,
                )?;
            }
            push_change(
                &mut result.frames,
                &fanout_path,
                part(crate::engine::manager::buff::BuffPublishPart::Removal),
            );
            push_change(
                &mut result.frames,
                &fanout_path,
                part(crate::engine::manager::buff::BuffPublishPart::Addition),
            );
        }
    }
    match outcome {
        RuleOutcome::Hp(hit) => {
            record_hp_executions(
                DrainAccess {
                    managers: &mut *managers,
                    pool,
                    catalog,
                    determinism: &mut *determinism,
                    result: &mut *result,
                    state: &mut *state,
                },
                scope,
                std::slice::from_ref(hit.as_ref()),
            )?;
        }
        RuleOutcome::HpBatch(hits) => {
            record_hp_executions(
                DrainAccess {
                    managers: &mut *managers,
                    pool,
                    catalog,
                    determinism: &mut *determinism,
                    result: &mut *result,
                    state: &mut *state,
                },
                scope,
                hits,
            )?;
        }
        RuleOutcome::Clue { clues, ex_point } => {
            push_change(
                &mut result.frames,
                frame_path,
                crate::engine::runtime::change::BattleChange::Clue(clues.clone()),
            );
            if let Some(ex_point) = ex_point {
                let target_frame = clue_ex_point_frame(&result.frames, frame_path, ex_point);
                push_change(
                    &mut result.frames,
                    target_frame,
                    crate::engine::runtime::change::BattleChange::ExPoint(*ex_point),
                );
            }
        }
        RuleOutcome::ExPoint(ex_point)
            if matches!(
                ex_point,
                crate::engine::manager::ex_point::ExPointChanges::Value { change, .. }
                    if change.kind == crate::engine::manager::ex_point::ExPointKind::Clue
                        && change.config_effect == 0
                        && change.applied_delta != 0
            ) =>
        {
            let target_frame = clue_ex_point_frame(&result.frames, frame_path, ex_point);
            push_change(
                &mut result.frames,
                target_frame,
                crate::engine::runtime::change::BattleChange::ExPoint(*ex_point),
            );
        }
        _ => {
            for change in outcome.changes() {
                if entry_halo_fanout
                    && matches!(
                        &change,
                        crate::engine::runtime::change::BattleChange::Buff(changes)
                            if changes.change.added.is_none()
                                && changes.change.removed.is_empty()
                                && changes.change.refreshed.is_empty()
                    )
                {
                    continue;
                }
                let change = match (replacement, change) {
                    (Some(parts), crate::engine::runtime::change::BattleChange::Buff(_)) => {
                        crate::engine::runtime::change::BattleChange::Buff(Box::new(
                            parts.addition.clone(),
                        ))
                    }
                    (_, change) => change,
                };
                let charge = match &change {
                    crate::engine::runtime::change::BattleChange::Buff(changes) => {
                        changes.immunity_charge_in_causing_action(managers.catalog())
                    }
                    _ => None,
                };
                let fake_timeline = matches!(
                    &change,
                    crate::engine::runtime::change::BattleChange::Buff(changes)
                        if changes.is_wire_visible()
                            && matches!(
                                changes.decryption_key,
                                Some(crate::engine::manager::buff::DecryptionKeyReceipt::RoundEnd(_))
                            )
                );
                push_change(&mut result.frames, frame_path, change);
                if fake_timeline {
                    crate::engine::runtime::record::push_frame_cue(
                        &mut result.frames,
                        frame_path,
                        crate::engine::runtime::record::RoundCue::FakeTimeline,
                    );
                }
                if let Some(charge) = charge {
                    push_change(
                        &mut result.frames,
                        action_scope.unwrap_or(frame_path),
                        crate::engine::runtime::change::BattleChange::Buff(Box::new(charge)),
                    );
                }
            }
        }
    }
    if let RuleOutcome::Revive(changes) = outcome
        && let Some(buff_frame) = changes.buff_frame
        && !changes.buffs.is_empty()
    {
        let child = push_child(
            &mut result.frames,
            frame_path,
            FrameOwner::BuffAct {
                owner_uid: buff_frame.owner_uid,
                source_uid: buff_frame.source_uid,
                buff_uid: buff_frame.buff_uid,
                buff_id: buff_frame.buff_id,
                key: buff_frame.key,
            },
            frame_trigger(trigger),
        );
        for buff in &changes.buffs {
            push_change(
                &mut result.frames,
                &child,
                crate::engine::runtime::change::BattleChange::Buff(Box::new(buff.clone())),
            );
        }
    }
    record_owned_changes(result, frame_path, trigger, outcome);
    let fanout_parent = output_frame_path(fanout_output_owner, event_scope);
    for fanout in fanout {
        let fanout_path = allocate_fanout_frame(
            &mut result.frames,
            &fanout_parent,
            &fanout,
            frame_trigger(trigger),
            entry_halo_fanout,
            &mut adopted_event_rule,
        );
        push_change(
            &mut result.frames,
            &fanout_path,
            crate::engine::runtime::change::BattleChange::BuffFanout(Box::new(fanout)),
        );
    }

    Ok(())
}

fn record_hp_executions(
    access: DrainAccess<'_>,
    scope: Scope<'_>,
    executions: &[crate::engine::manager::HpExecution],
) -> Result<(), DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    let Scope {
        context,
        trigger,
        frame_path,
        event_scope,
        action_scope,
        entry_halo_scope,
        current_skill,
        ancestor_reactive_skills,
        ..
    } = scope;
    let reaction_parent =
        super::super::reaction_scope::parent_path(&result.frames, frame_path, event_scope, trigger)
            .to_vec();
    for execution in executions {
        for part in execution.parts() {
            for change in crate::engine::runtime::executor::outcome::hp_changes::part(part) {
                push_change(&mut result.frames, frame_path, change);
            }
            let hp_lost = part
                .changes
                .events()
                .into_iter()
                .filter(|event| matches!(event, BattleEvent::HpLost { .. }))
                .collect::<Vec<_>>();
            if !hp_lost.is_empty() {
                drain_after_each_hit(
                    DrainAccess {
                        managers: &mut *managers,
                        pool,
                        catalog,
                        determinism: &mut *determinism,
                        result: &mut *result,
                        state: &mut *state,
                    },
                    EventFrame {
                        parent_path: &reaction_parent,
                        reuse_path: frame_path,
                        action_path: action_scope.map(Vec::as_slice),
                        entry_halo_scope: Some(entry_halo_scope),
                        current_skill,
                        ancestor_reactive_skills,
                    },
                    context,
                    hp_lost,
                )?;
            }
            if let Some(pending) = part.pending_leech
                && let Some(leech) = managers.commit_hit_leech(pending)
            {
                push_change(
                    &mut result.frames,
                    frame_path,
                    crate::engine::runtime::change::BattleChange::Hp(Box::new(leech)),
                );
            }
        }
    }
    Ok(())
}

pub(super) fn drain_after_each_hit(
    access: DrainAccess<'_>,
    frame: EventFrame<'_>,
    context: TargetContext,
    hp_lost: Vec<BattleEvent>,
) -> Result<(), DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    let mut reactions = dispatch_event_groups(
        ReactionAccess {
            pool,
            managers,
            catalog,
            determinism,
        },
        state,
        &[hp_lost],
        frame,
        ReactionSelection {
            execute_unscoped_after_action: context.current_round > 0,
            publication_phase: crate::engine::event::subscription::PublicationPhase::AfterEachHit,
            owner_uids: None,
            lane: None,
        },
        None,
        None,
    )?;
    state.defer_hp_thresholds(
        frame.action_path,
        std::mem::take(&mut reactions.hp_thresholds),
    );
    state.defer_attacked_skills(
        frame.action_path,
        std::mem::take(&mut reactions.attacked_skills),
    );
    state.defer_before_after_hit_observers(
        frame.action_path,
        std::mem::take(&mut reactions.before_after_hit_observers),
    );
    state.defer_after_hit_skills(
        frame.action_path,
        std::mem::take(&mut reactions.after_hit_skills),
    );
    state.defer_after_hit_shell(
        frame.action_path,
        std::mem::take(&mut reactions.after_hit_shell),
    );
    state.defer_after_hit(frame.action_path, std::mem::take(&mut reactions.after_hit));
    let after_action = std::mem::take(&mut reactions.after_action);
    if frame.action_path.is_some() {
        state.defer_after_action(frame.action_path, after_action);
    } else {
        reactions.after_publish.extend(after_action);
    }
    let after_settlement = std::mem::take(&mut reactions.after_settlement);
    let immediate: VecDeque<_> = reactions
        .into_ordered()
        .into_iter()
        .chain(after_settlement)
        .collect();
    if !immediate.is_empty() {
        drain_nested_queue(
            managers,
            pool,
            catalog,
            determinism,
            immediate,
            result,
            state,
        )?;
    }
    Ok(())
}

pub(super) fn record_owned_changes(
    result: &mut DrainResult,
    frame_path: &FramePath,
    trigger: &SkillOpTrigger,
    outcome: &RuleOutcome,
) {
    for (owner, change) in outcome.owned_changes() {
        let nested_owner = match owner {
            crate::engine::skill::behavior::registry::OutputOwner::NestedLifecycleMechanic => {
                Some(FrameOwner::LifecycleMechanic)
            }
            crate::engine::skill::behavior::registry::OutputOwner::InitialSovereignBoost => {
                Some(FrameOwner::InitialSovereignBoost)
            }
            _ => None,
        };
        if let Some(nested_owner) = nested_owner {
            let nested = push_child(
                &mut result.frames,
                frame_path,
                nested_owner,
                frame_trigger(trigger),
            );
            push_change(&mut result.frames, &nested, change);
        } else {
            push_change(
                &mut result.frames,
                &output_frame_path(owner, frame_path),
                change,
            );
        }
    }
}

fn allocate_fanout_frame(
    frames: &mut Vec<SemanticFrame>,
    parent: &[usize],
    fanout: &crate::engine::manager::buff::BuffFanoutResult,
    trigger: FrameTrigger,
    entry_halo_fanout: bool,
    adopted_event_rule: &mut bool,
) -> Vec<usize> {
    let owner = FrameOwner::BuffRule {
        emitter_uid: fanout.emitter_uid,
        carrier_buff_uid: fanout.carrier_buff_uid,
        carrier_buff_id: fanout.carrier_buff_id,
        rule: fanout.rule,
    };
    if entry_halo_fanout
        && !*adopted_event_rule
        && matches!(
            crate::engine::runtime::record::frame_at(frames, parent),
            frame if frame.owner == FrameOwner::EventRule && frame.items.is_empty()
        )
    {
        *adopted_event_rule = true;
        let frame = crate::engine::runtime::record::frame_mut(frames, parent);
        frame.owner = owner;
        frame.trigger = trigger;
        parent.to_vec()
    } else if *adopted_event_rule {
        if parent.len() > 1 {
            push_child(frames, &parent[..parent.len() - 1], owner, trigger)
        } else {
            push_root(frames, owner, trigger)
        }
    } else {
        push_child(frames, parent, owner, trigger)
    }
}

pub(super) struct ReleasedEvents<'a> {
    pub(super) started_after_reactions: Option<ReactionBatch>,
    pub(super) event_groups: &'a [Vec<BattleEvent>],
    pub(super) team_layer_settlements: Vec<BattleEvent>,
    pub(super) released_hit_events: Option<&'a [Vec<BattleEvent>]>,
    pub(super) terminal_owner_uids: Option<&'a [i64]>,
    pub(super) death_groups: Option<&'a [DeathEventGroup]>,
    pub(super) was_skill_action_started: bool,
}

pub(super) fn dispatch_after(
    access: DrainAccess<'_>,
    scope: Scope<'_>,
    events: ReleasedEvents<'_>,
) -> Result<ReactionBatch, DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    let Scope {
        context,
        trigger,
        frame_path,
        event_scope,
        action_scope,
        entry_halo_scope,
        current_skill,
        ancestor_reactive_skills,
        field_transfer_owner,
        field_level_grant,
        ..
    } = scope;
    let ReleasedEvents {
        started_after_reactions,
        event_groups,
        team_layer_settlements,
        released_hit_events,
        terminal_owner_uids,
        death_groups,
        was_skill_action_started,
    } = events;
    // AfterPublish reactions are partitioned by their declared release
    // lane; after-hit and after-action work stays action-scoped in state.
    let mut reactions = if team_layer_settlements.is_empty() {
        ReactionBatch::default()
    } else {
        super::team_buff_layers::reactions(
            DrainAccess {
                managers: &mut *managers,
                pool,
                catalog,
                determinism: &mut *determinism,
                result: &mut *result,
                state: &mut *state,
            },
            scope,
            team_layer_settlements,
            terminal_owner_uids,
        )?
    };
    let reaction_parent =
        super::super::reaction_scope::parent_path(&result.frames, frame_path, event_scope, trigger);
    reactions.append(if was_skill_action_started {
        started_after_reactions.unwrap_or_default()
    } else {
        dispatch_event_groups(
            ReactionAccess {
                pool,
                managers,
                catalog,
                determinism,
            },
            state,
            event_groups,
            EventFrame {
                parent_path: reaction_parent,
                reuse_path: frame_path,
                action_path: action_scope.map(Vec::as_slice),
                entry_halo_scope: Some(entry_halo_scope),
                current_skill,
                ancestor_reactive_skills,
            },
            ReactionSelection {
                execute_unscoped_after_action: context.current_round > 0,
                publication_phase:
                    crate::engine::event::subscription::PublicationPhase::AfterPublish,
                owner_uids: terminal_owner_uids,
                lane: None,
            },
            death_groups,
            field_transfer_owner,
        )?
    });
    super::super::field_level::bind_reactions(
        field_level_grant,
        action_scope.map(Vec::as_slice),
        &mut reactions,
    );
    super::super::overflow_frame::defer_hit_storage(
        frame_path,
        action_scope.map(Vec::as_slice),
        trigger,
        &mut reactions,
    );
    state.defer_hp_thresholds(
        action_scope.map(Vec::as_slice),
        std::mem::take(&mut reactions.hp_thresholds),
    );
    state.defer_attacked_skills(
        action_scope.map(Vec::as_slice),
        std::mem::take(&mut reactions.attacked_skills),
    );
    state.defer_before_after_hit_observers(
        action_scope.map(Vec::as_slice),
        std::mem::take(&mut reactions.before_after_hit_observers),
    );
    state.defer_after_hit_skills(
        action_scope.map(Vec::as_slice),
        std::mem::take(&mut reactions.after_hit_skills),
    );
    state.defer_after_hit_shell(
        action_scope.map(Vec::as_slice),
        std::mem::take(&mut reactions.after_hit_shell),
    );
    state.defer_after_hit(
        action_scope.map(Vec::as_slice),
        std::mem::take(&mut reactions.after_hit),
    );
    let after_action = std::mem::take(&mut reactions.after_action);
    if action_scope.is_some() {
        state.defer_after_action(action_scope.map(Vec::as_slice), after_action);
    } else {
        reactions.after_publish.extend(after_action);
    }
    if let Some(hit_event_groups) = released_hit_events {
        let mut hit_buff_acts = dispatch_event_groups(
            ReactionAccess {
                pool,
                managers,
                catalog,
                determinism,
            },
            state,
            hit_event_groups,
            EventFrame {
                parent_path: event_scope,
                reuse_path: frame_path,
                action_path: action_scope.map(Vec::as_slice),
                entry_halo_scope: Some(entry_halo_scope),
                current_skill,
                ancestor_reactive_skills,
            },
            ReactionSelection {
                execute_unscoped_after_action: context.current_round > 0,
                publication_phase:
                    crate::engine::event::subscription::PublicationPhase::AfterPublish,
                owner_uids: terminal_owner_uids,
                lane: Some(ReactionLane::BuffActs),
            },
            None,
            None,
        )?;
        let mut hit_skills = dispatch_event_groups(
            ReactionAccess {
                pool,
                managers,
                catalog,
                determinism,
            },
            state,
            hit_event_groups,
            EventFrame {
                parent_path: event_scope,
                reuse_path: frame_path,
                action_path: action_scope.map(Vec::as_slice),
                entry_halo_scope: Some(entry_halo_scope),
                current_skill,
                ancestor_reactive_skills,
            },
            ReactionSelection {
                execute_unscoped_after_action: context.current_round > 0,
                publication_phase:
                    crate::engine::event::subscription::PublicationPhase::AfterPublish,
                owner_uids: terminal_owner_uids,
                lane: Some(ReactionLane::Skills),
            },
            None,
            None,
        )?;
        hit_buff_acts
            .attacked_skills
            .append(&mut hit_skills.attacked_skills);
        state.defer_attacked_skills(
            action_scope.map(Vec::as_slice),
            std::mem::take(&mut hit_buff_acts.attacked_skills),
        );
        hit_buff_acts
            .hp_thresholds
            .append(&mut hit_skills.hp_thresholds);
        state.defer_hp_thresholds(
            action_scope.map(Vec::as_slice),
            std::mem::take(&mut hit_buff_acts.hp_thresholds),
        );
        hit_buff_acts
            .before_after_hit_observers
            .append(&mut hit_skills.before_after_hit_observers);
        state.defer_before_after_hit_observers(
            action_scope.map(Vec::as_slice),
            std::mem::take(&mut hit_buff_acts.before_after_hit_observers),
        );
        hit_buff_acts
            .after_hit_skills
            .append(&mut hit_skills.after_hit_skills);
        state.defer_after_hit_skills(
            action_scope.map(Vec::as_slice),
            std::mem::take(&mut hit_buff_acts.after_hit_skills),
        );
        hit_buff_acts
            .after_hit_shell
            .append(&mut hit_skills.after_hit_shell);
        state.defer_after_hit_shell(
            action_scope.map(Vec::as_slice),
            std::mem::take(&mut hit_buff_acts.after_hit_shell),
        );
        state.defer_after_hit(
            action_scope.map(Vec::as_slice),
            std::mem::take(&mut hit_skills.after_hit),
        );
        let hit_after_action = std::mem::take(&mut hit_buff_acts.after_action);
        if action_scope.is_some() {
            state.defer_after_action(action_scope.map(Vec::as_slice), hit_after_action);
        } else {
            hit_buff_acts.after_publish.extend(hit_after_action);
        }
        let shared_hit_skills = std::mem::take(&mut hit_skills.shared_hit_skills);
        state.defer_hit_skills(action_scope.map(Vec::as_slice), shared_hit_skills);
        let hit_settlements = std::mem::take(&mut hit_skills.after_settlement);
        state.defer_hit_passive_skills(action_scope.map(Vec::as_slice), hit_skills.into_ordered());
        drain_nested_queue(
            managers,
            pool,
            catalog,
            determinism,
            hit_buff_acts
                .into_ordered()
                .into_iter()
                .chain(hit_settlements)
                .collect(),
            result,
            state,
        )?;
    }

    Ok(reactions)
}

fn clue_ex_point_frame<'a>(
    frames: &[SemanticFrame],
    frame_path: &'a [usize],
    ex_point: &crate::engine::manager::ex_point::ExPointChanges,
) -> &'a [usize] {
    if frame_path.len() > 1
        && matches!(
            crate::engine::runtime::record::frame_at(frames, frame_path).owner,
            crate::engine::runtime::record::FrameOwner::Skill { .. }
        )
        && matches!(
            ex_point,
            crate::engine::manager::ex_point::ExPointChanges::Value { change, .. }
                if change.kind == crate::engine::manager::ex_point::ExPointKind::Clue
                    && change.config_effect == 0
                    && change.applied_delta != 0
        )
    {
        &frame_path[..frame_path.len() - 1]
    } else {
        frame_path
    }
}
