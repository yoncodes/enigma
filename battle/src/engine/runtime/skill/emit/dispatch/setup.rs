use super::*;

pub(super) fn prepare<'a>(
    invocation: &mut SkillInvocation,
    context: &EmissionContext<'a>,
    determinism: &mut RoundDeterminism,
    execution: &mut SkillExecution,
) -> Result<ControlFlow<SkillEmission, (Prepared<'a>, Vec<SkillEmissionOp>)>, SkillOpError> {
    let EmissionContext {
        managers,
        pool,
        catalog,
        trigger,
    } = *context;
    invocation.extra_skill_kind = invocation.extra_skill_kind.or_else(|| {
        managers
            .entity
            .skill_kind(invocation.plan.source_uid, invocation.plan.skill_id)
            .or_else(|| {
                crate::engine::skill::condition::extra::skill_kind_from_is_extra(
                    catalog.extra_kind(invocation.plan.skill_id),
                )
            })
    });
    let effect_skill_id = invocation.plan.skill_id;
    let issues = catalog.issues(effect_skill_id);
    for issue in issues.iter().filter(|issue| {
        issue.reason == crate::engine::skill::effect::catalog::RuleIssueReason::UnsupportedBehavior
    }) {
        tracing::warn!(
            target: LOG_TARGET,
            skill_id = invocation.plan.skill_id,
            effect_id = issue.effect_id,
            slot = issue.slot,
            opcode = issue.opcode,
            type_name = issue.type_name,
            "skipping unsupported skill behavior"
        );
    }
    // Unknown mechanics are intentionally fail-open so incomplete content cannot abort the
    // client session. Broken or missing config remains fatal.
    let blocking_issues = issues
        .iter()
        .filter(|issue| issue.reason.is_blocking())
        .cloned()
        .collect::<Vec<_>>();
    if !blocking_issues.is_empty() {
        return Err(SkillOpError::InvalidSkillDefinition {
            skill_id: invocation.plan.skill_id,
            issues: blocking_issues,
        });
    }
    let effect = catalog
        .get(effect_skill_id)
        .ok_or(SkillOpError::MissingSkill(effect_skill_id))?;
    let has_row_damage = effect.has_row_damage(catalog.damage_rate(effect_skill_id));
    execution.context.target_observed_extra_action =
        invocation.target_observed_extra_action.unwrap_or(
            invocation.extra_skill_kind
                == Some(crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction),
        );
    invocation.mode = action_mode(invocation.mode, invocation.extra_skill_kind);
    if invocation.mode.publishes_completion() {
        execution.judged_rank.get_or_insert_with(|| {
            crate::engine::skill::buff_act::rank_judgment::rank(managers, invocation.plan)
        });
    }
    if (invocation.condition_key.is_some()
        || invocation.condition_slots != crate::engine::skill::action::ConditionSlots::All)
        && matches!(trigger, SkillOpTrigger::Active)
    {
        return Err(SkillOpError::MissingTriggerContext(
            invocation
                .condition_key
                .map(|key| key.opcode)
                .unwrap_or_default(),
        ));
    }

    execution.context.active_skill_id = invocation.plan.skill_id;
    execution.context.red_or_blue_counts = invocation.red_or_blue_counts;
    execution.context.active_skill_passive_source = invocation.passive_source;
    execution.context.active_skill_source_uid = invocation.plan.source_uid;
    if matches!(trigger, SkillOpTrigger::Active) {
        execution.context.active_skill_is_attack = catalog.is_attack(effect_skill_id);
        if execution.context.active_skill_is_attack {
            execution.opening_target_buffs.get_or_insert_with(|| {
                behavior::rate::OpeningTargetBuffs::capture(
                    invocation.plan.source_uid,
                    catalog,
                    managers,
                    pool,
                )
            });
        }
    }
    execution
        .context
        .action_start_ex_point
        .get_or_insert_with(|| managers.ex_point.get(invocation.plan.source_uid));
    execution.context.action_start_hp.get_or_insert_with(|| {
        let hp = managers.hp.get(invocation.plan.source_uid);
        (hp.current, hp.max)
    });
    if invocation.card_index > 0 {
        execution.context.active_card_index = invocation.card_index;
    }
    if let Some(recorded) = invocation.recorded_skill {
        execution.context.recorded_skill_id = recorded.skill_id;
        execution.context.recorded_skill_source_uid = recorded.source_uid;
    }
    execution.context.logic_target = match invocation.target {
        SkillTarget::LogicRule(code) => code,
        _ => catalog.logic_target(effect_skill_id),
    };
    execution.context.damage_target_count_kind = managers
        .catalog()
        .damage_target_count_kind(execution.context.logic_target);
    execution.context.extra_skill_kind = invocation
        .extra_skill_kind
        .map(|kind| kind.id())
        .unwrap_or_else(|| catalog.extra_kind(invocation.plan.skill_id));
    if matches!(
        invocation.mode,
        crate::engine::skill::action::SkillExecutionMode::NoAct
            | crate::engine::skill::action::SkillExecutionMode::Direct
            | crate::engine::skill::action::SkillExecutionMode::ExtraRound
            | crate::engine::skill::action::SkillExecutionMode::Active
            | crate::engine::skill::action::SkillExecutionMode::Synchronization
            | crate::engine::skill::action::SkillExecutionMode::DirectBig
            | crate::engine::skill::action::SkillExecutionMode::Device
            | crate::engine::skill::action::SkillExecutionMode::DeviceCard
    ) {
        execution.context.active_skill_mode = invocation.mode;
        execution.context.active_skill_is_attack = catalog.is_attack(effect_skill_id);
        if invocation.mode == crate::engine::skill::action::SkillExecutionMode::Direct
            || (matches!(trigger, SkillOpTrigger::Active) && invocation.card_index > 0)
        {
            execution.context.active_skill_slot = pool.skill_slot(
                managers,
                invocation.plan.source_uid,
                invocation.plan.skill_id,
            );
            execution.context.active_skill_rank =
                managers.catalog().skill_rank(invocation.plan.skill_id);
            execution.context.judged_skill_rank = (execution.context.active_skill_rank == 0)
                .then(|| {
                    crate::engine::skill::buff_act::ultimate_rank::for_skill(
                        managers,
                        invocation.plan.source_uid,
                        invocation.plan.skill_id,
                    )
                })
                .flatten();
            // "SkillType" conditions read the skill's target kind: 1-target (1) or mass (2).
            execution.context.active_skill_type = execution.context.damage_target_count_kind;
            execution.context.active_skill_effect_tag = catalog.effect_tag(effect_skill_id);
        }
        if let Some(slot) = conduit_action_slot(invocation, managers) {
            execution.context.active_skill_slot = slot;
        }
        execution.context.additional_moxie = invocation.additional_moxie;
        execution.context.direct_skill_body = true;
    }
    execution.context.card_selected_target_uid = match invocation.target {
        SkillTarget::Explicit(uid)
            if matches!(trigger, SkillOpTrigger::Active) && invocation.card_index > 0 =>
        {
            uid
        }
        _ => 0,
    };
    if let SkillTarget::Explicit(uid) = invocation.target
        && !execution.configured_targets_exclude(uid)
    {
        execution.context.runtime_target_uid = uid;
        execution.primary_target_uid.get_or_insert(uid);
        execution.record_targets([uid]);
    }
    if let SkillOpTrigger::Event(event) = trigger {
        apply_event_context(managers, catalog, &mut execution.context, event);
    } else {
        execution.context.action_order = if matches!(trigger, SkillOpTrigger::Active) {
            managers
                .action_order
                .order_for(
                    invocation.plan.source_uid,
                    invocation.plan.skill_id,
                    invocation.card_index,
                    invocation.mode,
                )
                .unwrap_or_default()
        } else {
            0
        };
        execution.context.action_hit_target_count = matches!(trigger, SkillOpTrigger::Active)
            .then_some(execution.attacked_targets.len() as i32);
        execution.context.main_burn_overflow =
            crate::engine::skill::action::main_burn_overflow(&execution.buff_additions);
    }
    let source_team =
        pool.team_type(invocation.plan.source_uid)
            .ok_or(SkillOpError::MissingSourceEntity(
                invocation.plan.source_uid,
            ))?;
    execution.sync_team_injury_count(managers.injury.team_count(source_team));
    let blood_pool = managers
        .gauge
        .get(crate::engine::mechanic::bloodtithe::rule::key(source_team));
    execution.context.blood_pool_value = blood_pool.map(|state| state.current).unwrap_or_default();
    execution.context.blood_pool_max = blood_pool.and_then(|state| state.max).unwrap_or_default();
    let lingering_glow_key = crate::engine::mechanic::lingering_glow::key(source_team);
    execution.context.heat_scale_value = managers
        .gauge
        .get(lingering_glow_key)
        .map(|state| state.current)
        .unwrap_or_default();
    execution.context.heat_scale_raw_value = managers
        .gauge
        .raw_value(lingering_glow_key)
        .unwrap_or_else(|| execution.context.heat_scale_value.saturating_mul(1000));
    let mut outputs = Vec::new();
    let resume_slot = std::mem::take(&mut execution.resume_slot);
    let resume_target = std::mem::take(&mut execution.resume_target);
    let resume_targets = execution.resume_targets.take();
    let active_phase = if matches!(trigger, SkillOpTrigger::Active) {
        let has_source_opening_subscriber = invocation.phase.is_none()
            && crate::engine::skill::subscriber::for_compiled_events(
                pool,
                managers,
                catalog,
                [crate::engine::event::kind::EventKind::SkillAction],
            )?
            .skills
            .iter()
            .any(|subscriber| subscriber.key.phase == Some(SkillPhase::SourceOpening));
        Some(match invocation.phase {
            Some(phase) => phase,
            None if (!execution.has_assist_payment()
                && managers
                    .card
                    .is_assist_action(invocation.plan.source_uid, invocation.card_index)
                && managers
                    .assist_cooldown
                    .starts_on_cast(invocation.plan.source_uid))
                || has_source_opening_subscriber
                || skill_runs_in_phase(
                    &effect.slots,
                    SkillPhase::SourceOpening,
                    invocation.plan.skill_id,
                )? =>
            {
                SkillPhase::SourceOpening
            }
            None => SkillPhase::Immediate,
        })
    } else {
        None
    };
    let resuming_phase = resume_slot > 0
        || resume_target > 0
        || (active_phase == Some(SkillPhase::Immediate) && execution.effect_started);
    if !resuming_phase
        && matches!(
            active_phase,
            Some(
                crate::engine::skill::action::SkillPhase::SourceOpening
                    | crate::engine::skill::action::SkillPhase::Immediate
            )
        )
        && execution.configured_targets.is_none()
    {
        let configured;
        let request = if let SkillTarget::LogicRule(code) = invocation.target {
            configured = TargetRequest {
                code,
                raw: Vec::new(),
            };
            &configured
        } else {
            catalog.logic_request(effect_skill_id)
        };
        let routes_configured_damage = effect
            .slots
            .iter()
            .any(|slot| behavior::routes_configured_damage(&slot.behavior));
        let needs_action_targets = effect.slots.iter().any(|slot| {
            uses_action_targets(
                slot,
                crate::engine::skill::condition::registry::conditions_use_active_skill_targets(
                    &slot.conditions,
                    false,
                ),
            )
        });
        let defers_configured_targets = routes_configured_damage && !needs_action_targets;
        let configured_targets = if defers_configured_targets {
            Vec::new()
        } else {
            if let Some(observed) = execution.conduit_aim.take()
                && execution.context.active_skill_is_attack
                && request.code == crate::engine::skill::target::request::ALL_ENEMIES_TARGET_CODE
                && request.raw.is_empty()
                && let Some(aim) = observed.target(
                    pool.enemies(invocation.plan.source_uid, true)
                        .iter()
                        .map(|enemy| enemy.uid),
                )
            {
                execution.context.runtime_target_uid = aim;
            }
            TargetResolver::resolve_action_targets(
                request,
                invocation.plan.skill_id,
                invocation.plan.source_uid,
                pool,
                determinism,
                Some(managers),
                execution.context,
            )
        };
        if !defers_configured_targets
            && execution.context.logic_target != SOURCE_TARGET_CODE
            && let SkillTarget::Explicit(selected) = invocation.target
            && !configured_targets.contains(&selected)
        {
            execution.primary_target_uid = None;
            execution.affected_targets.clear();
        }
        let _ = determinism.take_skill_target_choice(
            invocation.plan.skill_id,
            invocation.plan.source_uid,
            request.code,
        );
        execution.additional_damage_targets =
            selected_target_order(invocation.target, &configured_targets);
        if let Some(&main_target) = configured_targets.first() {
            execution.context.runtime_target_uid = main_target;
            execution.primary_target_uid.get_or_insert(main_target);
        }
        execution.record_targets(configured_targets.iter().copied());
        execution.configured_targets = Some(configured_targets);
    }
    if !resuming_phase && active_phase == Some(SkillPhase::Immediate) {
        if let Some(modifier) = invocation.rate_modifier {
            execution.modifiers.rates.push(modifier);
        }
        execution.modifiers.attack_attributes.extend(
            crate::engine::skill::buff_act::use_skill_modifier::attribute_deltas(
                managers,
                invocation.plan.source_uid,
                invocation.mode,
            ),
        );
        execution.modifiers.rates.extend(
            crate::engine::skill::buff_act::attack_skill_rate_up::rate_modifiers(
                managers,
                invocation,
                catalog.is_big_skill(invocation.plan.skill_id),
                execution.context.runtime_target_uid,
                execution.judged_rank,
            ),
        );
        if has_row_damage
            && !execution.opening_effects_emitted
            && let Some(op) = behavior::rate::consume_team_injury_count(
                &mut execution.modifiers,
                invocation.plan,
                source_team,
                behavior::rate::RateRuntime {
                    effects: catalog,
                    managers,
                    pool,
                    context: execution.context,
                },
                determinism,
            )
        {
            outputs.push(SkillEmissionOp {
                op,
                owner: behavior::registry::OutputOwner::Skill,
                consequence: ConsequencePolicy::Default,
                frame_owner: None,
                frame_group: None,
            });
        }
        plan::snapshot_action_start_damage_state(managers, catalog, effect_skill_id, execution)?;
        // The caster's and its targets' reactions to the action starting run before its own effects.
        let effect_started_owners = std::iter::once(invocation.plan.source_uid)
            .chain(execution.affected_targets.iter().copied())
            .collect::<Vec<_>>();
        let effect_started_subscribers =
            crate::engine::skill::subscriber::for_compiled_owner_events(
                pool,
                managers,
                catalog,
                [crate::engine::event::kind::EventKind::SkillEffectStarted],
                &effect_started_owners,
            )
            .map_err(SkillOpError::from)?;
        if !effect_started_subscribers.skills.is_empty()
            || !effect_started_subscribers.buff_acts.is_empty()
        {
            let hand_settlement = invocation.action_hand_settlement.take();
            outputs.push(effect_started_op(
                invocation,
                managers,
                catalog,
                pool,
                execution,
                hand_settlement,
            ));
            execution.effect_started = true;
            let mut continuation = invocation.clone();
            continuation.phase = active_phase;
            return Ok(ControlFlow::Break(SkillEmission {
                ops: outputs,
                fired_rules: Vec::new(),
                continuation: Some(continuation),
                target_uid: execution.primary_target_uid,
            }));
        }
    }
    if (active_phase == Some(SkillPhase::Immediate) || matches!(trigger, SkillOpTrigger::Event(_)))
        && let Some(origin) = invocation.action_hand_settlement.take()
    {
        outputs.push(SkillEmissionOp {
            op: RuleOp::ActionHandSettlement { origin },
            owner: behavior::registry::OutputOwner::Skill,
            consequence: ConsequencePolicy::Default,
            frame_owner: None,
            frame_group: None,
        });
    }
    let has_healing = effect.slots.iter().any(|slot| {
        behavior::registry::find(&slot.behavior).is_some_and(|definition| definition.heals)
    });
    if (active_phase == Some(SkillPhase::Immediate) || matches!(trigger, SkillOpTrigger::Event(_)))
        && has_healing
        && !execution.healing_modifiers_collected
    {
        execution.healing_modifiers_collected = true;
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        behavior::rate::emit_active_target_attack_attributes(
            &mut modifiers,
            invocation.plan.source_uid,
            effect_skill_id,
            invocation.plan.skill_id,
            behavior::rate::RateRuntime {
                effects: catalog,
                managers,
                pool,
                context: execution.context,
            },
            determinism,
        );
        let passive_skills = pool
            .entity(invocation.plan.source_uid)
            .map(|entity| entity.passive_skills.as_slice())
            .unwrap_or_default();
        behavior::rate::emit_passive_attack_attributes(
            &mut modifiers,
            invocation.plan.source_uid,
            invocation.plan.skill_id,
            passive_skills,
            behavior::rate::RateRuntime {
                effects: catalog,
                managers,
                pool,
                context: execution.context,
            },
            determinism,
        );
        execution.modifiers.attack_attributes.extend(
            modifiers
                .attack_attributes
                .into_iter()
                .filter(|(attr, _)| *attr == crate::engine::entity::attr::AttrId::HealingDone),
        );
    }
    // An extra action's Force Field Eureka cost and forced crit open the action, before its own
    // effects; other additional-damage activations follow those effects.
    if active_phase == Some(SkillPhase::Immediate) && !execution.opening_effects_emitted {
        execution.opening_effects_emitted = true;
        let has_origin_damage = effect.slots.iter().any(|slot| {
            matches!(
                slot.behavior.spec.kind,
                behavior::classify::BehaviorKind::OriginDamage
                    | behavior::classify::BehaviorKind::OriginDamageCanCrit
            )
        });
        let mut deferred_enlightenment_depletions = Vec::new();
        if has_origin_damage {
            let (bonus, frames) =
                crate::engine::skill::buff_act::real_hurt_rate_by_origin_dmg::collect_and_consume(
                    managers,
                    invocation.plan.source_uid,
                );
            execution.modifiers.origin_damage_rate_bonus = execution
                .modifiers
                .origin_damage_rate_bonus
                .saturating_add(bonus);
            for bonus in frames {
                let frame_group = bonus
                    .share_frame
                    .then(|| std::rc::Rc::new(std::cell::RefCell::new(None)));
                outputs.push(SkillEmissionOp {
                    op: bonus.marker,
                    owner: behavior::registry::OutputOwner::Skill,
                    consequence: ConsequencePolicy::Default,
                    frame_owner: Some(bonus.frame_owner.clone()),
                    frame_group: frame_group.clone(),
                });
                let consume_op = SkillEmissionOp {
                    op: bonus.consume,
                    owner: behavior::registry::OutputOwner::Skill,
                    consequence: ConsequencePolicy::Default,
                    frame_owner: Some(bonus.frame_owner),
                    frame_group,
                };
                if bonus.share_frame {
                    outputs.push(consume_op);
                } else {
                    deferred_enlightenment_depletions.push(consume_op);
                }
            }
        }
        for activation in plan::LinkedDamagePlan::activations(invocation, managers, execution) {
            if has_row_damage && activation.pays_extra_action_cost {
                outputs.extend(emit_additional_damage_activation(
                    invocation, execution, activation,
                ));
            }
        }
        outputs.extend(deferred_enlightenment_depletions);
        if has_row_damage && plan::forces_critical(invocation, managers, execution) {
            let mut marker = crate::engine::skill::rule::output::EffectMarker::new(
                invocation.plan.source_uid,
                sonettobuf::effect_type_enum::EffectType::Mustcrit as i32,
                0,
                0,
            );
            marker.reserve_id = execution.primary_target_uid;
            outputs.push(SkillEmissionOp {
                op: RuleOp::EffectMarker(marker),
                owner: behavior::registry::OutputOwner::Skill,
                consequence: ConsequencePolicy::Default,
                frame_owner: None,
                frame_group: None,
            });
        }
    }
    if !resuming_phase
        && active_phase == Some(SkillPhase::Damage)
        && has_row_damage
        && execution.planned_crits.is_none()
    {
        plan::plan_crits(
            invocation,
            managers,
            pool,
            catalog,
            effect_skill_id,
            determinism,
            execution,
        );
    }
    if !resuming_phase && active_phase == Some(SkillPhase::AdditionalDamage) {
        let runtime_pool = pool.runtime_view(managers);
        for batch in execution.take_additional_damage() {
            let hits: Vec<crate::engine::manager::hp::LinkedHit> = batch
                .hits
                .into_iter()
                .filter_map(|hit| hit.resolve(&runtime_pool, managers))
                .collect();
            let batch_executed = hits
                .iter()
                .any(|hit| managers.hp.current(hit.target_uid) > 0);
            if !hits.is_empty() {
                if batch_executed && let Some(buff_id) = batch.remove_buff_id {
                    let (feature, _) =
                        crate::engine::skill::buff_act::additional_damage::configured(
                            managers.catalog(),
                            buff_id,
                            invocation.plan.source_uid,
                            invocation.plan.source_uid,
                        )
                        .ok_or(SkillOpError::MissingAdditionalDamageBuff(buff_id))?;
                    let origin = crate::engine::skill::buff_act::feature_command_origin(&feature)
                        .ok_or(SkillOpError::MissingAdditionalDamageBuff(buff_id))?;
                    outputs.push(SkillEmissionOp {
                        op: RuleOp::Command(BattleCommand::LinkedDamageWithDeactivation(
                            crate::engine::skill::rule::output::LinkedDamageWithDeactivation {
                                hits,
                                deactivate:
                                    crate::engine::skill::rule::output::CastLocalDamageDeactivation {
                                        remove: BuffRemove {
                                            origin,
                                            target_uid: invocation.plan.source_uid,
                                            selector: BuffRemoveSelector::ExactId(buff_id),
                                        },
                                        owner_uid: feature.owner_uid,
                                        source_uid: feature.source_uid,
                                        buff_uid: feature.buff_uid,
                                        buff_id: feature.buff_id,
                                    },
                            },
                        )),
                        owner: behavior::registry::OutputOwner::Skill,
                        consequence: ConsequencePolicy::Default,
                        frame_owner: None,
                        frame_group: None,
                    });
                } else {
                    outputs.push(SkillEmissionOp {
                        op: RuleOp::Command(BattleCommand::LinkedDamage(hits)),
                        owner: behavior::registry::OutputOwner::Skill,
                        consequence: ConsequencePolicy::Default,
                        frame_owner: None,
                        frame_group: None,
                    });
                }
            }
        }
    }
    Ok(ControlFlow::Continue((
        Prepared {
            effect,
            effect_skill_id,
            active_phase,
            resume_slot,
            resume_target,
            resume_targets,
            source_team,
            has_row_damage,
        },
        outputs,
    )))
}

fn selected_target_order(target: SkillTarget, configured_targets: &[i64]) -> Option<Vec<i64>> {
    let SkillTarget::Explicit(selected) = target else {
        return None;
    };
    let index = configured_targets
        .iter()
        .position(|target_uid| *target_uid == selected)?;
    if index == 0 {
        return None;
    }
    let mut targets = configured_targets.to_vec();
    targets.swap(0, index);
    Some(targets)
}
