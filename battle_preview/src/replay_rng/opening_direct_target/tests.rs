use super::*;
use sonettobuf::{ActEffect, FightEntityInfo};

#[test]
fn opening_direct_aim_requires_one_owned_child_and_a_live_opponent() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [116320062], []);
    let team = |uid| FightTeam {
        entitys: vec![FightEntityInfo {
            uid: Some(uid),
            current_hp: Some(100),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(team(10)),
        defender: Some(team(-2)),
        ..Default::default()
    };
    let nested = |source_uid, target_uid| ActEffect {
        fight_step: Some(FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(40211821),
            from_id: Some(source_uid),
            to_id: Some(target_uid),
            ..Default::default()
        }),
        ..Default::default()
    };
    let parent = |effects| FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(116320062),
        from_id: Some(-2),
        act_effect: effects,
        ..Default::default()
    };
    let round = |steps| FightRound {
        fight_step: steps,
        ..Default::default()
    };

    let trusted = parent(vec![nested(-2, 10)]);
    let expected = choices(&catalog, &fight, &round(vec![trusted.clone()]));
    assert_eq!(expected.len(), 1);
    assert_eq!(expected[0].targets, [10]);
    assert_eq!(expected[0].source_uid, -2);
    assert!(choices(&catalog, &fight, &round(vec![trusted.clone(), trusted])).is_empty());
    for unproven in [
        parent(vec![nested(-2, 10), nested(-2, 10)]),
        parent(vec![nested(-2, -2)]),
        parent(vec![nested(-3, 10)]),
    ] {
        assert!(choices(&catalog, &fight, &round(vec![unproven.clone()])).is_empty());
        assert!(
            choices(
                &catalog,
                &fight,
                &round(vec![parent(vec![nested(-2, 10)]), unproven])
            )
            .is_empty()
        );
    }
}
