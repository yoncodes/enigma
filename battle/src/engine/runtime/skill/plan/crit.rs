use super::*;

pub(in super::super) fn split_excess_crit_conversion(
    excess_crit: i32,
    conversion_rate: i32,
) -> (i32, i32) {
    let numerator = i64::from(excess_crit) * i64::from(conversion_rate);
    ((numerator / 1000) as i32, (numerator % 1000) as i32)
}

pub(in super::super) fn plan_crits(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    effect_skill_id: i32,
    determinism: &mut RoundDeterminism,
    execution: &mut SkillExecution,
) {
    let source_uid = invocation.plan.source_uid;
    let skill_id = invocation.plan.skill_id;
    let rend = crate::engine::skill::buff_act::emitter_rend_target::resolve(
        managers,
        pool,
        source_uid,
        execution.context.emitter_attack_index,
        execution.context.emitter_attack_max,
    );
    let (targets, _, _) = damage_targets(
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
    let extra_action = performs_extra_action(invocation, execution);
    let source_damage_type = crate::engine::skill::buff_act::emitter_damage_type::source_type(
        source_uid, pool, managers,
    );
    let is_big_skill = catalog.is_big_skill(skill_id);
    let planned = targets
        .into_iter()
        .map(|target_uid| {
            let mut attack_attributes = execution.modifiers.attack_attributes.clone();
            attack_attributes.extend(
                crate::engine::skill::buff_act::ultimate_attribute::attributes(
                    managers,
                    source_uid,
                    is_big_skill,
                ),
            );
            attack_attributes.extend(
                crate::engine::skill::buff_act::incoming_target_attack_attributes(
                    managers,
                    target_uid,
                    source_damage_type,
                    is_big_skill,
                ),
            );
            let is_crit = determinism.roll_hidden_crit(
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
            );
            (target_uid, is_crit)
        })
        .collect::<Vec<_>>();
    execution.record_crits(planned.iter().filter(|(_, is_crit)| *is_crit).count() as i32);
    execution.planned_crits = Some(planned);
}

pub(in super::super) fn forces_critical(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    execution: &SkillExecution,
) -> bool {
    crate::engine::skill::buff_act::must_crit_and_fix_temp_attr::active_forces_critical(
        invocation.plan.source_uid,
        managers,
        performs_extra_action(invocation, execution),
    )
}

pub(super) fn planned_crit_chance(
    source_uid: i64,
    target_uid: i64,
    managers: &BattleManagers,
    pool: &TargetPool,
    execution: &SkillExecution,
    extra_action: bool,
    attack_attributes: &[(crate::engine::entity::attr::AttrId, i32)],
) -> i32 {
    if execution.modifiers.force_critical
        || crate::engine::skill::buff_act::must_crit_and_fix_temp_attr::active_forces_critical(
            source_uid,
            managers,
            extra_action,
        )
    {
        return 1000;
    }
    damage::crit_chance(source_uid, target_uid, pool, managers, attack_attributes)
}
