use super::*;

/// Reports config reachability and exact support gaps without executing rules.
/// Diagnostics cannot make unsupported configuration runnable.
pub(crate) fn scan_closure(
    db: &config::GameDB,
    battle_catalog: battle::catalog::BattleCatalog,
    catalog: &mut SkillEffectCatalog,
    skills: &mut VecDeque<Pending>,
    buffs: &mut VecDeque<Pending>,
    report: &mut Report,
) {
    while !skills.is_empty() || !buffs.is_empty() {
        while let Some(pending) = skills.pop_front() {
            catalog.extend_roots(db, [pending.id], []);
            scan_skill(db, catalog, pending, skills, buffs, report);
        }
        while let Some(pending) = buffs.pop_front() {
            scan_buff(db, battle_catalog, pending, skills, buffs, report);
        }
    }
}

fn scan_skill(
    db: &config::GameDB,
    catalog: &SkillEffectCatalog,
    pending: Pending,
    skills: &mut VecDeque<Pending>,
    buffs: &mut VecDeque<Pending>,
    report: &mut Report,
) {
    if pending.id == 0 || !report.checked_skills.insert(pending.id) {
        return;
    }
    let Some(skill) = db.skill.get(pending.id) else {
        report.error(format!(
            "MissingSkill path={} skill={}",
            pending.path, pending.id
        ));
        return;
    };
    let skill_name = localized(db, &skill.name);
    let skill_label = if skill_name.trim().is_empty() {
        pending.id.to_string()
    } else {
        format!("{} ({skill_name})", pending.id)
    };
    report.explain(format!(
        "Skill id={} effect={} role={} path={}",
        pending.id,
        skill.skill_effect,
        skill_role_at_path(catalog, pending.id, &pending.path),
        pending.path
    ));
    enqueue_choice_skills(db, &pending, skills);
    for issue in catalog.issues(pending.id) {
        if let Some((condition, reason)) = issue.reason.unsupported_condition() {
            report.gap(
                CapabilityKey::new("condition", condition.opcode, condition.type_name),
                reason,
            );
        }
        report.error(format!(
            "{:?} path={} > skill {} effect={} slot={} opcode={:?} type={:?} raw={:?}",
            issue.reason,
            pending.path,
            pending.id,
            issue.effect_id,
            issue.slot,
            issue.opcode,
            issue.type_name,
            issue.raw,
        ));
    }
    let Some(effect) = catalog.get(pending.id) else {
        if skill.skill_effect != 0 {
            report.error(format!(
                "MissingSkillEffect path={} > skill {} effect={}",
                pending.path, pending.id, skill.skill_effect
            ));
        }
        return;
    };
    for slot in &effect.slots {
        let slot_number = usize::from(slot.behavior.slot);
        let slot_path = format!(
            "{} > skill {} > slot {}",
            pending.path, skill_label, slot_number
        );
        let behavior_key = CapabilityKey::new(
            "behavior",
            slot.behavior.spec.key.opcode,
            &slot.behavior.spec.key.type_name,
        );
        report.capability(behavior_key.clone());
        if !is_supported(&slot.behavior) {
            report.gap(behavior_key.clone(), "unowned behavior");
            report.error(format!(
                "UnownedBehavior path={slot_path} opcode={} type={}",
                slot.behavior.spec.key.opcode, slot.behavior.spec.key.type_name
            ));
        } else if !behavior::is_slot_supported(slot) {
            report.gap(behavior_key.clone(), "unsupported behavior route");
            report.error(format!(
                "UnsupportedBehaviorRoute path={slot_path} opcode={} type={}",
                slot.behavior.spec.key.opcode, slot.behavior.spec.key.type_name
            ));
        } else if behavior::missing_queue_preparation_route(slot) {
            report.gap(
                behavior_key.clone(),
                "missing queue preparation setup route",
            );
            report.error(format!(
                "MissingQueuePreparationRoute path={slot_path} effect={} opcode={} type={} event=ActionQueueCommitted raw={:?}",
                skill.skill_effect,
                slot.behavior.spec.key.opcode,
                slot.behavior.spec.key.type_name,
                slot.behavior.raw_args,
            ));
        } else if !behavior::has_destination(&slot.behavior) {
            report.gap(behavior_key.clone(), "missing command owner");
            let owner = behavior::registry::find(&slot.behavior)
                .map(|definition| format!("{:?}", definition.output_owner))
                .unwrap_or_else(|| "unowned".to_owned());
            report.error(format!(
                "MissingCommandOwner path={slot_path} opcode={} type={} owner={owner}",
                slot.behavior.spec.key.opcode, slot.behavior.spec.key.type_name,
            ));
        }
        let definition = behavior::registry::find(&slot.behavior);
        match definition.and_then(|definition| definition.supports) {
            None => {
                report.gap(behavior_key.clone(), "unvalidated behavior arguments");
                report.error(format!(
                    "UnvalidatedBehaviorArguments path={slot_path} opcode={} type={}",
                    slot.behavior.spec.key.opcode, slot.behavior.spec.key.type_name,
                ));
            }
            Some(supports) if !supports(&slot.behavior) => {
                report.gap(behavior_key, "unsupported behavior arguments");
                report.error(format!(
                    "UnsupportedBehaviorArguments path={slot_path} opcode={} type={} raw={:?}",
                    slot.behavior.spec.key.opcode,
                    slot.behavior.spec.key.type_name,
                    slot.behavior.raw_args,
                ));
            }
            Some(_) => {}
        }
        let references = definition
            .map(|definition| (definition.references)(&slot.behavior))
            .unwrap_or_default();
        report.explain(format!(
            "Slot skill={} slot={} route={} behavior={}:{} kind={:?} phase={:?} destination={} refs=skills{:?}/buffs{:?}",
            pending.id,
            slot_number,
            slot_route(catalog, pending.id, slot),
            slot.behavior.spec.key.opcode,
            slot.behavior.spec.key.type_name,
            slot.behavior.spec.kind,
            definition.map(|definition| definition.phase),
            definition.is_some_and(|definition| definition.destination),
            references.skills,
            references.buffs,
        ));
        match &slot.compiled_route {
            Err(RouteError::ConflictingConditionDrivers { first, second }) => {
                report.error(format!(
                    "ConflictingConditionDrivers path={slot_path} first={first:?} second={second:?}"
                ))
            }
            Err(RouteError::UnregisteredExactKey { opcode, type_name }) => {
                report.gap(
                    CapabilityKey::new("condition", *opcode, type_name),
                    "missing exact route",
                );
                report.error(format!(
                    "MissingConditionRoute path={slot_path} opcode={opcode} type={type_name}"
                ));
            }
            Err(RouteError::UnsupportedConditionBehavior {
                condition,
                required,
            }) => {
                report.gap(
                    CapabilityKey::new("condition", condition.opcode, condition.type_name),
                    "unsupported behavior context",
                );
                report.error(format!(
                    "UnsupportedConditionBehavior path={slot_path} condition={condition:?} required={required:?}"
                ));
            }
            Err(RouteError::MissingConditionDriver { condition, event }) => {
                report.gap(
                    CapabilityKey::new("condition", condition.opcode, condition.type_name),
                    "missing required event driver",
                );
                report.error(format!(
                    "MissingConditionDriver path={slot_path} condition={condition:?} event={event:?}"
                ));
            }
            Err(RouteError::MalformedConditionArguments { condition, args }) => {
                report.error(format!(
                    "MalformedConditionArguments path={slot_path} condition={condition:?} raw={args:?}"
                ));
            }
            Err(RouteError::StandaloneConditionRequired {
                condition,
                actual,
                required,
            }) => {
                report.gap(
                    CapabilityKey::new("condition", condition.opcode, condition.type_name),
                    "requires a standalone condition and its registered behavior",
                );
                report.error(format!(
                    "StandaloneConditionRequired path={slot_path} condition={condition:?} actual={actual:?} required={required:?}"
                ));
            }
            Ok(route)
                if db.rule.get(pending.id).is_some()
                    && !slot.conditions.is_empty()
                    && route.branches.iter().all(|branch| branch.driver.is_none())
                    && slot
                        .compiled_subscriptions()
                        .is_ok_and(|subscriptions| subscriptions.is_empty())
                    && definition.is_none_or(|definition| {
                        definition.collect_attack_modifier.is_none()
                            && definition.collect_round_modifier.is_none()
                            && definition.collect_queue_preparation.is_none()
                    }) =>
            {
                for condition in slot.conditions.iter().flat_map(flatten_conditions) {
                    report.gap(
                        CapabilityKey::new("condition", condition.opcode, &condition.type_name),
                        "missing exact route",
                    );
                    report.error(format!(
                        "MissingConditionRoute path={slot_path} opcode={} type={}",
                        condition.opcode, condition.type_name
                    ));
                }
            }
            Ok(_) => {}
        }
        explain_conditions(&slot.conditions, pending.id, slot_number, report);
        check_conditions(&slot.conditions, &slot_path, report);
        for target in [&slot.target, &slot.condition_target] {
            let key = CapabilityKey::new("target", target.code, "Target");
            report.capability(key.clone());
            if !is_supported_target(target) {
                report.gap(key, "unsupported target");
                report.error(format!(
                    "UnsupportedTarget path={slot_path} code={} raw={:?}",
                    target.code, target.raw
                ));
            }
        }
        for gap in behavior::opposing_array_route_gaps(&slot.behavior, catalog) {
            let path = format!(
                "{slot_path} > array {} > enemy skill {} > slot {}",
                gap.field_id, gap.skill_id, gap.slot.behavior.slot
            );
            report.gap_at(
                CapabilityKey::new("condition", gap.key.opcode, gap.key.type_name),
                "unsupported opposing array route",
                path.clone(),
            );
            report.error(format!(
                "UnsupportedOpposingArrayRoute path={path} effect={} opcode={} type={} driver={:?} behavior={}:{} args={:?} conditions={:?} condition_target={:?} behavior_target={:?}",
                gap.effect_id,
                gap.key.opcode,
                gap.key.type_name,
                gap.driver,
                gap.slot.behavior.spec.key.opcode,
                gap.slot.behavior.spec.key.type_name,
                gap.slot.behavior.raw_args,
                gap.slot.conditions,
                gap.slot.condition_target,
                gap.slot.target,
            ));
        }
        enqueue_behavior_references(db, &slot.behavior, &slot_path, skills, buffs, report);
    }
}

