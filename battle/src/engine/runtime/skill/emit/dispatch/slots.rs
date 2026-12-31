use super::*;
use crate::engine::fight::versions::FightVersion;
use crate::engine::{
    event::payload::BattleEvent,
    skill::target::request::{ALL_ENEMIES_TARGET_CODE, MAIN_ALLIES_TARGET_CODE},
};

pub(super) fn emit(
    invocation: &SkillInvocation,
    context: &EmissionContext<'_>,
    prepared: &mut Prepared<'_>,
    determinism: &mut RoundDeterminism,
    execution: &mut SkillExecution,
    mut outputs: Vec<SkillEmissionOp>,
) -> Result<ControlFlow<SkillEmission, SlotOutput>, SkillOpError> {
    let EmissionContext {
        managers,
        pool,
        catalog,
        trigger,
    } = *context;
    let Prepared {
        effect,
        active_phase,
        resume_slot,
        resume_target,
        source_team,
        has_row_damage,
        ..
    } = *prepared;
    let mut resume_targets = prepared.resume_targets.take();
    let mut fired_rules = Vec::new();
    let action_start_managers = execution.action_start_managers.clone();
    for (slot_index, slot) in effect.slots.iter().enumerate().skip(resume_slot) {
        if execution.immediate_source_death()
            && matches!(
                active_phase,
                Some(SkillPhase::AfterDamage | SkillPhase::HitPassives | SkillPhase::AfterHit)
            )
        {
            continue;
        }
        if !invocation.condition_slots.includes(slot_index) {
            continue;
        }
        let definition = behavior::registry::find(&slot.behavior).ok_or_else(|| {
            SkillOpError::UnregisteredBehavior {
                opcode: slot.behavior.spec.key.opcode,
                type_name: slot.behavior.spec.key.type_name.clone(),
            }
        })?;
        if !(definition.supports_slot)(slot) {
            return Err(SkillOpError::MissingBehaviorOp {
                skill_id: invocation.plan.skill_id,
                key: definition.key,
            });
        }
        let managers = if attack_modifier_reads_action_start(slot) {
            action_start_managers.as_deref().unwrap_or(managers)
        } else {
            managers
        };
        if active_phase.is_some() && definition.attack_modifier_only && slot.target_from_condition {
            continue;
        }
        if let Some(required_event) = definition.required_event {
            let SkillOpTrigger::Event(event) = trigger else {
                continue;
            };
            if !event
                .subscription_kinds()
                .any(|published| published == required_event)
            {
                continue;
            }
        }
        if let Some(phase) = active_phase {
            let routed_phases =
                slot.active_phases()
                    .map_err(|route| SkillOpError::UncompiledRoute {
                        skill_id: invocation.plan.skill_id,
                        route,
                    })?;
            if if routed_phases.is_empty() {
                slot.is_round_end_event_slot()
                    .map_err(|route| SkillOpError::UncompiledRoute {
                        skill_id: invocation.plan.skill_id,
                        route,
                    })?
                    || definition.phase != phase
                    || invocation.mode.completes_action()
                        && slot
                            .completion()
                            .map_err(|route| SkillOpError::UncompiledRoute {
                                skill_id: invocation.plan.skill_id,
                                route,
                            })?
                            .is_some()
            } else {
                !routed_phases.contains(&phase)
            } {
                continue;
            }
        }
        let (conditions, selected_event, condition_key) = match (invocation.condition_key, trigger)
        {
            (None, SkillOpTrigger::Active) => {
                let phase = invocation.phase.unwrap_or(SkillPhase::Immediate);
                let phase_driver = slot
                    .compiled_subscriptions()
                    .map_err(|route| SkillOpError::UncompiledRoute {
                        skill_id: invocation.plan.skill_id,
                        route,
                    })?
                    .into_iter()
                    .find(|key| {
                        key.event == crate::engine::event::kind::EventKind::SkillAction
                            && key.phase.is_none_or(|driver_phase| driver_phase == phase)
                    });
                let condition_key = phase_driver.as_ref().map(|driver| driver.definition);
                (
                    phase_driver.as_ref().map_or_else(
                        || slot.conditions.clone(),
                        |driver| satisfied_conditions(&slot.conditions, driver.definition),
                    ),
                    None,
                    condition_key,
                )
            }
            (None, SkillOpTrigger::Event(_)) => (slot.conditions.clone(), None, None),
            (Some(condition_key), SkillOpTrigger::Event(event)) => {
                let subscriptions = slot.compiled_subscriptions().map_err(|route| {
                    SkillOpError::UncompiledRoute {
                        skill_id: invocation.plan.skill_id,
                        route,
                    }
                })?;
                let Some(subscription) = subscriptions.iter().find(|key| {
                    key.definition == condition_key
                        && event
                            .subscription_kinds()
                            .any(|published| published == key.event)
                        && key.phase == invocation.phase
                }) else {
                    continue;
                };
                let conditions = if subscription.event.is_entry() {
                    slot.entry_conditions(&subscriptions, event)
                } else {
                    None
                };
                (
                    conditions
                        .unwrap_or_else(|| satisfied_conditions(&slot.conditions, condition_key)),
                    Some(event),
                    Some(condition_key),
                )
            }
            (condition_key, SkillOpTrigger::Setup { stage, priority }) => {
                let keys = slot
                    .compiled_setup_keys_for_owner(
                        *stage,
                        *priority,
                        managers.fight_version(),
                        Some(source_team),
                        invocation.passive_source,
                    )
                    .map_err(|route| SkillOpError::UncompiledRoute {
                        skill_id: invocation.plan.skill_id,
                        route,
                    })?;
                let Some(key) = keys
                    .into_iter()
                    .find(|key| condition_key.is_none_or(|expected| *key == expected))
                else {
                    continue;
                };
                (satisfied_conditions(&slot.conditions, key), None, Some(key))
            }
            _ => continue,
        };
        if condition_key
            .and_then(|condition_key| {
                crate::engine::skill::condition::registry::find_key(
                    condition_key.opcode,
                    condition_key.type_name,
                )
            })
            .is_some_and(|definition| {
                definition.skill_action_trigger.rejects_action(
                    execution.context.active_skill_is_attack,
                    execution.context.active_skill_mode,
                    managers
                        .entity
                        .passive_source(invocation.plan.source_uid, invocation.plan.skill_id),
                    execution.context.action_damage_amount,
                    execution.context.active_skill_id == invocation.plan.skill_id,
                ) || definition
                    .skill_action_trigger
                    .rejects_extra_skill(execution.context.extra_skill_kind)
            })
        {
            continue;
        }
        if condition_key.is_some_and(|_| {
            !managers.can_fire_rule(
                invocation.plan.source_uid,
                invocation.plan.skill_id,
                catalog.rule_limit_owner(invocation.plan.skill_id, slot_index),
                slot.limit,
                slot.round_limit,
            )
        }) {
            continue;
        }
        let ultimate_repeat = behavior::use_skill::ultimate_repeat::UltimateRepeat::from_slot(slot);
        if ultimate_repeat
            .as_ref()
            .is_some_and(|repeat| !repeat.accepts(selected_event))
        {
            continue;
        }
        let mut conditions = satisfied_card_enchants(&conditions, &invocation.card_enchants);
        if let Some(repeat) = &ultimate_repeat {
            conditions.retain(|condition| condition.opcode != repeat.random_opcode());
        }
        let mut condition_targets = if slot.conditions.is_empty()
            || crate::engine::skill::condition::query::uses_event_payload_only(&conditions)
        {
            Vec::new()
        } else {
            TargetResolver::resolve(
                &slot.condition_target,
                invocation.plan.skill_id,
                invocation.plan.source_uid,
                pool,
                determinism,
                Some(managers),
                execution.context,
            )
        };
        crate::engine::skill::condition::active_skill::include_assist_caster(
            &mut condition_targets,
            &slot.condition_target,
            &conditions,
            pool,
            invocation.plan.source_uid,
        );
        let behavior_target_order = if slot.target_from_condition {
            crate::engine::skill::condition::registry::behavior_target_order(&slot.conditions)
        } else {
            None
        };
        let per_target_conditions = slot.target_from_condition
            && crate::engine::skill::condition::registry::conditions_filter_behavior_targets(
                &conditions,
            );
        let repeats_per_behavior_target =
            crate::engine::skill::condition::recipient_buff_count::applies(
                &slot.condition_target,
                &conditions,
            ) || crate::engine::skill::condition::recipient_buff_count::applies_to_condition_target(
                slot.target_from_condition,
                &conditions,
            );
        let fire_count = if per_target_conditions || repeats_per_behavior_target {
            1
        } else if PooledMoxie::for_slot(slot, managers.fight_version()).is_some() {
            i32::from(selected_event.is_some_and(|event| {
                PooledMoxie::receives(event, invocation.plan.source_uid, pool)
            }))
        } else {
            let resource_count = selected_event
                .and_then(|event| resource_event(event, managers))
                .and_then(|event| {
                    resource_fire_count(
                        &slot.conditions,
                        invocation.plan.skill_id,
                        ResourceConditionContext {
                            event,
                            source_uid: invocation.plan.source_uid,
                            condition_targets: &condition_targets,
                            condition_target_code: slot.condition_target.code,
                            managers,
                            pool,
                            random_roll: None,
                        },
                        determinism,
                    )
                });
            resource_count.unwrap_or_else(|| {
                let mut context = execution.context;
                if let Some(random) =
                    crate::engine::skill::condition::query::find(&conditions, &|condition| {
                        crate::engine::skill::condition::query::is_random(condition)
                    })
                {
                    let deterministic_match = conditions
                        .iter()
                        .filter(|condition| {
                            !crate::engine::skill::condition::query::is_random(condition)
                        })
                        .all(|condition| {
                            conditions_match(
                                std::slice::from_ref(condition),
                                invocation.plan.source_uid,
                                &condition_targets,
                                Some(managers),
                                pool,
                                context,
                            )
                        });
                    if !deterministic_match {
                        return 0;
                    }
                    let roll = determinism.condition_random_roll(
                        invocation.plan.skill_id,
                        invocation.plan.source_uid,
                        random.opcode,
                    );
                    context.condition_random_roll = Some(
                        selected_event
                            .and_then(|event| match event {
                                BattleEvent::BuffFeatureTriggered(feature) => determinism
                                    .take_bullet_condition_roll(
                                        feature,
                                        invocation.plan,
                                        random.opcode,
                                        managers,
                                    ),
                                _ => None,
                            })
                            .or_else(|| {
                                selected_event
                                    .and_then(|event| event.skill_action_event())
                                    .and_then(|cast| {
                                        determinism
                                            .take_conduit_condition_roll(
                                                cast,
                                                invocation.plan,
                                                random.opcode,
                                            )
                                            .or_else(|| {
                                                determinism.take_previous_card_repeat_roll(
                                                    cast,
                                                    invocation.plan,
                                                    random.opcode,
                                                )
                                            })
                                    })
                            })
                            .unwrap_or(roll),
                    );
                }
                conditions_fire_count(
                    &conditions,
                    invocation.plan.source_uid,
                    &condition_targets,
                    Some(managers),
                    pool,
                    context,
                )
            })
        };
        let consumes_per_fire_count = condition_key
            .and_then(|key| {
                crate::engine::skill::condition::registry::find_key(key.opcode, key.type_name)
            })
            .is_some_and(
                crate::engine::skill::condition::registry::round_limit::consumes_per_fire_count,
            );
        let fire_count = (definition.resolve_fire_count)(
            behavior::registry::BehaviorFireCountContext {
                managers,
                source_team,
            },
            &slot.behavior,
            fire_count,
        );
        let fire_count = if consumes_per_fire_count {
            managers
                .remaining_round_rule_fires(
                    invocation.plan.source_uid,
                    invocation.plan.skill_id,
                    catalog.rule_limit_owner(invocation.plan.skill_id, slot_index),
                    slot.round_limit,
                )
                .map_or(fire_count, |remaining| fire_count.min(remaining))
        } else {
            fire_count
        };
        if fire_count <= 0 {
            continue;
        }
        if active_phase.is_some()
            && crate::engine::skill::rule::ownership::behavior_is_owned_by_buff_act(
                slot,
                invocation.plan.source_uid,
                managers,
            )
        {
            continue;
        }
        let consequence =
            if let Some(consequence) = followup_consequence(slot, active_phase, definition) {
                consequence
            } else {
                consequence_policy(
                    slot,
                    invocation,
                    trigger,
                    (managers.fight_version(), source_team),
                )?
            };
        let behavior_target_source = condition_key
            .and_then(|key| {
                crate::engine::skill::condition::registry::find_key(key.opcode, key.type_name)
            })
            .map(|definition| definition.behavior_target_source)
            .unwrap_or_default();
        let inherits_action_targets = !slot.target_from_condition
            && (slot.target.code == 0
                || crate::engine::skill::target::resolve::uses_active_attack_targets(
                    slot.target.code,
                ));
        let condition_uses_active_skill_targets = behavior_target_source
            .uses_active_skill_targets(inherits_action_targets)
            || crate::engine::skill::condition::registry::conditions_use_active_skill_targets(
                &conditions,
                inherits_action_targets
                    && (condition_key.is_none() || invocation.phase == Some(SkillPhase::AfterHit)),
            );
        let condition_uses_hit_targets = behavior_target_source
            == crate::engine::skill::condition::registry::BehaviorTargetSource::HitTargets
            || (behavior_target_source
                == crate::engine::skill::condition::registry::BehaviorTargetSource::Resolved
                && crate::engine::skill::condition::registry::conditions_use_hit_targets(
                    &conditions,
                ));
        let event_subject = (slot.target_from_condition
            && behavior_target_source
                == crate::engine::skill::condition::registry::BehaviorTargetSource::EventSubject
            && execution.context.runtime_target_uid != 0)
            .then_some(execution.context.runtime_target_uid);
        let child_skill_kind = condition_key
            .and_then(|condition_key| {
                crate::engine::skill::condition::registry::find_key(
                    condition_key.opcode,
                    condition_key.type_name,
                )
            })
            .and_then(|definition| definition.skill_action_trigger.child_skill_kind());
        let child_target_source = condition_key
            .and_then(|condition_key| {
                crate::engine::skill::condition::registry::find_key(
                    condition_key.opcode,
                    condition_key.type_name,
                )
            })
            .map(|definition| definition.child_target_source)
            .unwrap_or_default();
        let uses_action_targets = uses_action_targets(
            slot,
            condition_uses_active_skill_targets || condition_uses_hit_targets,
        );
        let uses_committed_hits = active_phase.is_some()
            && has_row_damage
            && condition_uses_hit_targets
            && (uses_action_targets
                || (definition.binds_primary_hits
                    && slot.target.code == ALL_ENEMIES_TARGET_CODE
                    && slot.target.raw.is_empty()
                    && managers.fight_version() == FightVersion::V7));
        let uses_attack_targets =
            crate::engine::skill::target::resolve::uses_active_attack_targets(slot.target.code)
                && selected_event.is_some_and(|event| {
                    event.skill_action_event().is_some_and(|action| {
                        matches!(
                            action.phase,
                            SkillPhase::AfterDamage
                                | SkillPhase::HitPassives
                                | SkillPhase::AfterHit
                        )
                    })
                });
        let event_targets = if (condition_uses_hit_targets || uses_attack_targets)
            && slot.target.code != SOURCE_TARGET_CODE
        {
            selected_event.and_then(active_skill_hit_targets)
        } else if condition_uses_active_skill_targets && uses_action_targets {
            selected_event.and_then(active_skill_targets)
        } else {
            None
        };
        let reactive_after_damage_attack_targets = condition_uses_active_skill_targets
            && event_targets.is_some()
            && selected_event.is_some_and(|event| {
                event.skill_action_event().is_some_and(|action| {
                    action.is_attack && action.phase == SkillPhase::AfterDamage
                })
            });
        let targets_are_hits = definition.target_emission_mode
            != behavior::registry::TargetEmissionMode::Owner
            && ((condition_uses_hit_targets && (event_targets.is_some() || uses_committed_hits))
                || (active_phase == Some(SkillPhase::AfterDamage)
                    && has_row_damage
                    && uses_action_targets));
        let uses_living_hits = (targets_are_hits
            && invocation.phase == Some(SkillPhase::AfterDamage))
            || (definition.target_emission_mode != behavior::registry::TargetEmissionMode::Owner
                && reactive_after_damage_attack_targets);
        let settles_each_target =
            definition.target_emission_mode == behavior::registry::TargetEmissionMode::EachSettled;
        let targets = if slot_index == resume_slot
            && let Some(saved_targets) = resume_targets.take()
        {
            saved_targets
        } else {
            let mut targets = if definition.target_emission_mode
                == behavior::registry::TargetEmissionMode::Owner
            {
                vec![invocation.plan.source_uid]
            } else if let Some(subject_uid) = event_subject {
                vec![subject_uid]
            } else if let Some(targets) = event_targets {
                targets.to_vec()
            } else if uses_committed_hits {
                execution.attacked_targets.clone()
            } else if active_phase.is_some()
                && uses_action_targets
                && let Some(targets) = execution.configured_targets.as_ref()
            {
                targets.clone()
            } else {
                behavior::use_skill::resolve_targets(
                    invocation.plan.skill_id,
                    invocation.plan.source_uid,
                    slot.target.code,
                    pool,
                    determinism,
                    &slot.behavior,
                )
                .unwrap_or_else(|| {
                    let mut targets = TargetResolver::resolve_behavior_target(
                        &slot.target,
                        invocation.plan,
                        pool,
                        determinism,
                        managers,
                        execution.context,
                    );
                    if !slot.target_from_condition
                        && slot.target.code == MAIN_ALLIES_TARGET_CODE
                        && matches!(selected_event, Some(BattleEvent::EntityDied(_)))
                    {
                        targets.retain(|uid| managers.hp.current(*uid) > 0);
                    }
                    // Each slot's own random-target draw uses one seeded choice, as the action draw does in setup.
                    if slot.target.code != execution.context.logic_target
                        && (crate::engine::skill::target::resolve::is_random_ally_by_rng(
                            slot.target.code,
                        ) || crate::engine::skill::target::resolve::is_random_enemy_by_rng(
                            slot.target.code,
                        ))
                    {
                        let _ = determinism.take_skill_target_choice(
                            invocation.plan.skill_id,
                            invocation.plan.source_uid,
                            slot.target.code,
                        );
                    }
                    targets
                })
            };
            if uses_living_hits && !settles_each_target {
                targets.retain(|target_uid| managers.hp.current(*target_uid) > 0);
            }
            if let Some(target_order) = behavior_target_order {
                TargetResolver::order_behavior_candidates(&mut targets, target_order, managers);
            }
            if per_target_conditions {
                targets.retain(|target_uid| {
                    conditions.iter().all(|condition| {
                        conditions_match(
                            std::slice::from_ref(condition),
                            invocation.plan.source_uid,
                            std::slice::from_ref(target_uid),
                            Some(managers),
                            pool,
                            execution.context,
                        )
                    })
                });
            }
            if let Some(repeat) = &ultimate_repeat
                && let Some(event) = selected_event
            {
                targets = repeat.select_targets(invocation.plan, event, targets, determinism);
            }
            if definition.target_emission_mode == behavior::registry::TargetEmissionMode::Once {
                targets.truncate(1);
            }
            targets
        };
        super::super::trace::targets(
            invocation,
            slot,
            trigger,
            execution.context,
            managers,
            pool,
            &targets,
        );
        let action_receipts = selected_event
            .map(BattleEvent::share_action_receipts)
            .filter(|receipts| {
                !receipts.is_empty()
                    && crate::engine::skill::condition::registry::conditions_repeat_per_share_recipient(
                        &conditions,
                    )
            });
        let outputs_before = outputs.len();
        let target_count = targets.len();
        let target_start = if slot_index == resume_slot {
            resume_target
        } else {
            0
        };
        for target_index in target_start..target_count {
            let target_uid = targets[target_index];
            if settles_each_target && target_uid != 0 && managers.hp.current(target_uid) <= 0 {
                continue;
            }
            let target_outputs_before = outputs.len();
            if !has_row_damage && target_uid != 0 {
                execution.primary_target_uid.get_or_insert(target_uid);
            }
            let fire_count = if repeats_per_behavior_target {
                (definition.resolve_fire_count)(
                    behavior::registry::BehaviorFireCountContext {
                        managers,
                        source_team,
                    },
                    &slot.behavior,
                    conditions_fire_count(
                        &conditions,
                        invocation.plan.source_uid,
                        std::slice::from_ref(&target_uid),
                        Some(managers),
                        pool,
                        execution.context,
                    ),
                )
            } else {
                action_receipts.map_or(fire_count, |receipts| {
                    let mut context = execution.context;
                    context.damage_shared_count = receipts
                        .iter()
                        .find(|receipt| receipt.uid == target_uid)
                        .map_or(0, |receipt| receipt.action_count);
                    (definition.resolve_fire_count)(
                        behavior::registry::BehaviorFireCountContext {
                            managers,
                            source_team,
                        },
                        &slot.behavior,
                        conditions_fire_count(
                            &conditions,
                            invocation.plan.source_uid,
                            &condition_targets,
                            Some(managers),
                            pool,
                            context,
                        ),
                    )
                })
            };
            if repeats_per_behavior_target && fire_count <= 0 {
                continue;
            }
            let (emissions, transfer_count) = match definition.fire_count_mode {
                behavior::registry::FireCountMode::Repeat => (fire_count, 1),
                behavior::registry::FireCountMode::Transfer => (1, fire_count),
            };
            for _ in 0..emissions {
                if !matches!(trigger, SkillOpTrigger::Event(_)) {
                    execution.context.active_skill_primary_target = execution.primary_target_uid;
                }
                let mut behavior_ops = behavior::registry::emit_runtime_ops(
                    definition,
                    BehaviorOpContext {
                        source_uid: invocation.plan.source_uid,
                        source_team,
                        target_uid,
                        active_skill_id: invocation.plan.skill_id,
                        transfer_count,
                        event: selected_event,
                        managers,
                        pool,
                        determinism,
                        modifiers: &mut execution.modifiers,
                        target: &mut execution.context,
                    },
                    slot,
                    catalog,
                    condition_key,
                )
                .ok_or(SkillOpError::MissingBehaviorOp {
                    skill_id: invocation.plan.skill_id,
                    key: definition.key,
                })?;
                use crate::engine::skill::condition::registry::ChildTargetSource;
                let child_target = match child_target_source {
                    ChildTargetSource::Behavior => None,
                    ChildTargetSource::Event => selected_event.and_then(|event| event.target_uid()),
                    ChildTargetSource::MoxieSpender => {
                        selected_event.and_then(|event| event.moxie_spender())
                    }
                };
                if let Some(target_uid) = child_target {
                    for op in &mut behavior_ops {
                        if let RuleOp::Skill(child) = op {
                            child.target = SkillTarget::Explicit(target_uid);
                        }
                    }
                }
                outputs.extend(behavior_ops.into_iter().enumerate().map(|(index, op)| {
                    let owner = (definition.output_owner_for)(&slot.behavior, &op, index)
                        .unwrap_or(definition.output_owner)
                        .resolve(
                            match trigger {
                                SkillOpTrigger::Event(event) => Some(event.kind()),
                                _ => None,
                            },
                            matches!(trigger, SkillOpTrigger::Setup { .. }),
                        );
                    SkillEmissionOp {
                        op,
                        owner,
                        consequence,
                        frame_owner: None,
                        frame_group: None,
                    }
                }));
            }
            if settles_each_target
                && outputs.len() > target_outputs_before
                && target_index + 1 < target_count
            {
                if let Some(child_skill_kind) = child_skill_kind {
                    for emission in outputs.iter_mut().skip(target_outputs_before) {
                        if let RuleOp::Skill(child) = &mut emission.op {
                            child.extra_skill_kind = Some(child_skill_kind);
                        }
                    }
                }
                execution.resume_slot = slot_index;
                execution.resume_target = target_index + 1;
                execution.resume_targets = Some(targets);
                let mut continuation = invocation.clone();
                continuation.phase = active_phase.or(invocation.phase);
                continuation.additional_moxie = execution.context.additional_moxie;
                return Ok(ControlFlow::Break(SkillEmission {
                    ops: outputs,
                    fired_rules,
                    continuation: Some(continuation),
                    target_uid: execution.primary_target_uid,
                }));
            }
        }
        if let Some(child_skill_kind) = child_skill_kind {
            for emission in outputs.iter_mut().skip(outputs_before) {
                if let RuleOp::Skill(child) = &mut emission.op {
                    child.extra_skill_kind = Some(child_skill_kind);
                }
            }
        }
        if let Some(condition_key) = condition_key
            && (outputs.len() > outputs_before
                || crate::engine::skill::condition::registry::find_key(
                    condition_key.opcode,
                    condition_key.type_name,
                )
                .is_some_and(|definition| definition.shows_empty_cast))
        {
            fired_rules.push(super::super::FiredRule {
                slot_index,
                condition_key,
                count: if consumes_per_fire_count {
                    fire_count
                } else {
                    1
                },
            });
        }
        if outputs.len() == outputs_before {
            continue;
        }
        let observes_committed_slot = match active_phase {
            Some(phase) => later_condition_runs_in_phase(
                &effect.slots[slot_index + 1..],
                phase,
                invocation.plan.skill_id,
            )?,
            None => false,
        };
        if invocation.condition_slots.settles_before_next(slot_index) || observes_committed_slot {
            if let Some(phase) = active_phase
                && execution.action_start_managers.is_none()
                && later_attack_modifier_runs_in_phase(
                    &effect.slots[slot_index + 1..],
                    phase,
                    invocation.plan.skill_id,
                )?
            {
                execution.action_start_managers = Some(std::sync::Arc::new(managers.clone()));
            }
            execution.resume_slot = slot_index + 1;
            let mut continuation = invocation.clone();
            continuation.phase = active_phase.or(invocation.phase);
            continuation.additional_moxie = execution.context.additional_moxie;
            return Ok(ControlFlow::Break(SkillEmission {
                ops: outputs,
                fired_rules,
                continuation: Some(continuation),
                target_uid: execution.primary_target_uid,
            }));
        }
    }
    Ok(ControlFlow::Continue(SlotOutput {
        ops: outputs,
        fired_rules,
    }))
}

