use super::*;

pub(super) fn collect_attack_modifier_slot(
    modifiers: &mut crate::engine::skill::action::SkillModifiers,
    owner: ModifierOwner<'_>,
    active_skill_id: i32,
    slot: &SkillEffectSlot,
    runtime: RateRuntime<'_>,
    determinism: &mut RoundDeterminism,
    route: ModifierRoute,
) -> Option<crate::engine::skill::rule::DefinitionKey> {
    let ModifierOwner {
        uid: owner_uid,
        skill_id: owner_skill_id,
        hit_scope,
    } = owner;
    let RateRuntime {
        effects,
        managers,
        pool,
        mut context,
    } = runtime;
    if owner_skill_id != active_skill_id {
        context.logic_target = effects.logic_target(owner_skill_id);
    }
    let incoming_side = route == ModifierRoute::IncomingTarget;
    let incoming = condition_registry::attack_modifier_side(&slot.conditions)
        == Some(condition_registry::AttackModifierSide::IncomingTarget);
    if incoming != incoming_side {
        return None;
    }
    let definition = super::super::registry::find(&slot.behavior)?;
    let collect = definition.collect_attack_modifier?;
    if definition
        .supports_attack_modifier
        .is_some_and(|supports| !supports(managers, owner_skill_id, &slot.behavior))
    {
        return None;
    }
    let compiled = slot.compiled_route.as_ref().ok()?;
    let attack_modifier_drivers = compiled
        .branches
        .iter()
        .filter_map(|branch| match branch.driver {
            // An action-start trigger drives the same action's modifiers. Active-skill
            // `SourceOpening` (201) slots delegated via `target_from_condition` collect here;
            // passive `SourceOpening` slots execute via drain/opening_might and stay excluded.
            Some(crate::engine::skill::rule::route::ConditionDriver::Trigger(trigger))
                if (trigger.event == crate::engine::event::kind::EventKind::SkillAction
                    && accepts_skill_action_phase(route, trigger.phase))
                    || (matches!(
                        trigger.event,
                        crate::engine::event::kind::EventKind::SkillEffectStarted
                            | crate::engine::event::kind::EventKind::SkillEffectsPrepared
                    ) && trigger.phase
                        == Some(crate::engine::skill::action::SkillPhase::Immediate)) =>
            {
                Some(trigger.key)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let has_static_branch = compiled
        .branches
        .iter()
        .any(|branch| branch.driver.is_none());
    if !has_static_branch && attack_modifier_drivers.is_empty() {
        return None;
    }
    let mut condition_sets = has_static_branch
        .then(|| slot.conditions.clone())
        .into_iter()
        .collect::<Vec<_>>();
    condition_sets.extend(
        attack_modifier_drivers
            .into_iter()
            .map(|key| satisfied_conditions(&slot.conditions, key)),
    );
    let source_team = pool.team_type(owner_uid)?;
    let injury_at_opening = super::injury_count::uses_opening(slot);
    match route {
        ModifierRoute::InjuryOpening if !injury_at_opening => return None,
        ModifierRoute::SourceHit | ModifierRoute::ActiveSourceHit if injury_at_opening => {
            return None;
        }
        _ => {}
    }
    for conditions in condition_sets {
        let rate_count_before = modifiers.rates.len();
        let targets = TargetResolver::resolve(
            &slot.target,
            active_skill_id,
            owner_uid,
            pool,
            determinism,
            Some(managers),
            context,
        );
        let current_hit_target = context
            .hit_target_uid
            .ne(&0)
            .then_some(context.hit_target_uid)
            .or_else(|| (context.runtime_target_uid != 0).then_some(context.runtime_target_uid));
        let modifier_subject = if incoming_side {
            (context.hit_source_uid != 0).then_some(context.hit_source_uid)
        } else {
            current_hit_target
        };
        let targets_owner = targets.contains(&owner_uid);
        let targets_subject =
            modifier_subject.is_some_and(|target_uid| targets.contains(&target_uid));
        let uses_current_hit_target = slot.target_from_condition
            && slot.condition_target.code == 0
            && !targets_owner
            && !targets_subject
            && modifier_subject.is_some();
        let applies_to_current_attack = targets_owner || targets_subject || uses_current_hit_target;
        if !applies_to_current_attack {
            continue;
        }
        let evaluate_condition_targets =
            |condition_targets: &[i64], condition_context: TargetContext| {
                hit_scope
                    .opening_target_buffs
                    .and_then(|snapshot| snapshot.matches(slot, condition_targets))
                    .map_or_else(
                        || {
                            conditions_fire_count(
                                &conditions,
                                owner_uid,
                                condition_targets,
                                Some(managers),
                                pool,
                                condition_context,
                            )
                        },
                        i32::from,
                    )
            };
        let is_source_runtime_condition = !incoming_side
            && targets_owner
            && !slot.target_from_condition
            && slot.target.code == crate::engine::skill::target::request::SOURCE_TARGET_CODE;
        let fire_count =
            if condition_registry::conditions_use_active_skill_target_group(&conditions) {
                evaluate_condition_targets(&targets, context)
            } else if uses_current_hit_target || slot.target_from_condition && targets_subject {
                evaluate_condition_targets(&[modifier_subject.unwrap_or_default()], context)
            } else if is_source_runtime_condition
                && crate::engine::skill::target::resolve::uses_active_attack_targets(
                    slot.condition_target.code,
                )
                && !hit_scope.active_attack_targets.is_empty()
            {
                hit_scope
                    .active_attack_targets
                    .iter()
                    .copied()
                    .map(|attack_target_uid| {
                        let mut candidate_context = context;
                        candidate_context.hit_target_uid = attack_target_uid;
                        candidate_context.runtime_target_uid = attack_target_uid;
                        let candidate_targets = TargetResolver::resolve(
                            &slot.condition_target,
                            active_skill_id,
                            owner_uid,
                            pool,
                            determinism,
                            Some(managers),
                            candidate_context,
                        );
                        evaluate_condition_targets(&candidate_targets, candidate_context)
                    })
                    .max()
                    .unwrap_or(0)
            } else {
                let mut condition_context = context;
                if is_source_runtime_condition
                    && let Some(primary_target_uid) = context.active_skill_primary_target
                {
                    condition_context.runtime_target_uid = primary_target_uid;
                }
                let condition_targets = TargetResolver::resolve(
                    &slot.condition_target,
                    active_skill_id,
                    owner_uid,
                    pool,
                    determinism,
                    Some(managers),
                    condition_context,
                );
                evaluate_condition_targets(&condition_targets, condition_context)
            };
        let collect_count =
            if let Some(has_committed) = definition.collect_attack_modifier_from_committed_state {
                i32::from(has_committed(
                    managers,
                    context.hit_source_uid,
                    &slot.behavior,
                ))
            } else {
                fire_count.max(0)
            };
        if collect_count == 0 {
            continue;
        }
        let modifier_target_uid =
            if incoming_side || ((targets_subject || uses_current_hit_target) && !targets_owner) {
                modifier_subject.unwrap_or_default()
            } else {
                0
            };
        let mut collected = false;
        for _ in 0..collect_count {
            let mut target_context = context;
            collected |= collect(
                AttackModifierContext {
                    operation: BehaviorOpContext {
                        source_uid: owner_uid,
                        source_team,
                        target_uid: modifier_target_uid,
                        active_skill_id,
                        transfer_count: 1,
                        event: None,
                        managers,
                        pool,
                        determinism,
                        modifiers,
                        target: &mut target_context,
                    },
                    owner_skill_id,
                    targets_caster: !incoming_side
                        && targets_owner
                        && slot.target.code
                            == crate::engine::skill::target::request::SOURCE_TARGET_CODE,
                    conditions: &conditions,
                },
                &slot.behavior,
            );
        }
        if collected {
            if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage)
                && modifiers.rates.len() > rate_count_before
            {
                eprintln!(
                    "attack modifier rate route={route:?} owner={owner_uid} skill={owner_skill_id} active_skill={active_skill_id} opcode={} rates={:?}",
                    slot.behavior.spec.key.opcode,
                    &modifiers.rates[rate_count_before..],
                );
            }
            let injury_key = team_injury_count_key(&conditions);
            if route == ModifierRoute::InjuryOpening {
                return injury_key;
            }
            modifiers.consume_team_injury_count_round =
                modifiers.consume_team_injury_count_round.or(injury_key);
            return None;
        }
    }
    None
}

fn team_injury_count_key(
    conditions: &[crate::engine::skill::condition::ParsedCondition],
) -> Option<crate::engine::skill::rule::DefinitionKey> {
    conditions
        .iter()
        .find_map(|condition| match &condition.kind {
            crate::engine::skill::condition::ParsedConditionKind::TeamInjuryCountRound {
                ..
            } => crate::engine::skill::condition::registry::find_key(
                condition.opcode,
                &condition.type_name,
            )
            .map(|definition| definition.key),
            crate::engine::skill::condition::ParsedConditionKind::Any(groups) => {
                groups.iter().find_map(|group| team_injury_count_key(group))
            }
            _ => None,
        })
}

pub fn emit_passive_attack_attributes(
    modifiers: &mut crate::engine::skill::action::SkillModifiers,
    source_uid: i64,
    active_skill_id: i32,
    passive_skills: &[i32],
    runtime: RateRuntime<'_>,
    determinism: &mut RoundDeterminism,
) {
    emit_passive_hit_attributes(
        modifiers,
        source_uid,
        active_skill_id,
        passive_skills,
        runtime,
        determinism,
        PassiveHitScope::default(),
    );
}

pub fn emit_active_target_attack_attributes(
    modifiers: &mut crate::engine::skill::action::SkillModifiers,
    source_uid: i64,
    effect_skill_id: i32,
    active_skill_id: i32,
    runtime: RateRuntime<'_>,
    determinism: &mut RoundDeterminism,
) {
    let Some(effect) = runtime.effects.get(effect_skill_id) else {
        return;
    };
    for slot in effect
        .slots
        .iter()
        .filter(|slot| slot.target_from_condition)
    {
        collect_attack_modifier_slot(
            modifiers,
            ModifierOwner {
                uid: source_uid,
                skill_id: effect_skill_id,
                hit_scope: PassiveHitScope::default(),
            },
            active_skill_id,
            slot,
            runtime,
            determinism,
            ModifierRoute::ActiveSourceHit,
        );
    }
}

fn accepts_skill_action_phase(
    route: ModifierRoute,
    phase: Option<crate::engine::skill::action::SkillPhase>,
) -> bool {
    match route {
        ModifierRoute::ActiveSourceHit => matches!(
            phase,
            None | Some(crate::engine::skill::action::SkillPhase::SourceOpening)
                | Some(crate::engine::skill::action::SkillPhase::Immediate)
                | Some(crate::engine::skill::action::SkillPhase::Damage)
        ),
        ModifierRoute::SourceHit | ModifierRoute::IncomingTarget | ModifierRoute::InjuryOpening => {
            matches!(
                phase,
                None | Some(crate::engine::skill::action::SkillPhase::Immediate)
                    | Some(crate::engine::skill::action::SkillPhase::Damage)
            )
        }
    }
}

pub(crate) fn active_modifiers(
    source_uid: i64,
    skill_id: i32,
    target_uid: i64,
    runtime: RateRuntime<'_>,
    determinism: &RoundDeterminism,
) -> SkillModifiers {
    let Some(effect) = runtime.effects.get(skill_id) else {
        return SkillModifiers::default();
    };
    let mut modifiers = SkillModifiers::default();
    let mut determinism = determinism.clone();
    let mut context = runtime.context;
    context.hit_source_uid = source_uid;
    context.hit_target_uid = target_uid;
    context.runtime_target_uid = target_uid;
    for slot in &effect.slots {
        collect_attack_modifier_slot(
            &mut modifiers,
            ModifierOwner {
                uid: source_uid,
                skill_id,
                hit_scope: PassiveHitScope::default(),
            },
            skill_id,
            slot,
            RateRuntime { context, ..runtime },
            &mut determinism,
            ModifierRoute::ActiveSourceHit,
        );
    }
    modifiers
}

#[derive(Debug, Default)]
pub(crate) struct IncomingTargetAttackModifiers {
    pub modifiers: SkillModifiers,
    pub attacker_attributes: Vec<(crate::engine::entity::attr::AttrId, i32)>,
}

pub(crate) fn incoming_target_attack_modifiers(
    source_uid: i64,
    target_uid: i64,
    active_skill_id: i32,
    runtime: RateRuntime<'_>,
    determinism: &mut RoundDeterminism,
) -> SkillModifiers {
    collect_incoming_target_attack_modifiers(
        source_uid,
        target_uid,
        active_skill_id,
        runtime,
        determinism,
    )
    .modifiers
}

pub(crate) fn collect_incoming_target_attack_modifiers(
    source_uid: i64,
    target_uid: i64,
    active_skill_id: i32,
    runtime: RateRuntime<'_>,
    determinism: &mut RoundDeterminism,
) -> IncomingTargetAttackModifiers {
    let RateRuntime {
        effects,
        managers,
        pool,
        mut context,
    } = runtime;
    if pool.entity(target_uid).is_none() || pool.entity(source_uid).is_none() {
        return IncomingTargetAttackModifiers::default();
    }
    context.hit_source_uid = source_uid;
    context.hit_target_uid = target_uid;
    context.event_source_uid = source_uid;
    context.runtime_target_uid = source_uid;
    // Attacks without a queued card can reach the damage pass before the hit
    // event has filled in the rank. Use the same skill as the eventual hit.
    if context.active_skill_rank == 0 {
        context.active_skill_rank = managers.catalog().skill_rank(active_skill_id);
    }
    let mut passive_skills = managers
        .entity
        .passive_override(target_uid)
        .or_else(|| {
            pool.entity(target_uid)
                .map(|target| target.passive_skills.as_slice())
        })
        .unwrap_or_default()
        .to_vec();
    if managers.passives_disabled(target_uid) {
        passive_skills.clear();
    }
    for link in managers.buff.passive_skill_links_for(target_uid) {
        if !passive_skills.contains(&link.skill_id) {
            passive_skills.push(link.skill_id);
        }
    }
    if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage) {
        eprintln!(
            "incoming modifier scan owner={target_uid} active_skill={active_skill_id} passives={passive_skills:?}"
        );
    }
    let mut modifiers = SkillModifiers::default();
    let mut attacker_attributes = Vec::new();
    modifiers.attack_attributes.extend(
        crate::engine::skill::buff_act::hedone_fix_attr::incoming_attributes(
            managers,
            target_uid,
            managers.conduit.owns_skill(source_uid, active_skill_id),
        ),
    );
    for passive_skill in passive_skills {
        if context.target_observed_extra_action {
            let attributes = managers
                .buff
                .definition_features(passive_skill)
                .iter()
                .filter_map(
                    crate::engine::skill::buff_act::attr_only_cal_damage_attack::extra_action_attribute,
                )
                .collect::<Vec<_>>();
            modifiers.attack_attributes.extend_from_slice(&attributes);
            modifiers.shared_attack_attributes.extend(attributes);
        }
        let Some(effect) = effects.get(passive_skill) else {
            continue;
        };
        for slot in &effect.slots {
            let attribute_count_before = modifiers.attack_attributes.len();
            let career_ratio_before = modifiers.career_ratio_bonus;
            collect_attack_modifier_slot(
                &mut modifiers,
                ModifierOwner {
                    uid: target_uid,
                    skill_id: passive_skill,
                    hit_scope: PassiveHitScope::default(),
                },
                active_skill_id,
                slot,
                RateRuntime {
                    effects,
                    managers,
                    pool,
                    context,
                },
                determinism,
                ModifierRoute::IncomingTarget,
            );
            if crate::engine::skill::target::resolve::targets_event_source(slot.target.code)
                && modifiers.attack_attributes.len() > attribute_count_before
            {
                attacker_attributes
                    .extend_from_slice(&modifiers.attack_attributes[attribute_count_before..]);
            }
            if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage)
                && (modifiers.attack_attributes.len() > attribute_count_before
                    || modifiers.career_ratio_bonus != career_ratio_before)
            {
                eprintln!(
                    "incoming modifier owner={target_uid} passive={passive_skill} active_skill={active_skill_id} opcode={} attributes={:?} career_ratio_bonus={}",
                    slot.behavior.spec.key.opcode,
                    &modifiers.attack_attributes[attribute_count_before..],
                    modifiers.career_ratio_bonus - career_ratio_before,
                );
            }
        }
    }
    IncomingTargetAttackModifiers {
        modifiers,
        attacker_attributes,
    }
}
