use super::*;
use crate::engine::skill::{condition::registry, effect::SkillEffectCatalog};

#[test]
fn target_count_power_settles_with_the_attack_and_buff_delivery_keeps_its_lane() {
    crate::test_support::init_config();
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [116330030, 106312031], []);
    let power = &catalog.get(116330030).unwrap().slots[3];
    let buff = &catalog.get(106312031).unwrap().slots[1];
    let definition = registry::find_key(53209, "HurtNumType").unwrap();
    assert_eq!(power.behavior.spec.kind, BehaviorKind::ChangePower);
    assert_eq!(buff.behavior.spec.kind, BehaviorKind::AddBuff);
    assert_eq!(
        definition.reaction_timing.resolve_slot(
            Default::default(),
            Some(power),
            definition.key,
            Default::default(),
        ),
        ReactionTiming::AttackedSkills
    );
    assert_eq!(
        definition.reaction_timing.resolve_slot(
            Default::default(),
            Some(buff),
            definition.key,
            Default::default(),
        ),
        ReactionTiming::AfterSharedHit
    );
}
