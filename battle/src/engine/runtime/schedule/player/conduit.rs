use super::*;

pub fn run_conduit_phase(
    battle_catalog: crate::catalog::BattleCatalog,
    phase: ConduitPhase<'_>,
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &mut SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let ConduitPhase { fight, operations } = phase;
    let mut result = DrainResult::default();
    if crate::engine::round::outcome::battle_ended(fight, pool, managers) {
        return Ok(result);
    }
    let devices = operations
        .iter()
        .filter_map(|operation| Some((operation.uid?, operation.index?)))
        .enumerate()
        .map(|(index, (source_uid, selected_group))| (source_uid, selected_group, index as i32 + 1))
        .collect::<Vec<_>>();
    let mut used_free_skills = HashSet::new();
    loop {
        let mut pass_ran = false;
        for &(source_uid, selected_group, device_index) in &devices {
            let skills = managers
                .conduit
                .selected_skills(source_uid)
                .map_err(|error| DrainError::Command(error.into()))?;
            battle_catalog.extend_skill_roots(
                catalog,
                skills.iter().map(|skill| skill.skill_id),
                std::iter::empty(),
            );
            let mut ran = false;
            let mut stop_emitted_this_pass = false;
            for (position, skill) in skills.into_iter().enumerate() {
                let current_pool = pool.runtime_view(managers);
                let admission = crate::engine::runtime::conduit::admit(
                    managers,
                    &current_pool,
                    catalog,
                    determinism,
                    context,
                    crate::engine::runtime::conduit::ActivationRequest {
                        source_uid,
                        skill,
                        free_skill_used: used_free_skills.contains(&(source_uid, skill.skill_id)),
                    },
                );
                let Some(admission) =
                    admission.filter(|admission| admission.runtime_ready && admission.funded)
                else {
                    if !crate::engine::round::outcome::battle_ended(fight, pool, managers)
                        || !stop_emitted_this_pass
                    {
                        append(
                            &mut result,
                            drain::run_conduit_stop(
                                BattleAccess::new(managers, pool, catalog, determinism, context),
                                source_uid,
                                device_index,
                                position as i32 + 1,
                            )?,
                        );
                        stop_emitted_this_pass = true;
                    }
                    continue;
                };
                let cost_modifier = admission.cost_modifier;
                let frame_target_uid =
                    crate::engine::skill::target::TargetResolver::self_skill_anchor(
                        catalog,
                        &current_pool,
                        source_uid,
                        skill.skill_id,
                    );
                let action = drain::run_conduit_action(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    source_uid,
                    selected_group,
                    crate::engine::runtime::drain::ConduitSlot {
                        device_index,
                        skill_position: position as i32 + 1,
                    },
                    skill.skill_id,
                    frame_target_uid,
                    cost_modifier,
                )?;
                let restarted_devices = action
                    .outcomes
                    .iter()
                    .filter_map(|outcome| match outcome {
                        RuleOutcome::Conduit(
                            crate::engine::manager::conduit::ConduitChange::DeviceRestarted {
                                source_uid,
                                ..
                            },
                        ) => Some(*source_uid),
                        _ => None,
                    })
                    .collect::<HashSet<_>>();
                let group_changed = action.outcomes.iter().any(|outcome| {
                    matches!(
                        outcome,
                        RuleOutcome::Conduit(
                            crate::engine::manager::conduit::ConduitChange::SkillGroupChanged {
                                source_uid: changed_uid,
                                ..
                            }
                        ) if *changed_uid == source_uid
                    )
                });
                let can_repeat = skill.cost_value <= 0
                    && free_skill_consumed_remaining_buff(&action, source_uid);
                used_free_skills.retain(|(uid, _)| !restarted_devices.contains(uid));
                let activated = action.outcomes.iter().any(|outcome| {
                    matches!(
                        outcome,
                        RuleOutcome::Conduit(
                            crate::engine::manager::conduit::ConduitChange::SkillBegan {
                                source_uid: owner_uid, skill_id, ..
                            }
                        ) if *owner_uid == source_uid && *skill_id == skill.skill_id
                    )
                });
                append(&mut result, action);
                ran |= activated;
                if activated
                    && skill.cost_value <= 0
                    && !can_repeat
                    && !restarted_devices.contains(&source_uid)
                {
                    used_free_skills.insert((source_uid, skill.skill_id));
                }
                if group_changed {
                    break;
                }
            }
            if ran {
                pass_ran = true;
            }
        }
        if !pass_ran {
            break;
        }
    }
    Ok(result)
}