fn check_conditions(conditions: &[ParsedCondition], path: &str, report: &mut Report) {
    for condition in conditions {
        let key = CapabilityKey::new("condition", condition.opcode, &condition.type_name);
        report.capability(key.clone());
        match &condition.kind {
            ParsedConditionKind::Unsupported(reason) => {
                report.gap(key, "unsupported condition");
                report.error(format!(
                    "UnsupportedCondition path={path} opcode={} reason={reason} routeHint=unknown; classify the exact key before implementing semantics raw={:?}",
                    condition.opcode, condition.raw_args
                ));
            }
            ParsedConditionKind::Any(groups) => {
                for group in groups {
                    check_conditions(group, path, report);
                }
            }
            ParsedConditionKind::Not(inner) => {
                let nested = ParsedCondition {
                    opcode: condition.opcode,
                    type_name: condition.type_name.clone(),
                    kind: *inner.clone(),
                    raw_args: condition.raw_args.clone(),
                };
                check_conditions(std::slice::from_ref(&nested), path, report);
            }
            _ => {}
        }
    }
}

fn enqueue_behavior_references(
    db: &config::GameDB,
    behavior: &ParsedBehavior,
    path: &str,
    skills: &mut VecDeque<Pending>,
    buffs: &mut VecDeque<Pending>,
    report: &mut Report,
) {
    if let Some(definition) = behavior::registry::find(behavior) {
        let references = (definition.references)(behavior);
        for id in references.skills {
            enqueue(skills, id, path.to_owned());
        }
        for id in references.buffs {
            enqueue(buffs, id, path.to_owned());
        }
        for id in references.models {
            enqueue_monster_skills(db, id, &format!("{path} > model {id}"), skills, report);
        }
        for id in references.summons {
            enqueue_summoned_skills(db, id, &format!("{path} > summon {id}"), skills, report);
        }
    }
}

