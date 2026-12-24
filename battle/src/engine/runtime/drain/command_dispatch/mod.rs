use crate::engine::{
    event::kind::EventKind,
    manager::{
        buff::{BuffFanoutResult, BuffReplacementParts},
        eureka::EurekaChanges,
        hp::PendingDeath,
    },
    skill::behavior::registry::OutputOwner,
};

use super::{command_prepare::prepare_command, *};

mod commit;
mod death;
mod defeat_order;
mod delegated_payment;
mod heal_attribution;
mod injury_bank;
mod payment_critical;
mod publication;
mod shared_defeat;
mod shell_claim;
mod team_buff_layers;

pub(super) fn drain_command(
    access: DrainAccess<'_>,
    base_pool: &TargetPool,

    context: TargetContext,
    queue: &mut VecDeque<QueuedOp>,

    buffers: &mut DrainBuffers,
    operation: QueuedOp,
) -> Result<(), DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    let DrainBuffers {
        bus,
        pending_hits,
        reactive_reactions,
    } = buffers;
    let QueuedOp {
        op: mut command,
        trigger,
        skill_execution,
        frame_path,
        parent_path,
        frame_group,
        frame_owner,
        subscriber,
        caster_frame,
        independent_parent_group,
    } = operation;
    if let Some(FrameOwner::BuffAct { owner_uid, key, .. }) = frame_owner
        && crate::engine::skill::buff_act::registry::kind(key.opcode, key.type_name)
            == Some(crate::engine::skill::buff_act::registry::BuffActKind::HeatScaleUseSkill)
        && pool
            .enemies(owner_uid, false)
            .iter()
            .all(|target| managers.hp.current(target.uid) <= 0)
    {
        return Ok(());
    }
    // After-hit observers must execute before the lifecycle operation
    // that closes their boundary, so requeue that closer behind them.
    let releases_after_hit = matches!(
        &command,
        RuleOp::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::PhaseCompleted(event)
        ) if event.phase == crate::engine::skill::action::SkillPhase::AfterHit
    ) || matches!(
        &command,
        RuleOp::SkillLifecycle(crate::engine::skill::action::SkillLifecycle::ActionCompleted(_))
    );
    let action_scope = frame_path
        .as_deref()
        .and_then(|path| active_skill_scope_path(&result.frames, path));
    if releases_after_hit && let Some(observers) = state.take_after_hit(action_scope.as_ref()) {
        queue.push_front(QueuedOp {
            op: command,
            trigger,
            skill_execution,
            frame_path,
            parent_path,
            frame_group,
            independent_parent_group,
            frame_owner,
            subscriber,
            caster_frame,
        });
        prepend(queue, observers);
        return Ok(());
    }
    let completes_action = matches!(
        &command,
        RuleOp::SkillLifecycle(crate::engine::skill::action::SkillLifecycle::ActionCompleted(_))
    );
    let deferred_followup_owner = matches!(
        &command,
        RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::ThresholdSkill(_))
    )
    .then(|| frame_owner.clone())
    .flatten();
    let summon_followups = super::summon_entry::followup_scope(&command, parent_path.as_deref());
    let frame_path = if deferred_followup_owner.is_some() {
        frame_path.or(parent_path).unwrap_or_else(|| {
            push_root(
                &mut result.frames,
                FrameOwner::Command,
                frame_trigger(&trigger),
            )
        })
    } else {
        let parent = super::overflow_frame::storage_scope(
            &result.frames,
            parent_path.as_deref(),
            &trigger,
            &command,
        )
        .or(parent_path.as_deref());
        ensure_frame(
            &mut result.frames,
            frame_path,
            parent,
            frame_owner.unwrap_or(FrameOwner::Command),
            &trigger,
        )
    };
    if deferred_followup_owner.is_none()
        && let Some(group) = &frame_group
    {
        *group.borrow_mut() = Some(frame_path.clone());
    }
    if let RuleOp::SkillLifecycle(crate::engine::skill::action::SkillLifecycle::PhaseCompleted(
        event,
    )) = &mut command
        && let Some(execution) = queue.iter().find_map(|queued| {
            (matches!(queued.trigger, SkillOpTrigger::Active)
                && queued.frame_path.as_ref() == Some(&frame_path))
            .then_some(queued.skill_execution.as_ref())
            .flatten()
        })
    {
        execution.sync_lifecycle_event(event);
    }
    if let RuleOp::SkillLifecycle(lifecycle) = &mut command
        && let Some(action_path) = active_skill_scope_path(&result.frames, &frame_path)
    {
        use crate::engine::skill::action::SkillLifecycle;

        if let SkillLifecycle::ActionCompleted(event) = lifecycle {
            event.direct_criticals = state.take_direct_criticals(&frame_path);
            event.status_applications = state
                .status_grants
                .take(&frame_path)
                .map(std::sync::Arc::new);
        }
        let counts = match lifecycle {
            SkillLifecycle::PhaseCompleted(event) => Some((
                event.source_uid,
                &mut event.teammate_injury_count,
                &mut event.teammate_injury_count_not_reset,
            )),
            SkillLifecycle::ActionCompleted(event) => Some((
                event.source_uid,
                &mut event.teammate_injury_count,
                &mut event.teammate_injury_count_not_reset,
            )),
            _ => None,
        };
        if let Some((source_uid, current, retained)) = counts
            && let Some(count) = state.action_injury_count(&action_path, source_uid, pool)
        {
            *current = count;
            *retained = count;
        }
    }
    let paying_attack = payment_critical::payer(&command, catalog);
    let direct_attack_batch = defeat_order::is_direct_attack_batch(&command);
    let delegated_payment = delegated_payment::Payment::from_op(&command);
    let converted_buff = matches!(
        command,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantConverted(_)))
    );
    let commit::Committed {
        mut outcome,
        followups,
        claimed_counters,
        entry_halo_fanout,
        recording,
    } = commit::apply(
        DrainAccess {
            managers: &mut *managers,
            pool,
            catalog,
            determinism: &mut *determinism,
            result: &mut *result,
            state: &mut *state,
        },
        commit::Scope {
            base_pool,
            frame_path: &frame_path,
            action_scope: action_scope.as_ref(),
            trigger: &trigger,
        },
        queue,
        bus,
        command,
    )?;
    shell_claim::follow_receipt(&outcome, &result.frames, &frame_path, state, queue);
    if let Some(payment) = delegated_payment {
        payment.settle(&outcome, queue, &frame_path, &trigger, subscriber.as_ref())?;
    }
    let event_scope = event_scope_path(&result.frames, &frame_path);
    let entry_halo_scope = summon_followups
        .unwrap_or_else(|| entity_entry_halo_scope_path(&result.frames, &frame_path));
    let fanout = match &outcome {
        RuleOutcome::Buff(changes) => changes.fanout.clone(),
        _ => Vec::new(),
    };
    let current_skill = match owner_at_path(&result.frames, &frame_path) {
        FrameOwner::Skill {
            source_uid,
            skill_id,
            target_uid,
            ..
        }
        | FrameOwner::ConduitSkill {
            source_uid,
            skill_id,
            target_uid,
            ..
        } => Some((*source_uid, *skill_id, *target_uid)),
        _ => None,
    };
    let fanout_output_owner = if entry_halo_fanout || current_skill.is_none() {
        crate::engine::skill::behavior::registry::OutputOwner::Skill
    } else {
        crate::engine::skill::behavior::registry::OutputOwner::CausingEvent.resolve(
            match trigger {
                SkillOpTrigger::Event(ref event) => Some(event.kind()),
                _ => None,
            },
            false,
        )
    };
    let layer_halo_fanout_output_owner = if !entry_halo_fanout
        && current_skill.is_some()
        && matches!(trigger, SkillOpTrigger::Setup { .. })
        && event_scope == frame_path
    {
        crate::engine::skill::behavior::registry::OutputOwner::Parent
    } else {
        fanout_output_owner
    };

    // Managers publish semantic events through the bus. Reactions are
    // derived from these committed events, never fired by packet code.
    let mut events = std::iter::from_fn(|| bus.pop()).collect::<Vec<_>>();
    super::summon_entry::hold(queue, &frame_path, &outcome, &mut events);
    let defeating_hit_charges = if matches!(outcome, RuleOutcome::HpBatch(_)) {
        super::defeating_hit::charges(managers, &events, &event_scope)?
    } else {
        VecDeque::new()
    };
    state.defeats.hold_redefeat_events(&mut events);
    state.assist_actions.record_grants(&frame_path, &events);
    let team_layer_settlements = managers.buff.settle_team_buff_layers(&events, catalog);
    bank_ally_crit_progress(managers, pool, catalog, &mut events);
    let mut event_groups = match &outcome {
        RuleOutcome::HpBatch(batch) => grouped_hp_events(
            &events,
            batch
                .iter()
                .flat_map(|execution| match recording {
                    commit::OutcomeRecording::Deferred => execution.event_groups(),
                    commit::OutcomeRecording::InlineInjuryBank => {
                        execution.post_injury_bank_event_groups()
                    }
                })
                .collect(),
        ),
        _ => vec![events.clone()],
    };
    heal_attribution::attach(
        &mut events,
        &mut event_groups,
        current_skill.map(|(_, id, _)| id),
        &trigger,
    );
    if matches!(trigger, SkillOpTrigger::Active)
        && let Some(queued) = queue.iter_mut().find(|queued| {
            matches!(queued.trigger, SkillOpTrigger::Active)
                && queued.frame_path.as_ref() == Some(&frame_path)
                && matches!(queued.op, RuleOp::Skill(_))
        })
        && let Some(execution) = queued.skill_execution.as_mut()
    {
        execution.record_attacks(events.iter().filter_map(|event| {
            let BattleEvent::Hit(hit) = event else {
                return None;
            };
            matches!(
                hit.damage_from,
                crate::engine::manager::hp::HurtDamageFromType::Skill
                    | crate::engine::manager::hp::HurtDamageFromType::SkillEffect
            )
            .then_some(hit.target_uid)
        }));
        let source_uid = current_skill.map(|skill| skill.0).unwrap_or_default();
        if let RuleOutcome::Eureka(EurekaChanges::Changed { change, .. }) = &outcome {
            execution.record_assist_boss_power_spend(*change, source_uid);
        }
        let results = match &outcome {
            RuleOutcome::Buff(changes) => std::slice::from_ref(changes.as_ref()),
            RuleOutcome::BuffBatch(changes) => changes.as_slice(),
            _ => &[],
        };
        for burn in results
            .iter()
            .filter_map(|changes| changes.burn_application)
        {
            if burn.source_uid == source_uid {
                execution.record_burn(burn);
            }
        }
        execution.record_buff_additions(events.iter().filter_map(|event| {
            let (BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change)) = event else {
                return None;
            };
            (change.source_uid == source_uid).then_some((
                change.buff_id,
                change.after_amount.saturating_sub(change.before_amount),
            ))
        }));
    }

    if !converted_buff
        && events.iter().any(|event| {
            matches!(
                event,
                BattleEvent::BuffAdded(_) | BattleEvent::BuffChanged(_)
            )
        })
        && let Some(path) = state.innermost_open_action(&frame_path)
    {
        state
            .status_grants
            .record(path, &events, managers.catalog());
    }
    let action_scope = if completes_action {
        Some(frame_path.clone())
    } else {
        active_skill_scope_path(&result.frames, &frame_path)
    };
    if let Some(path) = action_scope.as_deref() {
        state.record_action_shared_damage(path, &events);
    }
    let is_big_skill = current_skill.is_some_and(|(_, skill_id, _)| catalog.is_big_skill(skill_id));
    let active_skill_mode = skill_execution
        .as_ref()
        .or_else(|| {
            queue.iter().find_map(|queued| {
                (queued.frame_path.as_ref() == Some(&frame_path))
                    .then_some(queued.skill_execution.as_ref())
                    .flatten()
            })
        })
        .map(|execution| execution.active_skill_mode());
    let extra_action_owner = match owner_at_path(&result.frames, &frame_path) {
        FrameOwner::Skill {
            source_uid,
            skill_id,
            card_index,
            ..
        } => active_skill_mode
            .is_some_and(|mode| {
                crate::engine::skill::action::performs_extra_action(
                    *card_index,
                    mode,
                    catalog.extra_kind(*skill_id),
                )
            })
            .then_some(*source_uid),
        _ => None,
    };
    let attack_hit_sources = if matches!(&outcome, RuleOutcome::HpBatch(_)) {
        reactions::ordered_hit_entities(&events, |hit| hit.source_uid)
            .into_iter()
            .filter_map(|source_uid| {
                events
                    .iter()
                    .find(|event| {
                        matches!(event, BattleEvent::Hit(hit) if hit.source_uid == source_uid)
                    })
                    .cloned()
                    .map(|event| (source_uid, event))
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let attack_hit_targets = if matches!(&outcome, RuleOutcome::HpBatch(_)) {
        reactions::ordered_hit_entities(&events, |hit| hit.target_uid)
            .into_iter()
            .filter_map(|target_uid| {
                let hit_event = events.iter().find(|event| {
                    matches!(
                        event,
                        BattleEvent::Hit(hit)
                            if hit.target_uid == target_uid && hit.defeat.is_none()
                    )
                })?;
                let damage_types = events
                    .iter()
                    .filter_map(|event| match event {
                        BattleEvent::Hit(hit) if hit.target_uid == target_uid => {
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
                Some((target_uid, hit_event.clone(), damage_types))
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let ancestor_reactive_skills =
        crate::engine::runtime::record::ancestor_reactive_skills(&result.frames, &frame_path);
    let has_active_continuation = queue.iter().any(|queued| {
        matches!(&queued.trigger, SkillOpTrigger::Active)
            && queued.frame_path.as_ref() == Some(&frame_path)
            && matches!(&queued.op, RuleOp::Skill(_))
    });
    if let RuleOutcome::HpBatch(hits) = &outcome
        && matches!(trigger, SkillOpTrigger::Active)
        && current_skill.is_some()
        && has_active_continuation
    {
        // Multi-part active hits share one HitPassives boundary. Hold
        // primary hits and their own HP loss. Their BeforePublish
        // buff acts still belong before this HP outcome.
        let post_damage_expiry = hits
            .iter()
            .filter_map(|hit| hit.changes.post_damage_expiry.as_ref())
            .flat_map(|expiry| expiry.events())
            .collect::<Vec<_>>();
        let (immediate, deferred) =
            split_active_hit_event_groups(event_groups, &post_damage_expiry);
        let hit_buff_acts = dispatch_event_groups(
            ReactionAccess {
                pool,
                managers,
                catalog,
                determinism,
            },
            state,
            &deferred,
            EventFrame {
                parent_path: &event_scope,
                reuse_path: &frame_path,
                action_path: action_scope.as_deref(),
                entry_halo_scope: Some(&entry_halo_scope),
                current_skill,
                ancestor_reactive_skills: &ancestor_reactive_skills,
            },
            ReactionSelection {
                include_attack_consumption: true,
                execute_unscoped_after_action: context.current_round > 0,
                publication_phase:
                    crate::engine::event::subscription::PublicationPhase::BeforePublish,
                owner_uids: None,
                lane: Some(ReactionLane::BuffActs),
            },
            None,
            None,
        )?;
        drain_nested_queue(
            managers,
            pool,
            catalog,
            determinism,
            hit_buff_acts.into_ordered().into(),
            result,
            state,
        )?;
        pending_hits
            .entry(frame_path.clone())
            .or_default()
            .extend(deferred);
        event_groups = immediate;
        events = flatten_event_groups(&event_groups);
    }

    let publication_scope = publication::Scope {
        context,
        trigger: &trigger,
        frame_path: &frame_path,
        event_scope: &event_scope,
        action_scope: action_scope.as_ref(),
        entry_halo_scope: &entry_halo_scope,
        field_transfer_owner: match &trigger {
            SkillOpTrigger::Event(event) if event.kind() == EventKind::SmallRoundEnd => subscriber
                .as_ref()
                .and_then(|subscriber| subscriber.settlement_owner.as_deref()),
            _ => None,
        },
        field_level_grant: super::field_level::command_grant(&trigger, subscriber.as_ref()),
        current_skill,
        ancestor_reactive_skills: &ancestor_reactive_skills,
        fanout_output_owner,
        layer_halo_fanout_output_owner,
        entry_halo_fanout,
    };
    let publication::before::PreparedEvents {
        replacement,
        event_groups,
        payment_critical_damage,
        reactive_before_publish,
        started_after_reactions,
        released_hit_events,
        releases_pending_hits,
        releases_hit_passive_skills,
        releases_after_hit_skills,
    } = publication::before::prepare(
        DrainAccess {
            managers: &mut *managers,
            pool,
            catalog,
            determinism: &mut *determinism,
            result: &mut *result,
            state: &mut *state,
        },
        publication_scope,
        pending_hits,
        &outcome,
        &fanout,
        publication::before::CommittedEvents {
            events: &events,
            groups: event_groups,
        },
        paying_attack,
    )?;
    if payment_critical_damage != 0
        && let Some(execution) = queue.iter_mut().find_map(|queued| {
            (matches!(queued.trigger, SkillOpTrigger::Active)
                && queued.frame_path.as_ref() == Some(&frame_path))
            .then_some(queued.skill_execution.as_mut())
            .flatten()
        })
    {
        execution.payment_critical_damage = payment_critical_damage;
    }

    // Once pre-publication work is complete, record the authoritative
    // outcome and any buff fanout beneath their semantic owners.
    let settles_death_immediately = outcome.settles_death_immediately();
    let settlement_action_scope = action_scope.as_ref().filter(|path| {
        matches!(trigger, SkillOpTrigger::Active)
            || (state.action_in_progress(path) && !state.hit_passives_released(path))
    });
    let active_action_scope = (!settles_death_immediately)
        .then_some(settlement_action_scope)
        .flatten();
    let (event_groups, shared_hit_defeats, direct_defeats) = if active_action_scope.is_some()
        && matches!(trigger, SkillOpTrigger::Active)
        && managers.fight_version() == crate::engine::fight::versions::FightVersion::V7
    {
        let (mut groups, shared) = shared_defeat::group(&outcome, event_groups, &managers.entity);
        let direct = if direct_attack_batch {
            defeat_order::direct_batch(&outcome, &mut groups, &managers.entity)
        } else {
            None
        };
        (groups, shared, direct)
    } else {
        (event_groups, Vec::new(), None)
    };
    let pending_deaths = outcome.take_deaths();
    let mut pending_deaths = direct_defeats.unwrap_or(pending_deaths);
    state.defeats.absorb_redefeats(&mut pending_deaths);
    let death_groups = active_action_scope.is_some().then(|| {
        pending_deaths
            .iter()
            .map(|&death| {
                if shared_hit_defeats.contains(&death) {
                    DeathEventGroup::SharedHitCards(death)
                } else {
                    DeathEventGroup::BatchCards(death)
                }
            })
            .collect::<Vec<_>>()
    });
    let original_pending_deaths = pending_deaths.clone();
    match recording {
        commit::OutcomeRecording::Deferred => {
            publication::record(
                DrainAccess {
                    managers: &mut *managers,
                    pool,
                    catalog,
                    determinism: &mut *determinism,
                    result: &mut *result,
                    state: &mut *state,
                },
                publication_scope,
                &outcome,
                replacement.as_ref(),
                &events,
                fanout,
            )?;
        }
        commit::OutcomeRecording::InlineInjuryBank => {
            publication::record_owned_changes(result, &frame_path, &trigger, &outcome);
        }
    }
    if !pending_deaths.is_empty()
        && let Some(group) = frame_group.as_ref()
        && queue.front().is_some_and(|queued| {
            matches!(queued.op, RuleOp::BuffFeatureMarker(_))
                && queued.frame_path.is_some()
                && queued
                    .frame_group
                    .as_ref()
                    .is_some_and(|next_group| std::rc::Rc::ptr_eq(group, next_group))
        })
        && let Some(QueuedOp {
            op: RuleOp::BuffFeatureMarker(marker),
            frame_path: Some(marker_path),
            ..
        }) = queue.pop_front()
    {
        result.outcomes.push(RuleOutcome::BuffFeatureMarker(marker));
        push_change(
            &mut result.frames,
            &marker_path,
            crate::engine::runtime::change::BattleChange::BuffFeatureMarker(marker),
        );
    }
    let terminal_owner_uids = managers
        .terminal_outcome()
        .and_then(|outcome| outcome.winning_team())
        .map(|winning_team| base_pool.team_uids(winning_team));

    if !attack_hit_sources.is_empty() {
        let mut inline_ops = VecDeque::new();
        for (source_uid, hit_event) in attack_hit_sources {
            if !terminal_owner_uids
                .as_deref()
                .is_none_or(|owners| owners.contains(&source_uid))
            {
                continue;
            }
            if is_big_skill {
                for (feature, op) in
                    crate::engine::skill::buff_act::big_skill_attack_consumption_rule_ops(
                        managers, source_uid,
                    )
                {
                    inline_ops.push_back(QueuedOp {
                        op,
                        trigger: SkillOpTrigger::Event(hit_event.clone()),
                        skill_execution: None,
                        frame_path: Some(frame_path.clone()),
                        parent_path: None,
                        frame_group: None,
                        independent_parent_group: None,
                        frame_owner: None,
                        subscriber: Some(SubscriberContext::new(feature.owner_uid)),
                        caster_frame: None,
                    });
                }
            }
            for (feature, op) in
                crate::engine::skill::buff_act::hit_observer_attack_consumption_rule_ops(
                    managers,
                    source_uid,
                    is_big_skill,
                    extra_action_owner == Some(source_uid),
                )
            {
                inline_ops.push_back(reactions::queued_buff_act_feature_op(
                    feature,
                    op,
                    &hit_event,
                    &frame_path,
                )?);
            }
        }
        if !inline_ops.is_empty() {
            drain_nested_queue(
                managers,
                pool,
                catalog,
                determinism,
                inline_ops,
                result,
                state,
            )?;
        }
    }

    if !attack_hit_targets.is_empty() {
        let mut inline_ops = VecDeque::new();
        for (target_uid, hit_event, damage_types) in attack_hit_targets {
            if !terminal_owner_uids
                .as_deref()
                .is_none_or(|owners| owners.contains(&target_uid))
            {
                continue;
            }
            for (feature, op) in crate::engine::skill::buff_act::be_attacked_consumption_rule_ops(
                managers,
                target_uid,
                &damage_types,
                is_big_skill,
            ) {
                inline_ops.push_back(reactions::queued_buff_act_feature_op(
                    feature,
                    op,
                    &hit_event,
                    &event_scope,
                )?);
            }
        }
        if !inline_ops.is_empty() {
            drain_nested_queue(
                managers,
                pool,
                catalog,
                determinism,
                inline_ops,
                result,
                state,
            )?;
        }
    }

    if !defeating_hit_charges.is_empty() {
        drain_nested_queue(
            managers,
            pool,
            catalog,
            determinism,
            defeating_hit_charges,
            result,
            state,
        )?;
    }
    let was_skill_action_started = matches!(
        &outcome,
        RuleOutcome::SkillActionStarted { .. }
            | RuleOutcome::ActionCostPaid(_)
            | RuleOutcome::PaidSkillStarted(_)
    );
    result.outcomes.push(outcome);
    if let Some(RuleOutcome::DeathSettlement(death)) = result.outcomes.last() {
        let death = *death;
        settle_defeat(
            DrainAccess {
                managers,
                pool,
                catalog,
                determinism,
                result,
                state,
            },
            &frame_path,
            death,
        )?;
    }

    let reactions = publication::dispatch_after(
        DrainAccess {
            managers: &mut *managers,
            pool,
            catalog,
            determinism: &mut *determinism,
            result: &mut *result,
            state: &mut *state,
        },
        publication_scope,
        publication::ReleasedEvents {
            started_after_reactions,
            event_groups: &event_groups,
            team_layer_settlements,
            released_hit_events: released_hit_events.as_deref(),
            terminal_owner_uids: terminal_owner_uids.as_deref(),
            death_groups: death_groups.as_deref(),
            was_skill_action_started,
        },
    )?;
    let mut after_publish = reactions.after_publish;
    let after_settlement = reactions.after_settlement;
    if releases_hit_passive_skills {
        if let Some(path) = action_scope.as_deref() {
            state.reactions(path).hit_passives_released = true;
        }
        let target_order = match result.outcomes.last() {
            Some(RuleOutcome::SkillLifecycle(
                crate::engine::skill::action::SkillLifecycle::PhaseCompleted(event),
            )) => event.attacked_target_uids.as_slice(),
            _ => &[],
        };
        let mut released_hit_passives =
            state.take_hit_target_reactions(action_scope.as_ref(), target_order);
        if let Some(hit_passives) = state.take_hit_passive_skills(action_scope.as_ref()) {
            released_hit_passives.extend(hit_passives);
        }
        if let Some(hit_skills) = state.take_hit_skills(action_scope.as_ref()) {
            released_hit_passives.extend(hit_skills);
        }
        if let Some(observers) = state.take_before_after_hit_observers(action_scope.as_ref()) {
            released_hit_passives.extend(observers);
        }
        after_publish.splice(0..0, released_hit_passives);
    }
    if releases_after_hit_skills {
        let target_hit_reactions = state.take_target_hit_reactions(action_scope.as_deref());
        let hit_skills = state
            .take_hit_skills(action_scope.as_ref())
            .unwrap_or_default();
        let observers = state
            .take_after_hit_skills(action_scope.as_ref())
            .unwrap_or_default();
        let shell = state
            .take_after_hit_shell(action_scope.as_ref())
            .unwrap_or_default();
        after_publish.extend(target_hit_reactions);
        after_publish.extend(hit_skills);
        after_publish.extend(observers);
        after_publish.extend(shell);
    }
    let after_publish = death::settle(
        DrainAccess {
            managers: &mut *managers,
            pool,
            catalog,
            determinism: &mut *determinism,
            result: &mut *result,
            state: &mut *state,
        },
        death::Scope {
            trigger: &trigger,
            frame_path: &frame_path,
            event_scope: &event_scope,
            current_skill,
            subscriber: subscriber.as_ref(),
        },
        death::Pending {
            pending_deaths,
            original_pending_deaths,
            settles_death_immediately,
            settlement_action_scope,
            active_action_scope,
            releases_pending_hits,
        },
        queue,
        after_publish,
        after_settlement,
    )?;
    let (after_action, held_casts) = if completes_action {
        let casts = state.take_after_action_casts(&frame_path);
        (state.take_after_action(&frame_path), casts)
    } else {
        (Vec::new(), Vec::new())
    };
    let held_casts = held_casts.into_iter().map(|(caster, mut queued)| {
        queued.caster_frame = caster;
        queued
    });

    // Manager-produced follow-ups re-enter the same queue. Skills marked
    // AfterCurrentAction are retained until that action closes.
    let mut immediate_followups = Vec::new();
    for (op, owner) in followups {
        let after_current_action = matches!(
            &op,
            RuleOp::Skill(invocation) if invocation.start.waits_for_current_action()
        );
        let skill_path = after_current_action
            .then(|| active_skill_scope_path(&result.frames, &frame_path))
            .flatten()
            .filter(|action_path| state.action_in_progress(action_path));
        let (followup_frame_path, followup_parent_path) = match owner {
            OutputOwner::Skill if !matches!(op, RuleOp::Skill(_)) => {
                (Some(frame_path.clone()), None)
            }
            OutputOwner::Skill => (
                None,
                skill_path.clone().or_else(|| Some(frame_path.clone())),
            ),
            crate::engine::skill::behavior::registry::OutputOwner::Parent => {
                (Some(output_frame_path(owner, &frame_path)), None)
            }
            crate::engine::skill::behavior::registry::OutputOwner::CausingEvent
            | crate::engine::skill::behavior::registry::OutputOwner::TriggerParent
            | crate::engine::skill::behavior::registry::OutputOwner::ActionSkillReaction
            | crate::engine::skill::behavior::registry::OutputOwner::NestedLifecycleMechanic
            | crate::engine::skill::behavior::registry::OutputOwner::InitialSovereignBoost
            | crate::engine::skill::behavior::registry::OutputOwner::SetupParent
            | crate::engine::skill::behavior::registry::OutputOwner::SetupOrFinalSettlementParent =>
            {
                unreachable!("manager follow-up owner must be resolved")
            }
        };
        let queued = QueuedOp {
            op,
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: followup_frame_path,
            parent_path: followup_parent_path,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: deferred_followup_owner.clone(),
            subscriber: subscriber.clone(),
            caster_frame: None,
        };
        if let Some(skill_path) = skill_path {
            let caster = deferred_followup_owner
                .is_none()
                .then(|| casting_reaction(&result.frames, &skill_path, &frame_path))
                .flatten();
            state.push_after_action_cast(skill_path, caster, queued);
        } else if let Some(queued) = super::round_start_loss::hold(state, queued) {
            immediate_followups.push(queued);
        }
    }
    prepend(queue, immediate_followups);
    super::field_level::schedule_after_skill(
        queue,
        &frame_path,
        publication_scope.field_level_grant,
        reactions.after_skill,
    );
    if completes_action {
        insert_after_frame(
            queue,
            &frame_path,
            [QueuedOp {
                op: RuleOp::ImmediateReservePromotion,
                trigger: SkillOpTrigger::Active,
                skill_execution: None,
                frame_path: Some(frame_path.clone()),
                parent_path: None,
                frame_group: None,
                independent_parent_group: None,
                frame_owner: None,
                subscriber: None,
                caster_frame: None,
            }],
        );
    }
    // Held casts and claimed counters follow the action's own reactions, then after-action buff acts.
    insert_after_frame(queue, &frame_path, held_casts);
    insert_after_frame(queue, &frame_path, claimed_counters);
    insert_after_frame(queue, &frame_path, after_action);
    if super::reactive_skill::is_reactive_skill_frame(&result.frames, &frame_path, &trigger)
        || super::buff_act_frame::publishes_reactions_after_frame(
            &result.frames,
            &frame_path,
            &trigger,
        )
    {
        let (immediate_after_publish, deferred_after_publish) =
            super::reactive_skill::partition_frame_ops(&frame_path, after_publish);
        prepend(queue, immediate_after_publish);
        let mut pending = reactive_before_publish;
        pending.extend(deferred_after_publish);
        reactive_reactions.record(&frame_path, pending);
    } else {
        prepend(queue, after_publish);
    }

    Ok(())
}

fn bank_ally_crit_progress(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    events: &mut [BattleEvent],
) {
    use crate::engine::{
        event::kind::EventKind,
        skill::{
            behavior::{classify::BehaviorKind, command_origin},
            subscriber::active_skills,
        },
    };
    use std::collections::HashSet;

    for event in events {
        let BattleEvent::AllyAction(action) = event else {
            continue;
        };
        if action.crit_progress_banked {
            continue;
        }
        let amount = action
            .direct_criticals
            .count_with_origin()
            .max(i32::from(action.crit_count > 0));
        if amount <= 0 {
            continue;
        }
        let Some(source_team) = pool.team_type(action.source_uid) else {
            continue;
        };
        let mut banked = HashSet::new();
        for (owner_uid, skill_id) in active_skills(pool, managers) {
            if pool.team_type(owner_uid) != Some(source_team) || managers.hp.current(owner_uid) <= 0
            {
                continue;
            }
            let Some(effect) = catalog.get(skill_id) else {
                continue;
            };
            for slot in &effect.slots {
                if slot.behavior.spec.kind != BehaviorKind::AddPowerByCritCount {
                    continue;
                }
                if !slot
                    .subscriptions()
                    .iter()
                    .any(|sub| sub.event == EventKind::AllyAction)
                {
                    continue;
                }
                let [threshold, _] = slot.behavior.args.as_slice() else {
                    continue;
                };
                let Some(origin) = command_origin(&slot.behavior) else {
                    continue;
                };
                if banked.insert((owner_uid, origin.key, *threshold)) {
                    managers.bank_rule_progress(owner_uid, 0, origin.key, *threshold, amount);
                }
            }
        }
        if !banked.is_empty() {
            action.crit_progress_banked = true;
        }
    }
}
