use super::*;

// 307402 tier 3 and 4 use different summoned IDs even at the same portrait.
// The two active skills and both passives are the configured level-one incantations.
const FACETS: [(i32, i32, i32, i32, i32, i32); 10] = [
    (307401113, 307401213, 30740141, 307401613, 15001, 15002),
    (307401113, 307401213, 30740143, 307401623, 15001, 15002),
    (307401143, 307401213, 30740145, 307401633, 15003, 15002),
    (307401013, 307401243, 30740147, 307401653, 15003, 15002),
    (307401173, 307401273, 30740146, 307401643, 15003, 15004),
    (307401114, 307401214, 307401414, 307401614, 150013, 150023),
    (307401114, 307401214, 307401434, 307401624, 150013, 150023),
    (307401144, 307401214, 307401454, 307401634, 150033, 150023),
    (307401014, 307401244, 307401474, 307401654, 150033, 150023),
    (307401174, 307401274, 307401464, 307401644, 150033, 150043),
];

fn encounter(first: i32, second: i32, passives: &[i32], eureka: i32) -> Fight {
    let unit = |uid, model_id, team, position, hp| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let owner = FightEntityInfo {
        skill_group1: vec![first],
        skill_group2: vec![second],
        passive_skill: passives.to_vec(),
        ex_point: Some(1),
        ex_point_max: Some(5),
        power_infos: vec![PowerInfo {
            power_id: Some(EUREKA_RESOURCE_ID),
            num: Some(eureka),
            max: Some(5),
        }],
        ..unit(10, 3074, 1, 1, 10_000)
    };
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner, unit(11, 3001, 1, 2, 8000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                unit(-1, 10001, 2, 1, 100_000),
                unit(-2, 10001, 2, 2, 100_000),
            ],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn cast(fight: &Fight, managers: &mut BattleManagers, skill: i32) -> DrainResult {
    let db = crate::test_support::game_data();
    let pool = TargetPool::from_fight(fight);
    let catalog = SkillEffectCatalog::from_fight(db, fight);
    assert!(
        catalog.issues(skill).is_empty(),
        "{skill}: {:?}",
        catalog.issues(skill)
    );
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: skill,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(if catalog.is_attack(skill) { -1 } else { 10 });
    let mut rng = RoundDeterminism::with_seed(421);
    rng.enqueue_hidden_crits(skill, 10, [false; 4]);
    run_action(
        BattleAccess::new(
            managers,
            &pool,
            &catalog,
            &mut rng,
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap()
}

#[test]
fn configured_planting_uses_level_then_count_for_both_ezra_facets() {
    crate::test_support::init_config();
    for (attack, support, red, blue) in [
        (30740113, 30740123, 15001, 15002),
        (307401131, 307401231, 150011, 150021),
        (307401113, 307401213, 15001, 15002),
        (307401114, 307401214, 150013, 150023),
    ] {
        let fight = encounter(attack, support, &[], 0);
        for (skill, species) in [(attack, red), (support, blue)] {
            let mut managers = BattleManagers::seeded(&fight);
            let action = cast(&fight, &mut managers, skill);
            assert_eq!(managers.summon.count(10, species, 1), 2, "{skill}");
            let mut projected = FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            };
            managers.summon.sync_entity(&mut projected);
            assert_eq!(
                projected
                    .summoned_list
                    .iter()
                    .map(|s| s.uid)
                    .collect::<Vec<_>>(),
                [Some(2), Some(3)]
            );
            crate::engine::packet::timeline::project_test(&action.frames).unwrap();
        }
    }
}

#[test]
fn full_group_charges_both_allies_once_and_grows_existing_species_for_each_spell() {
    crate::test_support::init_config();
    for (attack, support, _, passive, red, blue) in FACETS {
        let fight = encounter(attack, support, &[passive], 0);
        for skill in [attack, support] {
            let mut managers = BattleManagers::seeded(&fight);
            managers.summon.add(10, 10, red, 1, 1);
            managers.summon.add(10, 10, blue, 1, 1);
            let result = cast(&fight, &mut managers, skill);
            let lost = result
                .events
                .iter()
                .filter_map(|event| match event {
                    BattleEvent::HpLost {
                        target_uid,
                        source_uid: 10,
                        amount,
                        ..
                    } if *target_uid > 0 => Some((*target_uid, *amount)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(lost.len(), 3, "{passive} {skill}: {lost:?}");
            assert!(lost.contains(&(11, 800)), "{passive} {skill}: {lost:?}");
            assert_eq!(managers.summon.count(10, red, 2), 1, "{passive} {skill}");
            assert_eq!(managers.summon.count(10, blue, 2), 1, "{passive} {skill}");
            assert_eq!(managers.summon.total(10, 0), 2, "{passive} {skill}");
        }
    }
}

#[test]
fn two_identical_mushrooms_spend_eureka_on_growth_or_moxie_without_overplanting() {
    crate::test_support::init_config();
    for (attack, support, matching, passive, red, blue) in FACETS {
        let fight = encounter(attack, support, &[matching, passive], 2);
        for (skill, species) in [(attack, red), (support, blue)] {
            for held in [red, blue] {
                let mut managers = BattleManagers::seeded(&fight);
                managers.summon.add(10, 10, held, 2, 1);
                cast(&fight, &mut managers, skill);
                let fits = species == held;
                assert_eq!(managers.summon.total(10, 0), 2, "{skill} {held}");
                assert_eq!(
                    managers.summon.count(10, held, if fits { 3 } else { 2 }),
                    2,
                    "{skill} {held}"
                );
                assert_eq!(
                    managers.eureka.get(10, EUREKA_RESOURCE_ID).current,
                    0,
                    "{skill} {held}"
                );
                assert_eq!(
                    managers.ex_point.get(10),
                    if fits { 1 } else { 2 },
                    "{skill} {held}"
                );
                for marker in [30740141, 30740142, 30740161] {
                    assert!(
                        !managers.buff.has_buff_id(10, marker),
                        "{skill} marker {marker}"
                    );
                }
            }
        }
    }
}