pub(super) fn enqueue_summoned_skills(
    db: &config::GameDB,
    summoned_id: i32,
    path: &str,
    skills: &mut VecDeque<Pending>,
    report: &mut Report,
) {
    let Some(summoned) = db.summoned.get(summoned_id) else {
        report.error(format!("MissingSummoned path={path}"));
        return;
    };
    for skill_id in split_ids(&summoned.unique_skills) {
        enqueue(skills, skill_id, path.to_owned());
    }
}

fn enqueue_choice_skills(db: &config::GameDB, pending: &Pending, skills: &mut VecDeque<Pending>) {
    for choice_skill_id in battle::catalog::configured_card_choices(db, pending.id) {
        enqueue(
            skills,
            choice_skill_id,
            format!(
                "{} > choice primary {} > alternative {}",
                pending.path, pending.id, choice_skill_id
            ),
        );
    }
}

pub(super) fn enqueue_monster_skills(
    db: &config::GameDB,
    monster_id: i32,
    path: &str,
    skills: &mut VecDeque<Pending>,
    report: &mut Report,
) {
    let Some(monster) = db.monster.get(monster_id) else {
        report.error(format!("MissingMonster path={path}"));
        return;
    };
    let Some(template) = db.monster_skill_template.get(monster.skill_template) else {
        report.error(format!(
            "MissingMonsterSkillTemplate path={path} template={}",
            monster.skill_template
        ));
        return;
    };
    for skill_id in parse_skill_group(&template.active_skill, 1)
        .into_iter()
        .chain(parse_skill_group(&template.active_skill, 2))
        .chain(split_ids(&template.passive_skill))
        .chain(split_ids(&monster.passive_skills_ex))
        .chain(split_ids(&template.unique_skill))
        .chain(db.toughness_passive_skills(monster.toughness_skill))
    {
        enqueue(skills, skill_id, path.to_owned());
    }
}

