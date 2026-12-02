use crate::{
    catalog::BattleCatalog,
    engine::skill::{
        behavior::classify::BehaviorKind,
        condition::registry,
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::{DefinitionKey, route::ConditionDriver},
    },
};

pub struct OpposingArrayRouteGap<'a> {
    pub field_id: i32,
    pub skill_id: i32,
    pub effect_id: i32,
    pub slot: &'a SkillEffectSlot,
    pub key: DefinitionKey,
    pub driver: ConditionDriver,
}

pub(crate) fn supports_setup(key: DefinitionKey) -> bool {
    registry::find_key(key.opcode, key.type_name)
        .is_some_and(|definition| definition.opposing_array_setup)
}

pub fn route_gaps<'a>(
    behavior: &ParsedBehavior,
    skills: &'a SkillEffectCatalog,
) -> Vec<OpposingArrayRouteGap<'a>> {
    if behavior.spec.kind != BehaviorKind::AddMagicCircle {
        return Vec::new();
    }
    let Some(field_id) = behavior.arg(0) else {
        return Vec::new();
    };
    let Some(field) =
        BattleCatalog::try_global().and_then(|catalog| catalog.magic_circle(field_id))
    else {
        return Vec::new();
    };

    let mut gaps = Vec::new();
    for skill_id in field.enemy_skills {
        let Some(effect) = skills.get(skill_id) else {
            continue;
        };
        for slot in &effect.slots {
            let Ok(route) = &slot.compiled_route else {
                continue;
            };
            for branch in &route.branches {
                let (Some(driver), Some(key)) = (branch.driver, branch.driver_key()) else {
                    continue;
                };
                if matches!(driver, ConditionDriver::Setup(_)) && supports_setup(key) {
                    continue;
                }
                gaps.push(OpposingArrayRouteGap {
                    field_id,
                    skill_id,
                    effect_id: effect.skill_id,
                    slot,
                    key,
                    driver,
                });
            }
        }
    }
    gaps
}
