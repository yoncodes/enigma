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

pub(crate) fn setup_by_side(key: DefinitionKey) -> Option<bool> {
    match registry::find_key(key.opcode, key.type_name)?.opposing_array? {
        registry::OpposingArrayRoute::SetupPerEntrant => Some(false),
        registry::OpposingArrayRoute::SetupBySide => Some(true),
        registry::OpposingArrayRoute::Event => None,
    }
}

pub(crate) fn supports_event(key: DefinitionKey) -> bool {
    registry::find_key(key.opcode, key.type_name).is_some_and(|definition| {
        definition.opposing_array == Some(registry::OpposingArrayRoute::Event)
    })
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
                let supported = match driver {
                    ConditionDriver::Setup(_) => setup_by_side(key).is_some(),
                    ConditionDriver::Trigger(_) => supports_event(key),
                };
                if supported {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposing_array_requires_exact_keys_even_for_identical_event_phases() {
        assert!(supports_event(DefinitionKey::new(302, "None")));
        assert!(!supports_event(DefinitionKey::new(306, "None")));
        assert!(!supports_event(DefinitionKey::new(302, "HasBuff")));
        assert!(supports_event(DefinitionKey::new(502210, "ActiveUseSkill")));
        assert!(!supports_event(DefinitionKey::new(210, "None")));
        assert_eq!(setup_by_side(DefinitionKey::new(100, "None")), Some(false));
        assert_eq!(setup_by_side(DefinitionKey::new(101, "None")), Some(true));
        assert_eq!(setup_by_side(DefinitionKey::new(104, "None")), Some(true));
        assert_eq!(setup_by_side(DefinitionKey::new(102, "None")), None);
        assert_eq!(setup_by_side(DefinitionKey::new(301, "None")), None);
    }
}