fn scan_buff(
    db: &config::GameDB,
    battle_catalog: battle::catalog::BattleCatalog,
    pending: Pending,
    skills: &mut VecDeque<Pending>,
    buffs: &mut VecDeque<Pending>,
    report: &mut Report,
) {
    if pending.id == 0 || !report.checked_buffs.insert(pending.id) {
        return;
    }
    let Some(buff) = db.skill_buff.get(pending.id) else {
        report.error(format!(
            "MissingBuff path={} buff={}",
            pending.path, pending.id
        ));
        return;
    };
    report.explain(format!(
        "Buff id={} type={} path={}",
        pending.id, buff.type_id, pending.path
    ));
    match BuffPolicy::try_for_buff_id(pending.id) {
        Ok(policy) => {
            report.explain(format!(
                "BuffPolicy buff={} storage={:?} match={:?} duplicate={:?} duration={} takeStage={} uid={:?} exclusions={:?} unresolvedIncludeEntries={:?}",
                pending.id,
                policy.storage,
                policy.match_existing,
                policy.on_duplicate,
                policy.lifetime.duration,
                policy.lifetime.take_stage,
                policy.uid,
                policy.exclusions.remove_on_grant,
                policy.unresolved_include_entries,
            ));
            if !policy.unresolved_include_entries.is_empty() {
                let buff_name = localized(db, &buff.name);
                let buff_label = if buff_name.trim().is_empty() {
                    pending.id.to_string()
                } else {
                    format!("{} ({buff_name})", pending.id)
                };
                for &(include_type, value) in policy.unresolved_include_entries.iter() {
                    report.gap_at(
                        CapabilityKey::new(
                            "buff-include",
                            include_type,
                            BuffPolicy::include_entry_name(include_type, value),
                        ),
                        "UnresolvedIncludePolicy",
                        format!("{} > buff {buff_label}", pending.path),
                    );
                }
                report.error(format!(
                    "UnresolvedBuffIncludeEntries path={} buff={} includeEntries={}",
                    pending.path,
                    pending.id,
                    policy
                        .unresolved_include_entries
                        .iter()
                        .map(|&(include_type, value)| BuffPolicy::include_entry_name(
                            include_type,
                            value
                        ))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if policy.lifetime.duration > 0
                && !battle::tooling::scan::buff_act::effect_time::supports_duration_policy(
                    policy.lifetime.take_stage,
                )
                && !buff_act_registry::owns_buff_duration(
                    db,
                    &buff.features,
                    policy.lifetime.take_stage,
                )
            {
                report.gap_at(
                    CapabilityKey::new("effect-time", policy.lifetime.take_stage, "BuffDuration"),
                    "MissingBuffDurationRoute",
                    format!("{} > buff {}", pending.path, pending.id),
                );
                report.error(format!(
                    "MissingBuffDurationRoute path={} buff={} duration={} takeStage={}",
                    pending.path, pending.id, policy.lifetime.duration, policy.lifetime.take_stage,
                ));
            }
        }
        Err(error) => report.error(format!(
            "InvalidBuffPolicy path={} buff={} reason={error:?}",
            pending.path, pending.id
        )),
    }
    for linked_buff_id in halo::carriers(battle_catalog, pending.id)
        .into_iter()
        .filter_map(|carrier| carrier.linked_buff_id)
    {
        enqueue(
            buffs,
            linked_buff_id,
            format!("{} > buff {}", pending.path, pending.id),
        );
    }
    for raw in buff
        .features
        .split('|')
        .filter(|raw| !raw.trim().is_empty())
    {
        let Some(feature) = buff_act_registry::resolve_feature(Some(db), raw) else {
            report.error(format!(
                "MalformedBuffFeature path={} > buff {} raw={raw:?}",
                pending.path, pending.id
            ));
            continue;
        };
        let Some(feature_id) = feature.act_id else {
            report.error(format!(
                "MalformedBuffFeature path={} > buff {} raw={raw:?}",
                pending.path, pending.id
            ));
            continue;
        };
        if feature.is_malformed() && db.buff_act.get(feature_id).is_none() {
            report.error(format!(
                "MalformedBuffFeature path={} > buff {} raw={raw:?}",
                pending.path, pending.id
            ));
            continue;
        }
        if let Some(act) = db.buff_act.get(feature_id) {
            let key = CapabilityKey::new("buff-act", act.id, &act.r#type);
            report.capability(key.clone());
            let definition = buff_act_registry::find(act.id, &act.r#type);
            if definition.is_some_and(|definition| definition.description_required)
                && !buff_act_registry::has_authored_description(db, &buff.desc)
            {
                report.gap(key.clone(), "missing description evidence");
                report.error(format!(
                    "MissingBuffDescription path={} > buff {} act={} type={}",
                    pending.path, pending.id, act.id, act.r#type
                ));
                continue;
            }
            if definition.is_some()
                && let Some(message) = malformed_buff_act_error(
                    &pending.path,
                    pending.id,
                    act.id,
                    &act.r#type,
                    &feature,
                )
            {
                report.gap(key, "malformed buff-act arguments");
                report.error(message);
                continue;
            }
            if definition.is_some_and(|definition| !definition.supports_carrier(db, buff)) {
                report.gap(key, "unsupported buff-act carrier");
                report.error(format!(
                    "UnsupportedBuffActCarrier path={} > buff {} act={} type={}",
                    pending.path, pending.id, act.id, act.r#type
                ));
                continue;
            }
            let route = classify_effect_time(act.effect_time);
            let runtime_event =
                buff_act::registry::runtime_event(act.id, &act.r#type, act.effect_time);
            let has_runtime_route = runtime_event.is_some()
                || definition.is_some_and(|definition| {
                    !definition.runtime.subscription.events.is_empty()
                        || !definition.transaction.events.is_empty()
                });
            let destination = buff_act::registry::destination_for_feature(Some(db), &feature);
            let has_destination = destination.is_some();
            if let Some(wire) = feature.wire() {
                for phase in [
                    buff_act::wire::WirePhase::Add,
                    buff_act::wire::WirePhase::Static,
                    buff_act::wire::WirePhase::Refresh,
                ] {
                    for &effect_type in wire.markers(phase) {
                        let evidence =
                            report
                                .wire_evidence
                                .source(act.id, &act.r#type, phase, effect_type);
                        report.explain(format!(
                            "BuffActWire act={} type={} phase={phase:?} effectType={effect_type} evidence={}",
                            act.id, act.r#type,
                            evidence
                                .as_deref()
                                .map_or("Inferred".to_owned(), |source| format!("Captured({source})")),
                        ));
                        if evidence.is_none() {
                            report.note(format!(
                                "InferredBuffActMarker act={} type={} phase={phase:?} effectType={effect_type}",
                                act.id, act.r#type,
                            ));
                        }
                    }
                }
            }
            let capability = buff_act_capability(destination);
            report.explain(format!(
                "BuffAct buff={} act={} type={} handler={} capability={} statRead={:?} event={:?} events={:?} transactions={:?} setup={:?} route={:?} effectTime={}",
                pending.id,
                act.id,
                act.r#type,
                definition
                    .map(|definition| format!("{:?}", definition.kind))
                    .unwrap_or_else(|| "unregistered".to_owned()),
                capability.unwrap_or("missing"),
                definition.map(|definition| definition.state.read_timing),
                runtime_event,
                definition.map(|definition| definition.runtime.subscription.events),
                definition.map(|definition| definition.transaction.events),
                definition.map(|definition| definition.setup.routes),
                route,
                act.effect_time,
            ));
            if definition.is_none() {
                report.gap(key.clone(), "unregistered buff act");
                let message = format!(
                    "UnregisteredBuffAct path={} > buff {} act={} type={} route={route:?} effectTime={}",
                    pending.path, pending.id, act.id, act.r#type, act.effect_time
                );
                if route == BuffActEvent::StaticRead {
                    report.warning(message);
                } else {
                    report.error(message);
                }
            }
            if has_runtime_route && !has_destination {
                report.gap(key.clone(), "missing destination");
                report.error(format!(
                    "MissingDestinationBuffAct path={} > buff {} act={} type={} route={route:?} effectTime={}",
                    pending.path, pending.id, act.id, act.r#type, act.effect_time
                ));
            } else if has_destination
                && let Some(gap) = definition.and_then(|definition| definition.completion_gap)
            {
                report.gap(key.clone(), gap);
                report.error(format!(
                    "IncompleteBuffAct path={} > buff {} act={} type={} gap={gap} raw={raw:?}",
                    pending.path, pending.id, act.id, act.r#type
                ));
            } else if definition.is_some() && capability.is_none() {
                report.gap(key.clone(), "missing semantic consumer");
                report.error(format!(
                    "MissingSemanticConsumer path={} > buff {} act={} type={} route={route:?} effectTime={}",
                    pending.path, pending.id, act.id, act.r#type, act.effect_time
                ));
            }
            if matches!(route, BuffActEvent::Runtime(_))
                && definition.is_some_and(|definition| {
                    definition.runtime.subscription.effect_time_subscription
                })
                && runtime_event.is_none()
            {
                report.gap(key.clone(), "missing subscriber");
                report.error(format!(
                    "MissingSubscriber path={} > buff {} act={} type={} route={route:?} effectTime={}",
                    pending.path, pending.id, act.id, act.r#type, act.effect_time
                ));
            }
            if definition.is_some_and(|definition| definition.wire.is_none()) {
                report.gap(key.clone(), "missing wire rule");
                report.warning(format!(
                    "MissingWireRule path={} > buff {} act={} type={} route={route:?} effectTime={}",
                    pending.path, pending.id, act.id, act.r#type, act.effect_time
                ));
            }
            if matches!(route, BuffActEvent::Unknown(_)) {
                report.gap(key, "unknown effect time");
                report.error(format!(
                    "UnknownEffectTime path={} > buff {} act={} type={} effectTime={}",
                    pending.path, pending.id, act.id, act.r#type, act.effect_time
                ));
            }
            if feature.arguments_supported {
                let reference_path = format!("{} > buff {}", pending.path, pending.id);
                let references = feature.references(Some(db));
                for skill_id in references.skills {
                    enqueue(skills, skill_id, reference_path.clone());
                }
                for buff_id in references.buffs {
                    enqueue(buffs, buff_id, reference_path.clone());
                }
                for model_id in references.models {
                    enqueue_monster_skills(db, model_id, &reference_path, skills, report);
                }
                for summoned_id in references.summons {
                    enqueue_summoned_skills(db, summoned_id, &reference_path, skills, report);
                }
            }
        } else if db.skill_buff.get(feature_id).is_some() {
            enqueue(
                buffs,
                feature_id,
                format!("{} > buff {}", pending.path, pending.id),
            );
        } else {
            report.error(format!(
                "MissingBuffAct path={} > buff {} feature={} raw={raw:?}",
                pending.path, pending.id, feature_id
            ));
        }
    }
}

pub(super) fn malformed_buff_act_error(
    path: &str,
    buff_id: i32,
    act_id: i32,
    act_type: &str,
    feature: &buff_act_registry::ParsedBuffAct,
) -> Option<String> {
    feature.parse_error.map(|reason| {
        format!(
            "MalformedBuffActArguments path={path} > buff {buff_id} act={act_id} type={act_type} reason={reason:?} raw={:?}",
            feature.raw,
        )
    })
}

pub(super) fn buff_act_capability(
    destination: Option<battle::tooling::scan::buff_act::registry::BuffActDestination>,
) -> Option<&'static str> {
    use battle::tooling::scan::buff_act::registry::BuffActDestination;

    destination.map(|destination| match destination {
        BuffActDestination::Runtime => "subscriber",
        BuffActDestination::Transaction => "transaction",
        BuffActDestination::Setup => "setup",
        BuffActDestination::AttackReplacement => "damage-formula",
        BuffActDestination::HpLossState => "hp-loss-state",
        BuffActDestination::StateConsumer => "state-consumer",
        BuffActDestination::LinkedSkill => "linked-skill",
    })
}

fn skill_role(catalog: &SkillEffectCatalog, skill_id: i32) -> &'static str {
    if catalog.is_passive(skill_id) {
        "passive"
    } else if catalog.is_big_skill(skill_id) {
        "ultimate"
    } else {
        "active"
    }
}

fn skill_role_at_path(catalog: &SkillEffectCatalog, skill_id: i32, path: &str) -> &'static str {
    if path.contains(" > choice primary ") {
        "choice"
    } else {
        skill_role(catalog, skill_id)
    }
}

fn slot_route(catalog: &SkillEffectCatalog, skill_id: i32, slot: &SkillEffectSlot) -> String {
    let Ok(route) = &slot.compiled_route else {
        return "uncompiled".to_owned();
    };
    if let Some(label) = compiled_route_label(route) {
        return label;
    }
    if !catalog.is_passive(skill_id) {
        return format!("{}-direct", skill_role(catalog, skill_id));
    }
    "static-passive".to_owned()
}

fn compiled_route_label(route: &ConditionRoute) -> Option<String> {
    let branches = route
        .branches
        .iter()
        .filter_map(|branch| {
            if let Some(ConditionDriver::Setup(setup)) = branch.driver {
                return Some(format!("setup:{:?}/{}", setup.stage, setup.priority));
            }
            let subscriptions = branch.subscriptions();
            (!subscriptions.is_empty()).then(|| {
                subscriptions
                    .into_iter()
                    .map(|trigger| match trigger.phase {
                        Some(phase) => format!("event:{:?}/{phase:?}", trigger.event),
                        None => format!("event:{:?}", trigger.event),
                    })
                    .collect::<Vec<_>>()
                    .join("+")
            })
        })
        .collect::<Vec<_>>();

    (!branches.is_empty()).then(|| branches.join("|"))
}

fn explain_conditions(
    conditions: &[ParsedCondition],
    skill_id: i32,
    slot: usize,
    report: &mut Report,
) {
    for condition in conditions.iter().flat_map(flatten_conditions) {
        report.explain(format!(
            "Condition skill={skill_id} slot={slot} opcode={} type={} role={:?} dependencies={:?} timing={:?} kind={:?}",
            condition.opcode,
            condition.type_name,
            registry::find_key(condition.opcode, &condition.type_name)
                .map(|definition| definition.role),
            registry::find_key(condition.opcode, &condition.type_name)
                .map(|definition| definition.dependencies),
            condition.timing(),
            condition.kind,
        ));
    }
}

fn flatten_conditions(condition: &ParsedCondition) -> Vec<&ParsedCondition> {
    match &condition.kind {
        ParsedConditionKind::Any(groups) => groups
            .iter()
            .flatten()
            .flat_map(flatten_conditions)
            .collect(),
        ParsedConditionKind::Not(_) => vec![condition],
        _ => vec![condition],
    }
}

pub(super) fn configured_skill_ids(raw: &str, db: &config::GameDB) -> Vec<i32> {
    numeric_ids(raw)
        .into_iter()
        .filter(|id| db.skill.get(*id).is_some())
        .collect()
}

pub(super) fn configured_skill_family_ids(raw: &str, db: &config::GameDB) -> Vec<i32> {
    configured_skill_ids(raw.split(',').next().unwrap_or_default(), db)
}

fn localized<'a>(db: &'a config::GameDB, value: &'a str) -> &'a str {
    db.language_en.get(value).unwrap_or(value)
}

fn numeric_ids(raw: &str) -> Vec<i32> {
    raw.split(|character: char| !character.is_ascii_digit() && character != '-')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .filter(|id| *id > 0)
        .collect()
}

pub(super) fn apply_destiny(
    skills: &mut [i32],
    destiny: Option<&std::collections::HashMap<i32, i32>>,
) {
    let Some(destiny) = destiny else { return };
    for skill in skills {
        if let Some(replacement) = destiny.get(skill) {
            *skill = *replacement;
        }
    }
}

pub(super) fn enqueue(queue: &mut VecDeque<Pending>, id: i32, path: String) {
    if id > 0 {
        queue.push_back(Pending { id, path });
    }
}
