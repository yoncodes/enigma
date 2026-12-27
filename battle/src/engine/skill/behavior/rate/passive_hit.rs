use super::*;

pub(crate) fn emit_passive_hit_attributes(
    modifiers: &mut SkillModifiers,
    source_uid: i64,
    active_skill_id: i32,
    passive_skills: &[i32],
    runtime: RateRuntime<'_>,
    determinism: &mut RoundDeterminism,
    hit_scope: PassiveHitScope<'_>,
) {
    let RateRuntime {
        effects,
        managers,
        pool,
        context,
    } = runtime;
    let passive_skills = source_passives(source_uid, passive_skills, runtime);
    for passive_skill in &passive_skills {
        let Some(effect) = effects.get(*passive_skill) else {
            continue;
        };
        for slot in &effect.slots {
            let attribute_count_before = modifiers.attack_attributes.len();
            let caster_attack_before = modifiers.caster_attack_bonus;
            let career_ratio_before = modifiers.career_ratio_bonus;
            collect_attack_modifier_slot(
                modifiers,
                ModifierOwner {
                    uid: source_uid,
                    skill_id: *passive_skill,
                    hit_scope: PassiveHitScope {
                        active_attack_targets: hit_scope.active_attack_targets,
                        opening_target_buffs: hit_scope.opening_target_buffs.filter(|_| {
                            managers.entity.passive_source(source_uid, *passive_skill)
                                == PassiveSourceKind::Psychube
                        }),
                    },
                },
                active_skill_id,
                slot,
                runtime,
                determinism,
                ModifierRoute::SourceHit,
            );
            if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage)
                && (modifiers.attack_attributes.len() > attribute_count_before
                    || modifiers.caster_attack_bonus != caster_attack_before
                    || modifiers.career_ratio_bonus != career_ratio_before)
            {
                eprintln!(
                    "attack modifier owner={source_uid} passive={passive_skill} active_skill={active_skill_id} opcode={} attributes={:?} caster_attack_bonus={} career_ratio_bonus={}",
                    slot.behavior.spec.key.opcode,
                    &modifiers.attack_attributes[attribute_count_before..],
                    modifiers.caster_attack_bonus - caster_attack_before,
                    modifiers.career_ratio_bonus - career_ratio_before,
                );
            }
        }
    }

    magic_circle::emit_attributes(
        &mut modifiers.attack_attributes,
        source_uid,
        active_skill_id,
        crate::engine::skill::behavior::rate::RateRuntime {
            effects,
            managers,
            pool,
            context,
        },
        determinism,
        None,
    );
}

pub(super) fn source_passives(
    source_uid: i64,
    native_passives: &[i32],
    runtime: RateRuntime<'_>,
) -> Vec<i32> {
    let RateRuntime { managers, pool, .. } = runtime;
    let mut passive_skills = managers
        .entity
        .passive_override(source_uid)
        .unwrap_or(native_passives)
        .to_vec();
    if managers.passives_disabled(source_uid) {
        passive_skills.clear();
    }
    for link in managers.buff.passive_skill_links_for(source_uid) {
        if !passive_skills.contains(&link.skill_id) {
            passive_skills.push(link.skill_id);
        }
    }
    for skill_id in magic_circle::active_self_skills(source_uid, managers, pool) {
        if !passive_skills.contains(&skill_id) {
            passive_skills.push(skill_id);
        }
    }
    passive_skills
}