fn later_condition_runs_in_phase(
    slots: &[SkillEffectSlot],
    phase: SkillPhase,
    skill_id: i32,
) -> Result<bool, SkillOpError> {
    for slot in slots.iter().filter(|slot| !slot.conditions.is_empty()) {
        if slot_runs_in_phase(slot, phase, skill_id)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn followup_consequence(
    slot: &SkillEffectSlot,
    phase: Option<SkillPhase>,
    definition: &crate::engine::skill::behavior::registry::BehaviorDefinition,
) -> Option<ConsequencePolicy> {
    use crate::engine::skill::condition::registry::AFTER_ATTACK_KEY;

    let [condition] = slot.conditions.as_slice() else {
        return None;
    };
    if phase != Some(SkillPhase::AfterHit)
        || (condition.opcode != AFTER_ATTACK_KEY.opcode
            || condition.type_name != AFTER_ATTACK_KEY.type_name)
    {
        return None;
    }
    definition.after_hit_consequence
}

fn consequence_policy(
    slot: &SkillEffectSlot,
    invocation: &SkillInvocation,
    trigger: &SkillOpTrigger,
    setup_owner: (FightVersion, i32),
) -> Result<ConsequencePolicy, SkillOpError> {
    let Some(condition_key) = invocation.condition_key else {
        return Ok(ConsequencePolicy::Default);
    };
    let route = slot
        .compiled_route
        .as_ref()
        .map_err(|route| SkillOpError::UncompiledRoute {
            skill_id: invocation.plan.skill_id,
            route: route.clone(),
        })?;
    let matches_driver = match trigger {
        SkillOpTrigger::Event(event) => route.branches.iter().any(|branch| {
            matches!(
                branch.driver,
                Some(ConditionDriver::Trigger(driver))
                    if driver.key == condition_key
                        && driver.event == event.kind()
                        && driver.phase == invocation.phase
            )
        }),
        SkillOpTrigger::Setup { stage, priority } => route
            .setup_drivers(*stage, *priority, Some(setup_owner))
            .any(|key| key == condition_key),
        _ => false,
    };
    if !matches_driver {
        return Ok(ConsequencePolicy::Default);
    }
    Ok(crate::engine::skill::condition::registry::find_key(
        condition_key.opcode,
        condition_key.type_name,
    )
    .map(|definition| definition.consequence)
    .unwrap_or_default())
}
