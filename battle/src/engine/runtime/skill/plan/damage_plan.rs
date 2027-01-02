use super::*;

pub(in super::super) fn snapshot_action_start_damage_state(
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    skill_id: i32,
    execution: &mut SkillExecution,
) -> Result<(), super::super::SkillOpError> {
    execution
        .assassination_marks_at_action_start
        .get_or_insert_with(|| {
            crate::engine::skill::buff_act::assassination::marked_targets(managers)
        });
    execution.assassination_rate_marks_at_action_start = Some(
        crate::engine::skill::buff_act::assassination::rate_marks_for_skill(
            execution
                .assassination_marks_at_action_start
                .as_deref()
                .unwrap_or_default(),
            catalog,
            skill_id,
        )
        .map_err(|error| {
            super::super::SkillOpError::UnsupportedAssassinationReactionCardinality {
                skill_id: error.skill_id,
                buff_id: error.buff_id,
                count: error.count,
            }
        })?,
    );
    Ok(())
}

pub(in super::super) fn damage_ops(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    effect_skill_id: i32,
    determinism: &mut RoundDeterminism,
    execution: &mut SkillExecution,
) -> Result<DamageOps, super::super::SkillOpError> {
    let source_uid = invocation.plan.source_uid;
    let skill_id = invocation.plan.skill_id;
    let replaces_generic_leech = catalog.get(effect_skill_id).is_some_and(|effect| {
        effect.slots.iter().any(|slot| {
            crate::engine::skill::behavior::registry::find(&slot.behavior)
                .is_some_and(|definition| definition.replaces_generic_leech)
        })
    });
    let riposte_damage = RiposteDamage::for_action(
        managers,
        pool,
        source_uid,
        execution.context.extra_skill_kind,
    )
    .map_err(super::super::SkillOpError::FoundationCounter)?;
    let skill_model_id = managers.catalog().skill_hero_id(skill_id);
    let action_owner_uid = pool
        .allies(source_uid)
        .iter()
        .find(|entity| {
            skill_model_id == Some(entity.model_id)
                || pool.skill_slot(managers, entity.uid, skill_id) >= 0
        })
        .map(|entity| entity.uid)
        .unwrap_or(source_uid);
    let rend = crate::engine::skill::buff_act::emitter_rend_target::resolve(
        managers,
        pool,
        source_uid,
        execution.context.emitter_attack_index,
        execution.context.emitter_attack_max,
    );
    let (targets, base_count, behavior_extra_count) = damage_targets(
        invocation,
        DamageTargeting {
            managers,
            pool,
            catalog,
        },
        effect_skill_id,
        determinism,
        execution,
        rend.as_ref(),
    );
    let fixed_damage =
        crate::engine::skill::buff_act::fixed_damage::attack_amount(managers, source_uid, &targets);
    let additional_target_order = execution
        .additional_damage_targets
        .as_ref()
        .filter(|targets| !targets.is_empty())
        .cloned()
        .unwrap_or_else(|| targets.clone());
    let additional_main_target =
        additional_damage_main_target(invocation, &additional_target_order);
    execution.record_targets(targets.iter().copied());
    let passive_skills = pool
        .entity(source_uid)
        .map(|entity| entity.passive_skills.as_slice())
        .unwrap_or_default();
    let main_target = targets.first().copied();
    let active_skill_primary_target =
        if rend.is_some() || !execution.modifiers.redirected_damage_targets.is_empty() {
            main_target
        } else {
            execution
                .primary_target_uid
                .or(execution.context.active_skill_primary_target)
                .or_else(|| {
                    (execution.context.runtime_target_uid != 0)
                        .then_some(execution.context.runtime_target_uid)
                })
                .or(main_target)
        };
    let extra_action = performs_extra_action(invocation, execution);
    let additional = LinkedDamagePlan::for_execution(source_uid, managers, execution, extra_action)
        .into_iter()
        .filter_map(|additional| {
            crate::engine::skill::buff_act::feature_command_origin(&additional.feature).map(
                |origin| {
                    (
                        additional.feature,
                        additional.spec,
                        additional.uses_extra_lane,
                        origin,
                    )
                },
            )
        })
        .collect::<Vec<_>>();
    let active_rate_terms =
        crate::engine::skill::buff_act::life_attack_fix_rate::active_damage_rate_terms(
            source_uid,
            &managers.buff,
            &managers.hp,
            invocation.channel_rate_buff,
        );
    let target_count_damage_bonus =
        crate::engine::skill::buff_act::attr_by_skill_target_count::owner_attribute_delta(
            managers,
            source_uid,
            execution.context.damage_target_count_kind,
            crate::engine::entity::attr::AttrId::DmgBonus,
        );
    let source_damage_type = crate::engine::skill::buff_act::emitter_damage_type::source_type(
        source_uid, pool, managers,
    );
    let is_big_skill = catalog.is_big_skill(skill_id);
    let is_ultimate = is_big_skill || pool.skill_slot(managers, source_uid, skill_id) == 3;
    let mut damage_commands = Vec::new();
    let mut forced_critical_markers = Vec::new();
    let mut extra_forced_crits = 0_i32;
    let mut riposte_additional_damage = Vec::new();
    let mut additional_damage_by_producer: Vec<Vec<PendingAdditionalHit>> =
        (0..additional.len()).map(|_| Vec::new()).collect();
    let mut avoided = Vec::new();
    let mut crit_count = 0;
    let mut shell_attributes = crate::engine::skill::buff_act::shell::ExtraActionAttributes::new(
        execution.context.extra_skill_kind,
    );
    let mut incoming_attacker_attributes = Vec::new();
    let inherent_assassinate = execution.context.active_skill_assassinate;
    for (index, &target_uid) in targets.iter().enumerate() {
        if !crate::engine::skill::buff_act::dodge_spec_skill::ignored(managers, source_uid)
            && let Some(feature) = crate::engine::skill::buff_act::dodge_spec_skill::avoidance(
                managers,
                target_uid,
                is_ultimate,
                source_damage_type,
            )
        {
            let markers =
                crate::engine::skill::buff_act::dodge_spec_skill::trigger_rule_ops(&feature)
                    .ok_or_else(|| super::super::SkillOpError::UnregisteredBuffAct {
                        opcode: feature.act_id().unwrap_or_default(),
                        type_name: feature.act_type.clone(),
                    })?;
            avoided.push((feature, markers));
            damage_commands.push(damage::resolve_avoided_attack_command(
                source_uid,
                target_uid,
                CommandOrigin {
                    domain: RuleDomain::Skill,
                    key: DefinitionKey::new(skill_id, "SkillDamage"),
                },
            ));
            continue;
        }
        let mut target_modifiers = execution.modifiers.clone();
        let mut target_context = execution.context;
        target_context.hit_source_uid = source_uid;
        target_context.hit_skill_is_attack = Some(catalog.is_attack(effect_skill_id));
        target_context.hit_target_uid = target_uid;
        target_context.active_skill_primary_target = active_skill_primary_target;
        target_context.runtime_target_uid = target_uid;
        // Rank-based hit modifiers read the rank captured before the cast could change its buffs.
        target_context.judged_skill_rank =
            target_context.judged_skill_rank.or(execution.judged_rank);
        rate::emit_active_target_attack_attributes(
            &mut target_modifiers,
            source_uid,
            effect_skill_id,
            skill_id,
            rate::RateRuntime {
                effects: catalog,
                managers,
                pool,
                context: target_context,
            },
            determinism,
        );
        if invocation.mode.runs_attack_modifier_hooks() {
            rate::emit_passive_hit_attributes(
                &mut target_modifiers,
                source_uid,
                skill_id,
                passive_skills,
                rate::RateRuntime {
                    effects: catalog,
                    managers,
                    pool,
                    context: target_context,
                },
                determinism,
                rate::PassiveHitScope {
                    active_attack_targets: &targets,
                    opening_target_buffs: execution.opening_target_buffs.as_ref(),
                },
            );
        }
        // Linked hits are owned by their credited source. Keep the triggering action's shared
        // source lane, but do not leak modifiers that the target applies to that action's actor.
        let linked_modifiers = target_modifiers.clone();
        let mut linked_attack_attributes = linked_modifiers.attack_attributes.clone();
        let incoming = if invocation.mode.runs_attack_modifier_hooks()
            && (index < base_count || index >= base_count + behavior_extra_count)
        {
            rate::collect_incoming_target_attack_modifiers(
                source_uid,
                target_uid,
                skill_id,
                rate::RateRuntime {
                    effects: catalog,
                    managers,
                    pool,
                    context: execution.context,
                },
                determinism,
            )
        } else {
            Default::default()
        };
        // Target-owned incoming attributes describe the triggering attack. They constrain every
        // hit in that attack, including damage credited to a linked producer.
        let mut shared_linked_attack_attributes = incoming_attacker_attributes.clone();
        shared_linked_attack_attributes.extend_from_slice(&incoming.modifiers.attack_attributes);
        target_modifiers
            .attack_attributes
            .extend_from_slice(&incoming_attacker_attributes);
        target_modifiers.merge(incoming.modifiers);
        incoming_attacker_attributes.extend(incoming.attacker_attributes);
        execution.team_injury_count_consumed = execution
            .team_injury_count_consumed
            .or(target_modifiers.consume_team_injury_count_round);
        let crit_conversion_rate = target_modifiers.critical_conversion_rate()
            + crate::engine::skill::buff_act::crit_rate_alter::owner_conversion_rate(
                source_uid,
                &managers.buff,
                &managers.hp,
            )
            + crate::engine::skill::buff_act::crit_rate_alter2::owner_conversion_rate(
                source_uid,
                &managers.buff,
                &managers.hp,
            )
            + crate::engine::skill::buff_act::crit_rate_alter_by_other_buff::owner_conversion_rate(
                source_uid,
                &managers.buff,
                &managers.hp,
            );
        let base_attack_attr_len = execution.modifiers.attack_attributes.len();
        let mut attack_attributes = target_modifiers.primary_attack_attributes();
        if let Some(target_attrs) = target_modifiers.target_attack_attributes.get(&target_uid) {
            attack_attributes.extend_from_slice(target_attrs);
        }
        if execution.payment_critical_damage != 0 {
            attack_attributes.push((
                crate::engine::entity::attr::AttrId::CriticalDmg,
                execution.payment_critical_damage.saturating_neg(),
            ));
        }
        attack_attributes.extend(
            crate::engine::skill::buff_act::ultimate_attribute::attributes(
                managers,
                source_uid,
                is_big_skill,
            ),
        );
        if target_count_damage_bonus != 0 {
            attack_attributes.push((
                crate::engine::entity::attr::AttrId::DmgBonus,
                target_count_damage_bonus,
            ));
            linked_attack_attributes.push((
                crate::engine::entity::attr::AttrId::DmgBonus,
                target_count_damage_bonus,
            ));
        }
        attack_attributes.extend(
            crate::engine::skill::buff_act::incoming_target_attack_attributes(
                managers,
                target_uid,
                source_damage_type,
                is_big_skill,
            ),
        );
        // Linked damage keeps the triggering attack's shared damage lane.
        // Inherent Assassination belongs to its attacker, while a target
        // trigger converts the whole incoming attack, including linked hits.
        let assassination = crate::engine::skill::buff_act::assassination::target_modifier(
            managers,
            source_uid,
            target_uid,
            inherent_assassinate,
            execution.assassination_marks_at_action_start.as_deref(),
            execution
                .assassination_rate_marks_at_action_start
                .as_deref(),
        );
        execution.context.active_skill_assassinate |= assassination.assassinate;
        if assassination.final_damage_bonus != 0 {
            attack_attributes.push((
                crate::engine::entity::attr::AttrId::FinalDmgBonus,
                assassination.final_damage_bonus,
            ));
        }
        for attr_id in [
            crate::engine::entity::attr::AttrId::CriticalDmg,
            crate::engine::entity::attr::AttrId::DmgBonus,
        ] {
            let delta = crate::engine::skill::buff_act::target_attack_attribute_delta(
                managers,
                target_uid,
                extra_action,
                attr_id,
            );
            let direct_delta = shell_attributes.direct_delta(attr_id, delta, index == 0);
            if direct_delta != 0 {
                attack_attributes.push((attr_id, direct_delta));
            }
            // A linked producer shares the triggering action's damage lane, while its
            // independently rolled critical hit keeps its own critical-damage lane.
            if delta != 0
                && crate::engine::skill::buff_act::shell::linked_damage_inherits_attribute(
                    execution.context.extra_skill_kind,
                    attr_id,
                )
            {
                linked_attack_attributes.push((attr_id, delta));
            }
        }
        if index >= base_count + behavior_extra_count
            && execution.context.extra_damage_target_final_damage_delta != 0
        {
            attack_attributes.push((
                crate::engine::entity::attr::AttrId::FinalDmgBonus,
                execution.context.extra_damage_target_final_damage_delta,
            ));
        }
        let excess_crit =
            damage::excess_crit_rate(source_uid, target_uid, pool, managers, &attack_attributes);
        let (converted, critical_multiplier_remainder) =
            split_excess_crit_conversion(excess_crit, crit_conversion_rate);
        if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage) {
            let crit_chance =
                damage::crit_chance(source_uid, target_uid, pool, managers, &attack_attributes);
            eprintln!(
                "crit chance skill={skill_id} source={source_uid} target={target_uid} chance={crit_chance} excess={excess_crit} conversion_rate={crit_conversion_rate} converted={converted} conversion_remainder={critical_multiplier_remainder}"
            );
        }
        if converted != 0 {
            attack_attributes.push((crate::engine::entity::attr::AttrId::CriticalDmg, converted));
        }
        if attack_attributes.len() > base_attack_attr_len {
            execution.modifiers.target_attack_attributes.insert(
                target_uid,
                attack_attributes[base_attack_attr_len..].to_vec(),
            );
        }
        let rate_terms = target_modifiers
            .rates
            .iter()
            .filter(|modifier| modifier.target_uid == 0 || modifier.target_uid == target_uid)
            .map(|modifier| DamageRateTerm {
                opcode: modifier.opcode,
                rate: modifier.amount.resolve_for_damage(managers),
                career_scaled: modifier.career_scaled,
                composition: modifier.composition,
            })
            .chain(active_rate_terms.iter().copied())
            .chain(rend.as_ref().and_then(|rend| rend.rate_term(target_uid)))
            .collect::<Vec<_>>();
        let planned_crit = execution.planned_crits.as_ref().and_then(|planned| {
            planned
                .iter()
                .find_map(|(uid, crit)| (*uid == target_uid).then_some(*crit))
        });
        let is_crit = if target_modifiers.force_critical {
            if planned_crit == Some(false) {
                extra_forced_crits += 1;
            }
            true
        } else {
            planned_crit.unwrap_or_else(|| {
                determinism.roll_hidden_crit(
                    skill_id,
                    source_uid,
                    target_uid,
                    planned_crit_chance(
                        source_uid,
                        target_uid,
                        managers,
                        pool,
                        execution,
                        extra_action,
                        &attack_attributes,
                    ),
                )
            })
        };
        let main_target = main_target == Some(target_uid);
        let attack_plan = AttackPlan {
            source_uid,
            target_uid,
            skill_id,
            rate: catalog.damage_rate(effect_skill_id),
            rate_terms,
            attack_attributes: attack_attributes.clone(),
            attack_bonus: target_modifiers.caster_attack_bonus,
            career_ratio_bonus: target_modifiers.career_ratio_bonus,
            attack_career: target_modifiers.attack_career,
            additional_attack_career: target_modifiers.additional_attack_career,
            force_career_restraint: target_modifiers.force_career_restraint,
            critical_multiplier_remainder,
            is_conduit: managers.conduit.owns_skill(source_uid, skill_id),
            is_crit,
            assassinate: assassination.assassinate,
            main_target,
            extra_skill_kind: execution.context.extra_skill_kind,
            performs_extra_action: extra_action,
            additional_enabled: false,
            additional_is_crit: None,
        };
        let damage_runtime = damage::DamageRuntime {
            fight_version: managers.fight_version(),
            pool,
            attributes: &managers.attribute,
            buffs: &managers.buff,
            target_buffs: &managers.buff,
            hp: &managers.hp,
            fields: Some((&managers.field, managers.catalog())),
            emitter: Some(&managers.emitter),
            team_inspiration: 0,
        };
        let main_origin = CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(skill_id, "SkillDamage"),
        };
        let mut resolved_main_damage = None;
        if let Some(mut resolved) =
            damage::resolve_attack_command(&attack_plan, damage_runtime, main_origin)
        {
            if let HpCommand::Damage(damage) = &mut resolved.command {
                if damage.amount > 0
                    && let Some(amount) = fixed_damage
                {
                    damage.amount = amount;
                }
                damage.ignore_riposte = target_modifiers.ignore_riposte;
                resolved_main_damage = Some((*damage, resolved.fraction, resolved.base_rate));
                if let Some(command) = riposte_damage.as_ref().and_then(|producer| {
                    producer.hit(
                        *damage,
                        skill_id,
                        &shared_linked_attack_attributes,
                        managers,
                        damage_runtime,
                        determinism,
                    )
                }) {
                    riposte_additional_damage.push(PendingAdditionalHit::Resolved(LinkedHit {
                        target_uid,
                        commands: vec![command],
                    }));
                }
            }
            crit_count += i32::from(is_crit);
            if !replaces_generic_leech && let HpCommand::Damage(damage) = &mut resolved.command {
                let attack_rate = attack_attributes
                    .iter()
                    .filter(|(attr, _)| *attr == crate::engine::entity::attr::AttrId::LeechRate)
                    .map(|(_, delta)| *delta)
                    .sum();
                damage.leech = Some(damage::leech(
                    managers,
                    source_uid,
                    attack_rate,
                    damage.amount,
                ))
                .filter(|leech| leech.rate > 0 && leech.efficacy > 0);
            }
            if target_modifiers.force_critical
                && let HpCommand::Damage(hit) = &resolved.command
                && hit.effect_kind == crate::engine::manager::hp::DamageEffectKind::Critical
            {
                forced_critical_markers.push(RuleOp::EffectMarker(
                    crate::engine::skill::rule::output::EffectMarker::new(
                        hit.source_uid,
                        sonettobuf::effect_type_enum::EffectType::Mustcrit as i32,
                        0,
                        0,
                    )
                    .with_reserve_id(hit.target_uid),
                ));
            }
            damage_commands.push(resolved.command);
        }
        for (producer_index, (_, additional, uses_extra_lane, origin)) in
            additional.iter().enumerate()
        {
            if additional.requires_assassination && !assassination.assassinate {
                continue;
            }
            let rate =
                additional.rate(additional_main_target == Some(target_uid), *uses_extra_lane);
            if additional.formula
                == crate::engine::damage::DamageFormula::ResolvedHitProportionalAdditional
            {
                let additional_is_crit = determinism.roll_additional_crit(
                    skill_id,
                    source_uid,
                    additional.credited_source_uid,
                    target_uid,
                    damage::crit_chance(
                        additional.credited_source_uid,
                        target_uid,
                        pool,
                        managers,
                        &attack_plan.attack_attributes,
                    ),
                );
                let proportional_main = if additional_is_crit == is_crit {
                    resolved_main_damage
                } else {
                    damage::resolve_attack_command(
                        &AttackPlan {
                            is_crit: additional_is_crit,
                            ..attack_plan.clone()
                        },
                        damage_runtime,
                        main_origin,
                    )
                    .and_then(|resolved| match resolved.command {
                        HpCommand::Damage(damage) => {
                            Some((damage, resolved.fraction, resolved.base_rate))
                        }
                        _ => None,
                    })
                };
                if let Some(mut command) =
                    proportional_main.and_then(|(main, main_fraction, main_rate)| {
                        damage::resolve_proportional_additional_damage_command(
                            damage::ProportionalAdditionalDamageRequest {
                                main,
                                main_fraction: Some(main_fraction),
                                rate,
                                main_rate,
                                credited_source_uid: additional.credited_source_uid,
                                force_career_restraint: target_modifiers.force_career_restraint,
                                assassinate: assassination.assassinate,
                                origin: *origin,
                            },
                            damage_runtime,
                        )
                    })
                {
                    if let HpCommand::Damage(damage) = &mut command {
                        damage.ignore_riposte = target_modifiers.ignore_riposte;
                    }
                    additional_damage_by_producer[producer_index].push(
                        PendingAdditionalHit::Resolved(LinkedHit {
                            target_uid,
                            commands: vec![command],
                        }),
                    );
                }
            } else {
                let (mut additional_attributes, attack_bonus) = LinkedDamagePlan::attack_inputs(
                    &linked_attack_attributes,
                    &shared_linked_attack_attributes,
                    linked_modifiers.caster_attack_bonus,
                    linked_modifiers.caster_penetration,
                    action_owner_uid,
                    source_uid,
                    additional.credited_source_uid,
                );
                let additional_damage_type =
                    crate::engine::skill::buff_act::emitter_damage_type::source_type(
                        additional.credited_source_uid,
                        pool,
                        managers,
                    );
                additional_attributes.extend(
                    crate::engine::skill::buff_act::incoming_target_attack_attributes(
                        managers,
                        target_uid,
                        additional_damage_type,
                        is_big_skill,
                    ),
                );
                let additional_is_crit = determinism.roll_additional_crit(
                    skill_id,
                    source_uid,
                    additional.credited_source_uid,
                    target_uid,
                    damage::crit_chance(
                        additional.credited_source_uid,
                        target_uid,
                        pool,
                        managers,
                        &additional_attributes,
                    ),
                );
                if assassination.triggered_by_target {
                    let linked_assassination =
                        crate::engine::skill::buff_act::assassination::target_modifier(
                            managers,
                            additional.credited_source_uid,
                            target_uid,
                            false,
                            execution.assassination_marks_at_action_start.as_deref(),
                            execution
                                .assassination_rate_marks_at_action_start
                                .as_deref(),
                        );
                    if linked_assassination.final_damage_bonus != 0 {
                        additional_attributes.push((
                            crate::engine::entity::attr::AttrId::FinalDmgBonus,
                            linked_assassination.final_damage_bonus,
                        ));
                    }
                }
                let linked_crit_conversion_rate = linked_modifiers.critical_conversion_rate()
                    + crate::engine::skill::buff_act::crit_rate_alter::owner_conversion_rate(
                        additional.credited_source_uid,
                        &managers.buff,
                        &managers.hp,
                    )
                    + crate::engine::skill::buff_act::crit_rate_alter2::owner_conversion_rate(
                        additional.credited_source_uid,
                        &managers.buff,
                        &managers.hp,
                    )
                    + crate::engine::skill::buff_act::crit_rate_alter_by_other_buff::owner_conversion_rate(
                        additional.credited_source_uid,
                        &managers.buff,
                        &managers.hp,
                    );
                let linked_excess_crit = damage::excess_crit_rate(
                    additional.credited_source_uid,
                    target_uid,
                    pool,
                    managers,
                    &additional_attributes,
                );
                let (linked_converted, linked_critical_multiplier_remainder) =
                    split_excess_crit_conversion(linked_excess_crit, linked_crit_conversion_rate);
                if linked_converted != 0 {
                    additional_attributes.push((
                        crate::engine::entity::attr::AttrId::CriticalDmg,
                        linked_converted,
                    ));
                }
                additional_damage_by_producer[producer_index].push(PendingAdditionalHit::Deferred(
                    Box::new(DeferredAdditionalDamage {
                        source_uid: additional.credited_source_uid,
                        action_owner_uid,
                        target_uid,
                        skill_id,
                        rate,
                        attack_attributes: additional_attributes,
                        attack_bonus,
                        career_ratio_bonus: linked_modifiers.career_ratio_bonus,
                        attack_career: linked_modifiers.attack_career,
                        additional_attack_career: linked_modifiers.additional_attack_career,
                        force_career_restraint: linked_modifiers.force_career_restraint,
                        critical_multiplier_remainder: linked_critical_multiplier_remainder,
                        is_crit: additional_is_crit,
                        extra_skill_kind: execution.context.extra_skill_kind,
                        performs_extra_action: extra_action,
                        formula: additional.formula,
                        attack_replacement: additional.attack_replacement(managers),
                        credited_source_uid: additional.credited_source_uid,
                        assassination_triggered_by_target: assassination.triggered_by_target,
                        origin: *origin,
                        ignore_riposte: target_modifiers.ignore_riposte,
                    }),
                ));
            }
        }
    }
    let mut ordered_additional_damage = Vec::new();
    let mut order_producer_hits = |mut producer_hits: Vec<PendingAdditionalHit>, remove_buff_id| {
        let mut ordered_hits = Vec::new();
        for &target_uid in &additional_target_order {
            while let Some(index) = producer_hits
                .iter()
                .position(|hit| hit.target_uid() == target_uid)
            {
                ordered_hits.push(producer_hits.remove(index));
            }
        }
        if !ordered_hits.is_empty() {
            ordered_additional_damage.push(AdditionalDamageBatch {
                hits: ordered_hits,
                remove_buff_id,
            });
        }
    };
    order_producer_hits(riposte_additional_damage, None);
    for ((_, spec, _, _), producer_hits) in
        additional.into_iter().zip(additional_damage_by_producer)
    {
        order_producer_hits(
            producer_hits,
            (spec.remove_buff_id > 0).then_some(spec.remove_buff_id),
        );
    }
    if execution.planned_crits.is_none() {
        execution.record_crits(crit_count);
    } else if extra_forced_crits > 0 {
        execution.record_crits(extra_forced_crits);
    }
    let after_damage = rend
        .as_ref()
        .map(|rend| rend.after_damage_rule_ops())
        .unwrap_or_default();
    Ok(DamageOps {
        buff_act_frame_owner: rend.as_ref().and_then(|rend| rend.frame_owner()),
        before_damage: rend
            .as_ref()
            .map(|rend| rend.before_damage_rule_ops())
            .unwrap_or_default(),
        forced_critical_markers,
        damage: damage_commands,
        additional_damage: ordered_additional_damage,
        after_damage,
        main_target,
        avoided,
    })
}

