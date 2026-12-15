use super::*;
use crate::engine::skill::{
    behavior::classify::BehaviorSpec, effect::SkillEffectCatalog, target::TargetRequest,
};

#[test]
fn pooled_moxie_requires_exact_assist_power_route_in_version_seven() {
    let data = crate::test_support::game_data();
    let catalog = SkillEffectCatalog::from_roots(data, [1251002], []);
    let slot = &catalog.get(1251002).unwrap().slots[0];

    assert_eq!(
        PooledMoxie::for_slot(slot, FightVersion::V7).map(|rule| rule.threshold),
        Some(5)
    );
    assert!(PooledMoxie::for_slot(slot, FightVersion::V6).is_none());

    let mut other = slot.clone();
    other.behavior.spec = BehaviorSpec::new(50037, "ChangePower");
    assert!(PooledMoxie::for_slot(&other, FightVersion::V7).is_none());

    let mut other = slot.clone();
    other.target = TargetRequest {
        code: 102,
        raw: Vec::new(),
    };
    other.condition_target = other.target.clone();
    assert!(PooledMoxie::for_slot(&other, FightVersion::V7).is_none());
}

#[test]
fn pooled_moxie_uses_configured_threshold_and_skips_single_point_rules() {
    let data = crate::test_support::game_data();
    let catalog = SkillEffectCatalog::from_roots(data, [123900402, 1251002], []);

    let single_point_slot = &catalog.get(123900402).unwrap().slots[0];
    assert!(PooledMoxie::for_slot(single_point_slot, FightVersion::V7).is_none());

    let slot = &catalog.get(1251002).unwrap().slots[0];
    let with_threshold = |threshold| {
        let mut custom = slot.clone();
        let ParsedConditionKind::Any(groups) = &mut custom.conditions[0].kind else {
            panic!("expected Any condition group on pooled Moxie slot");
        };
        for group in groups {
            for condition in group {
                let ParsedConditionKind::ExPointIncrChange {
                    threshold: value, ..
                } = &mut condition.kind
                else {
                    panic!("expected ExPointIncrChange arm in pooled Moxie group");
                };
                *value = threshold;
            }
        }
        custom
    };

    assert_eq!(
        PooledMoxie::for_slot(&with_threshold(3), FightVersion::V7).map(|rule| rule.threshold),
        Some(3)
    );
    assert!(PooledMoxie::for_slot(&with_threshold(1), FightVersion::V7).is_none());
}
