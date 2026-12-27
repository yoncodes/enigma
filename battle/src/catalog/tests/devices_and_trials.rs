use super::*;

#[test]
fn resolves_device_card_weights_from_the_selected_device() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());
    let entity =
        |model_id, ex_skill_level, destiny_stone, destiny_rank| sonettobuf::FightEntityInfo {
            model_id: Some(model_id),
            ex_skill_level: Some(ex_skill_level),
            destiny_stone: Some(destiny_stone),
            destiny_rank: Some(destiny_rank),
            ..Default::default()
        };

    assert_eq!(
        catalog.device_card_weights(&entity(3_149, 0, 0, 0)),
        vec![
            (31_446_011, 2),
            (31_446_012, 2),
            (31_446_021, 2),
            (31_446_022, 2),
            (31_490_201, 1),
            (31_490_211, 1),
        ]
    );
    assert_eq!(
        catalog.device_card_weights(&entity(3_144, 1, 0, 0)),
        vec![(31_446_011, 2), (31_446_012, 2), (31_447_001, 1)]
    );
    assert_eq!(
        catalog.device_card_weights(&entity(3_025, 3, 302_502, 4)),
        vec![(31_446_021, 3), (31_446_022, 1), (31_447_002, 1)]
    );
    assert!(catalog.device_card_weights(&entity(-1, 0, 0, 0)).is_empty());
}

#[test]
fn resolves_selected_destiny_device_by_rank_and_skill_level() {
    crate::test_support::init_config();
    let game = crate::test_support::game_data();

    assert_eq!(
        configured_conduit_device_id_for_rank(game, 3025, 1, 302502, 1),
        Some(30250211)
    );
    assert_eq!(
        configured_conduit_device_id_for_rank(game, 3025, 0, 302502, 4),
        Some(30250204)
    );
    assert_eq!(
        configured_conduit_device_id_for_rank(game, 3025, 2, 302502, 4),
        Some(30250224)
    );
}

#[test]
fn resolves_selected_destiny_device_before_normal_and_base_devices() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());
    let entity = sonettobuf::FightEntityInfo {
        model_id: Some(3025),
        ex_skill_level: Some(2),
        destiny_stone: Some(302502),
        destiny_rank: Some(4),
        ..Default::default()
    };

    assert_eq!(
        catalog.conduit_device(&entity).unwrap().unwrap(),
        vec![
            vec![crate::engine::manager::conduit::ConduitSkill {
                skill_id: 302524112,
                cost_type: 2,
                cost_value: 1,
                is_stopped: false,
            }],
            vec![crate::engine::manager::conduit::ConduitSkill {
                skill_id: 302514212,
                cost_type: 2,
                cost_value: 1,
                is_stopped: false,
            }],
            vec![crate::engine::manager::conduit::ConduitSkill {
                skill_id: 302504312,
                cost_type: 999,
                cost_value: 0,
                is_stopped: false,
            }],
        ]
    );
}

#[test]
fn resolves_normal_exact_skill_level_device_before_base_device() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());
    let entity = sonettobuf::FightEntityInfo {
        model_id: Some(3144),
        ex_skill_level: Some(2),
        ..Default::default()
    };

    assert_eq!(
        catalog
            .conduit_device(&entity)
            .unwrap()
            .unwrap()
            .into_iter()
            .flatten()
            .map(|skill| skill.skill_id)
            .collect::<Vec<_>>(),
        vec![31441111, 31441121, 31441131]
    );
}

#[test]
fn resolves_max_coppelia_device_and_its_actual_skills() {
    crate::test_support::init_config();
    let game = crate::test_support::game_data();

    assert_eq!(
        configured_conduit_device_id(game, 3144, 5, 0),
        Some(31440051)
    );
    assert_eq!(
        configured_conduit_skill_ids(game, 3144, 5, 0).unwrap(),
        Some(vec![31444111, 31441121, 31445131])
    );
}

#[test]
fn ignores_zero_device_from_exact_destiny_skill_level() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());
    let entity = sonettobuf::FightEntityInfo {
        model_id: Some(3081),
        ex_skill_level: Some(2),
        destiny_stone: Some(308101),
        destiny_rank: Some(4),
        ..Default::default()
    };

    assert!(catalog.conduit_device(&entity).unwrap().is_none());
}

#[test]
fn resolves_base_device_when_no_exact_skill_level_device_exists() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());
    let entity = sonettobuf::FightEntityInfo {
        model_id: Some(3149),
        ex_skill_level: Some(0),
        ..Default::default()
    };

    assert_eq!(
        catalog
            .conduit_device(&entity)
            .unwrap()
            .unwrap()
            .into_iter()
            .flatten()
            .map(|skill| skill.skill_id)
            .collect::<Vec<_>>(),
        vec![31490111, 31490121, 31490131, 31490141, 31490151]
    );
}

#[test]
fn trial_kit_uses_configured_destiny_exchanges() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());
    let (j, _) = crate::engine::entity::builder::EntityBuilder::trial(114380004, -2, 2, 1).unwrap();
    assert_eq!((j.destiny_stone, j.destiny_rank), (Some(309401), Some(4)));
    assert_eq!(j.skill_group1, [30941111, 30941112, 30941113]);
    assert_eq!(j.skill_group2, [30941124, 30941125, 30941126]);
    assert_eq!(j.ex_skill, Some(30941131));
    assert_eq!(
        catalog.trial_skill_groups(114380004, 3094),
        Some(ConfiguredSkillGroups {
            group1: j.skill_group1,
            group2: j.skill_group2
        }),
    );

    let (cornerstone, _) =
        crate::engine::entity::builder::EntityBuilder::trial(114380001, -1, 1, 1).unwrap();
    assert_eq!(cornerstone.skill_group1, [31402111, 31402112, 31402113]);
    assert_eq!(cornerstone.skill_group2, [31402121, 31402122, 31402123]);
    assert_eq!(cornerstone.ex_skill, Some(31402141));

    let (isolde, _) =
        crate::engine::entity::builder::EntityBuilder::trial(114330002, -2, 2, 1).unwrap();
    let base = crate::engine::entity::skill::Skill::active_skills(
        catalog.game_data(),
        3081,
        crate::engine::entity::stats::configured_rank(
            catalog.game_data(),
            3081,
            isolde.level.unwrap(),
        ),
        2,
    );
    assert_eq!(
        (
            isolde.skill_group1,
            isolde.skill_group2,
            isolde.ex_skill.unwrap()
        ),
        base
    );
}

#[test]
fn trial_skill_groups_require_exact_positive_identity() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());
    let (configured, _) =
        crate::engine::entity::builder::EntityBuilder::trial(116_385_001, 42, 0, 1).unwrap();

    assert_eq!(
        catalog.trial_skill_groups(116_385_001, 3_149),
        Some(ConfiguredSkillGroups {
            group1: configured.skill_group1,
            group2: configured.skill_group2,
        })
    );
    assert_eq!(catalog.trial_skill_groups(0, 3_149), None);
    assert_eq!(catalog.trial_skill_groups(116_385_001, 999), None);
}

#[test]
fn fight_skill_catalog_includes_missing_exact_trial_groups() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());
    let configured = catalog.trial_skill_groups(116_385_001, 3_149).unwrap();
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-1),
                model_id: Some(3_149),
                trial_id: Some(116_385_001),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let effects = catalog.skill_effects_for_fight(&fight);

    assert!(
        configured
            .group1
            .iter()
            .all(|skill_id| effects.get(*skill_id).is_some())
    );
    assert!(
        configured
            .group2
            .iter()
            .all(|skill_id| effects.get(*skill_id).is_some())
    );
}