pub(super) fn damage_targets(
    invocation: &SkillInvocation,
    battle: DamageTargeting<'_>,

    effect_skill_id: i32,
    determinism: &mut RoundDeterminism,
    execution: &mut SkillExecution,
    rend: Option<&crate::engine::skill::buff_act::emitter_rend_target::EmitterRendPlan>,
) -> (Vec<i64>, usize, usize) {
    let DamageTargeting {
        managers,
        pool,
        catalog,
    } = battle;
    let source_uid = invocation.plan.source_uid;
    let skill_id = invocation.plan.skill_id;
    let request = catalog.logic_request(effect_skill_id);
    if let Some(rend) = rend {
        let targets = rend.targets();
        let base_count = targets.len();
        execution.configured_targets = Some(targets.clone());
        return (targets, base_count, 0);
    }
    let mut targets = if execution.modifiers.redirected_damage_targets.is_empty() {
        execution.configured_targets.clone().unwrap_or_else(|| {
            if let Some(priority_target) =
                crate::engine::skill::buff_act::emitter_main_target::resolve(
                    managers, pool, source_uid,
                )
            {
                vec![priority_target]
            } else {
                TargetResolver::resolve_action_targets(
                    request,
                    skill_id,
                    source_uid,
                    pool,
                    determinism,
                    Some(managers),
                    execution.context,
                )
            }
        })
    } else {
        execution.modifiers.redirected_damage_targets.clone()
    };
    let base_count = catalog
        .target_limit(effect_skill_id)
        .max(managers.catalog().target_count(request.code).max(0) as usize)
        .max(1);
    let behavior_extra_count = execution.context.additional_skill_target_count.max(0) as usize;
    let extra_count =
        behavior_extra_count + execution.context.extra_damage_target_count.max(0) as usize;
    if extra_count > 0 {
        let total = base_count + extra_count;
        let extras = pool
            .enemies(source_uid, false)
            .iter()
            .map(|target| target.uid)
            .filter(|uid| !targets.contains(uid))
            .take(total.saturating_sub(targets.len()))
            .collect::<Vec<_>>();
        targets.extend(extras);
        targets.truncate(total);
    }
    execution.configured_targets = Some(targets.clone());
    (targets, base_count, behavior_extra_count)
}
