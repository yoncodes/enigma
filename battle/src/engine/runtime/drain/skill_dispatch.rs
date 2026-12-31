use crate::engine::{
    entity::attr::AttrId,
    fight::versions::FightVersion,
    runtime::change::BattleChange,
    skill::{
        action::{SkillExecutionMode, SkillRequest, SkillTrigger},
        condition::registry::ConsequencePolicy,
    },
};

use super::*;

pub(super) fn apply_opening_might(
    frames: &[SemanticFrame],
    queue: &mut VecDeque<QueuedOp>,
    frame: &FramePath,
    action: SkillRequest,
    modifier: (AttrId, i32),
) -> Result<(), DrainError> {
    let action_path =
        active_skill_scope_path(frames, frame).ok_or(DrainError::MissingActiveSkillContext)?;
    let execution = queue
        .iter_mut()
        .find_map(|queued| {
            (matches!(queued.trigger, SkillOpTrigger::Active)
                && queued.frame_path.as_ref() == Some(&action_path)
                && matches!(
                    &queued.op,
                    RuleOp::Skill(invocation)
                        if invocation.plan == action && invocation.phase == Some(SkillPhase::Immediate)
                ))
            .then_some(queued.skill_execution.as_mut())
            .flatten()
        })
        .ok_or(DrainError::MissingActiveSkillContext)?;
    execution.apply_opening_might(modifier);
    Ok(())
}

pub(super) fn apply_action_start_attack_attribute(
    frames: &[SemanticFrame],
    queue: &mut VecDeque<QueuedOp>,
    frame: &FramePath,
    owner_skill_id: i32,
    args: [i32; 4],
    action: SkillRequest,
    modifier: (AttrId, i32),
) -> Result<(), DrainError> {
    let action_path =
        active_skill_scope_path(frames, frame).ok_or(DrainError::MissingActiveSkillContext)?;
    let Some(execution) = queue.iter_mut().find_map(|queued| {
        (matches!(queued.trigger, SkillOpTrigger::Active)
            && queued.frame_path.as_ref() == Some(&action_path)
            && matches!(
                &queued.op,
                RuleOp::Skill(invocation) if invocation.plan == action
            ))
        .then_some(queued.skill_execution.as_mut())
        .flatten()
    }) else {
        return Ok(());
    };
    execution.apply_action_start_missing_hp_attribute(owner_skill_id, args, modifier.0, modifier.1);
    Ok(())
}

