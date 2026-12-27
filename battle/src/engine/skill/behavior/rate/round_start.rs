use crate::engine::{
    entity::attr::AttrId,
    runtime::determinism::RoundDeterminism,
    skill::{
        behavior::{
            rate::{RateRuntime, passive_hit},
            registry::ATTR_FIX_KEY,
        },
        condition::{
            ParsedConditionKind, conditions_fire_count,
            registry::ROUND_START_STATUS_CATEGORY_TYPE_COUNT_KEY,
        },
        effect::SkillEffectSlot,
        rule::{RuleDescriptor, RuleDomain, SetupStage, route::ConditionDriver, setup_priority},
        target::{TargetResolver, request::SOURCE_TARGET_CODE},
    },
};

pub(crate) fn is_round_start_attribute_slot(slot: &SkillEffectSlot) -> bool {
    slot.behavior.spec.is(ATTR_FIX_KEY)
        && slot.compiled_route.as_ref().is_ok_and(|route| {
            route.branches.iter().any(|branch| {
                matches!(
                    branch.driver,
                    Some(ConditionDriver::Setup(setup))
                        if setup.stage == SetupStage::RoundStartCondition
                            && setup.priority == setup_priority::CONDITION_BEFORE_DURATION
                )
            })
        })
}

pub(super) fn supports_slot(slot: &SkillEffectSlot) -> bool {
    if !is_round_start_attribute_slot(slot) {
        return true;
    }
    matches!(
        slot.behavior.args.as_slice(),
        [raw_attr, _] if AttrId::from_raw(*raw_attr) == Some(AttrId::DmgHeal)
    ) && !slot.target_from_condition
        && slot.target.code == SOURCE_TARGET_CODE
        && slot.target.raw.is_empty()
        && slot.condition_target.code == SOURCE_TARGET_CODE
        && slot.condition_target.raw.is_empty()
        && matches!(
            slot.conditions.as_slice(),
            [condition]
                if ROUND_START_STATUS_CATEGORY_TYPE_COUNT_KEY
                    .matches(condition.opcode, &condition.type_name)
                    && matches!(
                        condition.kind,
                        ParsedConditionKind::PerStatusCategoryTypeCount { .. }
                    )
        )
        && slot.compiled_route.as_ref().is_ok_and(|route| {
            matches!(route.branches.as_slice(), [branch] if {
                matches!(
                    branch.driver,
                    Some(ConditionDriver::Setup(setup))
                        if setup.key == ROUND_START_STATUS_CATEGORY_TYPE_COUNT_KEY
                            && setup.stage == SetupStage::RoundStartCondition
                            && setup.priority == setup_priority::CONDITION_BEFORE_DURATION
                ) && branch.conditions.as_slice()
                    == [RuleDescriptor::new(
                        RuleDomain::Condition,
                        ROUND_START_STATUS_CATEGORY_TYPE_COUNT_KEY,
                    )]
            })
        })
}

pub(crate) fn damage_heal_attribute_delta(
    owner_uid: i64,
    runtime: RateRuntime<'_>,
    determinism: &mut RoundDeterminism,
) -> i32 {
    let Some(entity) = runtime.pool.entity(owner_uid) else {
        return 0;
    };
    let passive_skills = passive_hit::source_passives(owner_uid, &entity.passive_skills, runtime);
    let mut total = 0_i32;
    for skill_id in passive_skills {
        let Some(effect) = runtime.effects.get(skill_id) else {
            continue;
        };
        for slot in &effect.slots {
            if !is_round_start_attribute_slot(slot) || !supports_slot(slot) {
                continue;
            }
            let [_, delta] = slot.behavior.args.as_slice() else {
                continue;
            };
            if *delta == 0 {
                continue;
            }
            let condition_targets = TargetResolver::resolve(
                &slot.condition_target,
                skill_id,
                owner_uid,
                runtime.pool,
                determinism,
                Some(runtime.managers),
                runtime.context,
            );
            let repeats = conditions_fire_count(
                &slot.conditions,
                owner_uid,
                &condition_targets,
                Some(runtime.managers),
                runtime.pool,
                runtime.context,
            );
            if repeats > 0 {
                total = total.saturating_add(delta.saturating_mul(repeats));
            }
        }
    }
    total
}