pub(super) fn drain_skill(
    access: DrainAccess<'_>,
    base_pool: &TargetPool,

    context: TargetContext,
    queue: &mut VecDeque<QueuedOp>,

    operation: QueuedOp<crate::engine::skill::action::SkillInvocation>,
) -> Result<(), DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    let QueuedOp {
        op: mut invocation,
        trigger,
        skill_execution,
        frame_path,
        parent_path,
        frame_group,
        frame_owner,
        mut subscriber,
        caster_frame,
        ..
    } = operation;
    if let Some(FrameOwner::BuffAct { key, .. }) = &frame_owner
        && let Some(route) =
            crate::engine::skill::buff_act::registry::find(key.opcode, key.type_name)
                .and_then(|definition| definition.state.hooks.shield_hit)
        && !(route.admits_cast)(managers, invocation.plan.source_uid)
    {
        cancel_invocation_progress(managers, state, None, &invocation);
        return Ok(());
    }
    let active_cast = matches!(trigger, SkillOpTrigger::Active)
        || matches!(&frame_owner, Some(FrameOwner::BuffAct { .. }));
    let nested_inline_in_open_action = invocation.mode.runs_inline_in_open_action()
        && invocation.start == crate::engine::skill::action::SkillStart::Immediate
        && frame_owner.is_none()
        && parent_path
            .as_deref()
            .is_some_and(|parent| state.action_in_progress(parent));
    // After terminal commitment, only admitted settlement work can start a skill frame.
    if active_cast
        && frame_path.is_none()
        && let Some(outcome) = managers.terminal_outcome()
        && !invocation.mode.finishes_selected_conduit_phase()
        && !nested_inline_in_open_action
        && !admits_winner_non_attack_reaction_after_terminal(
            outcome,
            pool,
            catalog,
            &invocation,
            frame_owner.as_ref(),
            caster_frame.as_ref(),
        )
        && !(invocation.trigger == SkillTrigger::RoundEndHeal
            && outcome
                .winning_team()
                .is_some_and(|winner| pool.team_type(invocation.plan.source_uid) == Some(winner)))
    {
        cancel_invocation_progress(managers, state, None, &invocation);
        return Ok(());
    }
    if skill_execution.is_none()
        && state
            .defeats
            .canceled_reaction(&managers.hp, &trigger, invocation.condition_key)
    {
        cancel_invocation_progress(managers, state, None, &invocation);
        return Ok(());
    }
    if skill_execution.is_none()
        && invocation.requires_live_pair
        && (managers.hp.current(invocation.plan.source_uid) <= 0
            || !matches!(
                invocation.target,
                SkillTarget::Explicit(uid)
                    if managers.hp.current(uid) > 0
                        && pool.field_enemies(invocation.plan.source_uid)
                            .iter()
                            .any(|enemy| enemy.uid == uid)
            ))
    {
        cancel_invocation_progress(managers, state, frame_path.as_ref(), &invocation);
        return Ok(());
    }
    let paid_ultimate = invocation.paid_ultimate.take();
    if let Some(paid) = paid_ultimate {
        if managers.ex_point.get(paid.cost.target_uid) < -paid.cost.delta {
            return Ok(());
        }
        invocation.target = TargetResolver::preferred_enemy(
            invocation.plan.source_uid,
            paid.priority_buff,
            pool,
            managers,
        )
        .map_or(SkillTarget::Configured, SkillTarget::Explicit);
    }
    let attack_has_no_target = active_cast
        && attack_has_no_target(&invocation, catalog, pool, managers, determinism, context);
    if active_cast
        && base_pool.team_type(invocation.plan.source_uid).is_some()
        && ((frame_path.is_none()
            && base_pool.entity(invocation.plan.source_uid).is_some()
            && pool.entity(invocation.plan.source_uid).is_none())
            || attack_has_no_target)
    {
        if let Some(path) = frame_path.as_deref() {
            prepend(queue, state.take_followup_cleanup(path));
        }
        if attack_has_no_target
            && managers.wave.has_next_wave()
            && let Some(refund) = invocation.refund_rule_progress
        {
            managers.bank_rule_progress(
                refund.owner_uid,
                refund.instance_uid,
                refund.key,
                refund.threshold,
                refund.threshold,
            );
        }
        cancel_invocation_progress(managers, state, frame_path.as_ref(), &invocation);
        return Ok(());
    }
    if reaction_already_fired(state, &invocation) {
        return Ok(());
    }
    if let Some(guard) = invocation.target_hp_below_permille.take() {
        let current = i64::from(managers.hp.current(guard.target_uid));
        let max = i64::from(managers.hp.max(guard.target_uid));
        if current <= 0 || current * 1000 >= max * i64::from(guard.hp_permille) {
            return Ok(());
        }
    }
    if let Some(cap) = invocation.round_cap.take() {
        if !managers.can_fire_buff_act(cap.owner_uid, cap.buff_uid, cap.key, cap.limit) {
            return Ok(());
        }
        managers.mark_buff_act_fired(cap.owner_uid, cap.buff_uid, cap.key);
    }

    let parent_path = match caster_frame {
        Some(caster) => Some(ensure_frame(
            &mut result.frames,
            None,
            parent_path.as_deref(),
            caster,
            &trigger,
        )),
        None => parent_path,
    };
    // A skill emitted by a buff act remains nested under that buff-act
    // frame; the skill still runs through the normal skill emitter.
    let (frame_path, parent_path, frame_owner, skill_from_buff_act) =
        if let Some(owner @ FrameOwner::BuffAct { .. }) = frame_owner {
            let buff_path = ensure_frame(
                &mut result.frames,
                frame_path,
                parent_path.as_deref(),
                owner,
                &trigger,
            );
            if let Some(group) = &frame_group {
                *group.borrow_mut() = Some(buff_path.clone());
            }
            (None, Some(buff_path), None, true)
        } else {
            (frame_path, parent_path, frame_owner, false)
        };
    let mut trigger = if skill_from_buff_act {
        SkillOpTrigger::Active
    } else {
        trigger
    };
    if frame_path.is_none()
        && invocation.mode == SkillExecutionMode::DirectBig
        && let Some(parent) = parent_path.as_deref()
    {
        if invocation.target == SkillTarget::Configured && invocation.frame_target.is_none() {
            invocation.frame_target = TargetResolver::self_skill_anchor(
                catalog,
                pool,
                invocation.plan.source_uid,
                invocation.plan.skill_id,
            );
        }
        push_change(
            &mut result.frames,
            parent,
            BattleChange::UltimateDelegated {
                caster_uid: invocation.plan.source_uid,
            },
        );
    }
    if frame_path.is_none()
        && matches!(trigger, SkillOpTrigger::Active)
        && invocation.phase.is_none()
        && invocation.frame_target.is_none()
        && let SkillTarget::Explicit(current_uid) = invocation.target
    {
        let extra_skill_kind = invocation
            .extra_skill_kind
            .map(|kind| kind.id())
            .unwrap_or_else(|| catalog.extra_kind(invocation.plan.skill_id));
        if let Some(target_uid) = crate::engine::skill::target::resolve::taunt_target(
            invocation.plan.source_uid,
            Some(current_uid),
            pool,
            catalog.is_attack(invocation.plan.skill_id),
            extra_skill_kind,
        ) {
            invocation.target = SkillTarget::Explicit(target_uid);
        }
    }
    let frame_path = ensure_frame(
        &mut result.frames,
        frame_path,
        parent_path.as_deref(),
        frame_owner.unwrap_or(FrameOwner::Skill {
            source_uid: invocation.plan.source_uid,
            skill_id: invocation.plan.skill_id,
            card_index: invocation.card_index,
            target_uid: invocation_frame_target(&invocation, &trigger),
        }),
        &trigger,
    );
    if let Some(subscriber) = &mut subscriber {
        super::field_level::start_grant(&mut subscriber.field_level, &frame_path);
    }
    if matches!(trigger, SkillOpTrigger::Event(_))
        && let Some(action_path) = active_skill_scope_path(&result.frames, &frame_path)
        && let FrameOwner::Skill {
            source_uid,
            skill_id,
            ..
        } = owner_at_path(&result.frames, &frame_path)
    {
        state.action_skill_reaction_frame(&action_path, *source_uid, *skill_id, &frame_path);
    }
    if !skill_from_buff_act && let Some(group) = &frame_group {
        *group.borrow_mut() = Some(frame_path.clone());
    }
    if let Some(paid) = paid_ultimate {
        invocation.moxie_spent = -paid.cost.delta;
        return paid_ultimate::start(
            queue,
            &result.frames,
            paid,
            QueuedOp {
                op: RuleOp::Skill(invocation),
                trigger,
                skill_execution,
                frame_path: Some(frame_path),
                parent_path: None,
                frame_group: None,
                independent_parent_group: None,
                frame_owner: None,
                subscriber,
                caster_frame: None,
            },
        );
    }
    if invocation.phase.is_none() && matches!(trigger, SkillOpTrigger::Active) {
        managers.buff.clear_triggered_buff_additions();
    }
    if invocation.phase.is_none()
        && matches!(trigger, SkillOpTrigger::Active)
        && frame_path.len() > 1
        && matches!(
            owner_at_path(&result.frames, &frame_path[..frame_path.len() - 1]),
            FrameOwner::Skill { .. }
        )
    {
        crate::engine::runtime::record::push_frame_cue(
            &mut result.frames,
            &frame_path,
            crate::engine::runtime::record::RoundCue::CastStep,
        );
    }
    let mut defeated_owner_card_cleanups = Vec::new();
    if matches!(trigger, SkillOpTrigger::Active)
        && invocation.phase == Some(crate::engine::skill::action::SkillPhase::AfterDamage)
        && !skill_execution
            .as_ref()
            .is_some_and(|execution| execution.resumes_phase())
        && let Some(deaths) = state.take_deaths(&frame_path)
    {
        let deaths = deaths
            .into_iter()
            .filter(|death| managers.hp.is_current_death(*death))
            .collect::<Vec<_>>();
        for death in deaths {
            let cleanup =
                queued_defeated_entity_halo_cleanup(managers, death.transition(), &frame_path);
            drain_defeated_entity_halo_cleanup(
                managers,
                pool,
                catalog,
                determinism,
                cleanup,
                result,
                state,
            )?;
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
            defeated_owner_card_cleanups.push(death.transition());
        }
    }
    let action_payment = invocation.action_payment.take();
    let mut execution =
        skill_execution.unwrap_or_else(|| SkillExecution::with_payment(context, action_payment));
    if matches!(trigger, SkillOpTrigger::Event(BattleEvent::EntityDied(_)))
        && let Some(batch_id) = invocation.reaction_batch_id
        && let Some(count) = state.team_exits.opposing_exit_count(
            batch_id,
            invocation.plan.source_uid,
            base_pool,
            managers,
        )
    {
        execution.set_team_entity_exit_count(count);
    }
    if let SkillOpTrigger::Event(event) = &mut trigger {
        if let Some(action_path) = active_skill_scope_path(&result.frames, &frame_path) {
            state.bind_shared_damage(Some(&action_path), std::slice::from_mut(event));
        }
        execution.set_causing_skill_target(
            active_skill_target_uid(&result.frames, &frame_path).unwrap_or_default(),
        );
        if let Some(causing_skill_id) = active_skill_id(&result.frames, &frame_path)
            && managers.catalog().skill_is_attack(causing_skill_id)
        {
            execution.mark_causing_skill_attack();
        }
    }
    if matches!(trigger, SkillOpTrigger::Active)
        && let Some(additional_count) = state.take_target_modifier(&frame_path)
    {
        execution.add_skill_targets(additional_count);
    }
    if matches!(trigger, SkillOpTrigger::Active) {
        execution.teammate_injury_count = state
            .action_injury_count(&frame_path, invocation.plan.source_uid, pool)
            .unwrap_or_default();
    }
    if invocation.mode == SkillExecutionMode::DirectBig {
        let base_cost = pool
            .entity(invocation.plan.source_uid)
            .map(|entity| {
                crate::engine::skill::cost::moxie(managers, entity, invocation.plan.skill_id)
            })
            .unwrap_or_default();
        execution.prepare_direct_big(
            invocation.moxie_spent,
            base_cost.saturating_sub(invocation.moxie_spent),
        );
    }

    release_invocation_progress(managers, &invocation);
    // Skill evaluation emits RuleOps only. Managers remain the sole
    // owners of durable mutations when those operations are drained.
    let emission = skill::emit_ops(
        invocation.clone(),
        managers,
        pool,
        catalog,
        determinism,
        &mut execution,
        &trigger,
    )?;
    let configured_target_replaces_selection = invocation.frame_target.is_none()
        && matches!(trigger, SkillOpTrigger::Active)
        && execution.configured_target_replaces(
            invocation.target,
            invocation.plan.source_uid,
            pool,
        );
    let preserves_selected_frame_target = invocation.frame_target.is_some()
        || execution.preserves_selected_frame_target(
            invocation.target,
            invocation.plan.source_uid,
            pool,
        );
    for &fired_rule in &emission.fired_rules {
        managers.mark_rule_fired_times(
            invocation.plan.source_uid,
            invocation.plan.skill_id,
            catalog.rule_limit_owner(invocation.plan.skill_id, fired_rule.slot_index),
            fired_rule.count,
        );
        mark_reaction_fired(
            state,
            &invocation,
            fired_rule.slot_index,
            fired_rule.condition_key,
        );
    }
    if emission.fired_rules.iter().any(|fired_rule| {
        crate::engine::skill::condition::registry::find_key(
            fired_rule.condition_key.opcode,
            fired_rule.condition_key.type_name,
        )
        .is_some_and(|definition| definition.shows_empty_cast)
    }) {
        crate::engine::runtime::record::push_frame_cue(
            &mut result.frames,
            &frame_path,
            crate::engine::runtime::record::RoundCue::CastStep,
        );
    }
    set_skill_target(
        &mut result.frames,
        &frame_path,
        emission.target_uid,
        configured_target_replaces_selection
            || matches!(trigger, SkillOpTrigger::Active)
                && invocation.phase == Some(SkillPhase::Damage)
                && !preserves_selected_frame_target,
    );
    // Dispatch settles the action mode, so open the action from what it emitted.
    let completes_action = emission
        .continuation
        .as_ref()
        .is_some_and(|continuation| continuation.mode.publishes_completion())
        || emission.ops.iter().any(|emitted| {
            matches!(
                emitted.op,
                RuleOp::SkillLifecycle(
                    crate::engine::skill::action::SkillLifecycle::ActionCompleted(_)
                )
            )
        });
    if completes_action {
        state.open_action(frame_path.clone());
        let source_uid = invocation.plan.source_uid;
        if managers
            .card
            .is_assist_action(source_uid, invocation.card_index)
            && state.action_in_progress(&frame_path)
        {
            state.assist_actions.begin(frame_path.clone(), source_uid);
        }
    }
    let mut outputs = defeated_owner_card_cleanups
        .into_iter()
        .filter_map(|death| {
            queued_defeated_owner_card_cleanup(
                pool,
                managers,
                death,
                &frame_path,
                state.defender_card_cleanup_owner(),
            )
        })
        .collect::<Vec<_>>();
    let mut summons_combatants = false;
    for emission in emission.ops {
        let skill::SkillEmissionOp {
            op,
            owner,
            consequence,
            frame_owner,
            frame_group,
        } = emission;
        let op = attach_buff_grant_relation(op, consequence);
        summons_combatants |= summon_entry::spawns_combatant(&op);
        match op {
            RuleOp::Skill(mut child) => {
                let after_current_action = child.start.waits_for_current_action()
                    || consequence == ConsequencePolicy::AfterHitCast;
                let mut child_execution =
                    SkillExecution::with_payment(context, child.action_payment.take());
                if !after_current_action {
                    child_execution.inherit_assassination_marks(&execution);
                }
                let mut queued = QueuedOp {
                    op: RuleOp::Skill(child),
                    trigger: SkillOpTrigger::Active,
                    skill_execution: Some(child_execution),
                    frame_path: None,
                    parent_path: Some(frame_path.clone()),
                    frame_group: None,
                    independent_parent_group: None,
                    frame_owner: None,
                    subscriber: subscriber.clone(),
                    caster_frame: None,
                };
                // Like manager follow-ups, wait for the enclosing action; with no
                // action in progress the cast runs now.
                match after_current_action
                    .then(|| active_skill_scope_path(&result.frames, &frame_path))
                    .flatten()
                    .filter(|action_path| state.action_in_progress(action_path))
                {
                    Some(action_path) => {
                        queued.parent_path = Some(action_path.clone());
                        if consequence == ConsequencePolicy::AfterHitCast && action_path == frame_path {
                            state.push_after_hit_cast(action_path, queued);
                        } else {
                            let caster = casting_reaction(&result.frames, &action_path, &frame_path);
                            state.push_after_action_cast(action_path, caster, queued);
                        }
                    }
                    None => outputs.push(queued),
                }
            }
            command if consequence == ConsequencePolicy::AfterHitCastCleanup
                && state.action_in_progress(&frame_path)
                && matches!(&command, RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Buff(
                    crate::engine::manager::buff::BuffCommand::ForceExpire(_)
                ))) =>
            {
                outputs.extend(state.bind_followup_cleanup(
                    &frame_path,
                    QueuedOp {
                        op: command,
                        trigger: trigger.clone(),
                        skill_execution: None,
                        frame_path: Some(frame_path.clone()),
                        parent_path: None,
                        frame_group: None,
                        independent_parent_group: None,
                        frame_owner: None,
                        subscriber: subscriber.clone(),
                        caster_frame: None,
                    },
                ));
            }
            command => outputs.push(match frame_owner {
                Some(frame_owner) => QueuedOp {
                    op: command,
                    trigger: trigger.clone(),
                    skill_execution: None,
                    frame_path: None,
                    parent_path: Some(frame_path.clone()),
                    frame_group,
                    independent_parent_group: None,
                    frame_owner: Some(frame_owner),
                    subscriber: subscriber.clone(),
                    caster_frame: None,
                },
                None => QueuedOp {
                    op: command,
                    trigger: trigger.clone(),
                    skill_execution: None,
                    frame_path: Some(if owner
                        == crate::engine::skill::behavior::registry::OutputOwner::ActionSkillReaction
                    {
                        let action_path = active_skill_scope_path(
                            &result.frames,
                            &frame_path,
                        )
                        .ok_or(DrainError::MissingActiveSkillContext)?;
                        let FrameOwner::Skill {
                            source_uid,
                            skill_id,
                            ..
                        } = owner_at_path(&result.frames, &frame_path)
                        else {
                            return Err(DrainError::MissingActiveSkillContext);
                        };
                        state.action_skill_reaction_frame(
                            &action_path,
                            *source_uid,
                            *skill_id,
                            &frame_path,
                        )
                    } else {
                        output_frame_path(owner, &frame_path)
                    }),
                    parent_path: None,
                    frame_group: None,
                    independent_parent_group: None,
                    frame_owner: None,
                    subscriber: subscriber.clone(),
                    caster_frame: None,
                },
            }),
        }
    }
    if let Some(continuation) = emission.continuation {
        outputs.push(QueuedOp {
            op: RuleOp::Skill(continuation),
            trigger,
            skill_execution: Some(execution),
            frame_path: Some(frame_path.clone()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: subscriber.clone(),
            caster_frame: None,
        });
    }
    if summons_combatants && managers.fight_version() == FightVersion::V7 && frame_path.len() > 1 {
        outputs.extend(summon_entry::completion(queue, &frame_path));
    }
    prepend(queue, outputs);

    Ok(())
}

fn admits_winner_non_attack_reaction_after_terminal(
    outcome: crate::engine::round::outcome::BattleOutcome,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    invocation: &crate::engine::skill::action::SkillInvocation,
    frame_owner: Option<&FrameOwner>,
    caster_frame: Option<&FrameOwner>,
) -> bool {
    frame_owner.is_none()
        && caster_frame.is_some()
        && outcome
            .winning_team()
            .is_some_and(|winner| pool.team_type(invocation.plan.source_uid) == Some(winner))
        && !catalog.is_attack(invocation.plan.skill_id)
        && targets_enemy(catalog.logic_request(invocation.plan.skill_id).code) == Some(false)
}
