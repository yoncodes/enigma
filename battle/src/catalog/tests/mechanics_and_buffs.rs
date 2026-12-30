use super::*;

#[test]
fn normalizes_target_counts() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(catalog.target_count(1), 1);
    assert_eq!(catalog.damage_target_count_kind(1), 1);
    assert_eq!(catalog.damage_target_count_kind(245), 1);
    assert_eq!(catalog.damage_target_count_kind(247), 1);
    assert_eq!(catalog.damage_target_count_kind(201), 2);
    assert_eq!(catalog.damage_target_count_kind(202), 2);
    assert_eq!(catalog.target_count(i32::MAX), 0);
    assert_eq!(catalog.damage_target_count_kind(i32::MAX), 0);
}

#[test]
fn resolves_assist_boss_ex_attributes_from_tower_assist_attribute() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    let ex = catalog
        .assist_boss_ex_attributes(3, Some(5), 180)
        .expect("configured tower assist boss row");
    assert_eq!(ex.crit_rate, 289);
    assert_eq!(ex.crit_dmg, 1300);

    assert_eq!(catalog.assist_boss_ex_attributes(3, Some(5), 0), None);
    assert_eq!(catalog.assist_boss_ex_attributes(3, Some(2), 180), None);
}

#[test]
fn normalizes_summoned_unique_skills() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(catalog.summoned_unique_skills(15_001), vec![30_740_171]);
    assert!(catalog.summoned_unique_skills(-1).is_empty());
}

#[test]
fn normalizes_hero_upgrade_options() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.upgrade_selection(308_664, 3_086_524),
        Some(crate::engine::manager::upgrade::UpgradeSelection {
            upgrade_id: 308_664,
            option_id: 3_086_524,
            add_buff_ids: vec![30_860_132, 30_860_191, 30_860_172, 30_860_112],
            del_buff_ids: vec![30_860_131],
            replace_skill_group1: Vec::new(),
            replace_skill_group2: vec![30_865_127, 30_865_128, 30_865_129],
            replace_big_skill: 0,
            replace_passive_skills: Vec::new(),
            add_passive_skill_ids: Vec::new(),
        })
    );
    assert_eq!(catalog.upgrade_selection(308_664, 3_086_525), None);
    assert_eq!(
        catalog.upgrade_has_available_option(308_664, &[]),
        Some(true)
    );
    assert_eq!(
        catalog.upgrade_has_available_option(308_664, &[3_086_514, 3_086_524, 3_086_534]),
        Some(false)
    );
    assert_eq!(catalog.upgrade_has_available_option(-1, &[]), None);
}

#[test]
fn normalizes_entity_ex_point_max() {
    crate::test_support::init_config();
    let game_data = crate::test_support::game_data();

    assert_eq!(
        configured_ex_point_max(game_data, None, Some(3120), 180),
        Some(8)
    );
    assert_eq!(
        configured_ex_point_max(game_data, None, Some(3120), 55),
        Some(5)
    );
    assert_eq!(
        configured_ex_point_max(game_data, Some(17), Some(3120), 180),
        Some(17)
    );
    assert_eq!(
        configured_ex_point_max(game_data, Some(0), Some(3120), 180),
        Some(8)
    );
    assert_eq!(
        configured_ex_point_max(game_data, None, Some(109_360_002), 1),
        Some(2)
    );
    assert_eq!(
        configured_ex_point_max(game_data, None, Some(4_030_703), 1),
        Some(5)
    );
    assert_eq!(
        configured_ex_point_max(game_data, None, Some(116_330_100), 85),
        Some(0)
    );
    assert_eq!(configured_ex_point_max(game_data, None, None, 1), None);
    assert_eq!(configured_ex_point_max(game_data, None, Some(-1), 1), None);
}

#[test]
fn normalizes_monster_toughness() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.monster_toughness(109_350_003, 1_015_000),
        Some((101_500, 4))
    );
    assert_eq!(catalog.monster_toughness(-1, 1_015_000), None);
}

#[test]
fn normalizes_lingering_glow_attribute_buff() {
    crate::test_support::init_config();

    assert_eq!(
        BattleCatalog::new(crate::test_support::game_data()).lingering_glow_attribute_buff(),
        Some(LingeringGlowAttributeBuff {
            buff_id: 31340007,
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: crate::engine::skill::rule::DefinitionKey::new(1053, "AttrByHeatScale"),
            },
        })
    );
}

#[test]
fn normalizes_fight_version() {
    crate::test_support::init_config();
    let game_data = crate::test_support::game_data();

    assert_eq!(
        BattleCatalog::new(game_data).fight_version(),
        ConfiguredFightVersion::Value(game_data.r#const.get(1707).unwrap().value.parse().unwrap())
    );
    assert_eq!(
        configured_fight_version(None),
        ConfiguredFightVersion::Missing
    );
    assert_eq!(
        configured_fight_version(Some("not-an-integer")),
        ConfiguredFightVersion::Invalid
    );
}

#[test]
fn normalizes_impromptu_definition() {
    crate::test_support::init_config();
    let game_data = crate::test_support::game_data();
    let catalog = BattleCatalog::new(game_data);
    let definition = catalog.impromptu_definition().unwrap();

    assert_eq!(
        definition.skill_id(),
        game_data
            .fight_asfd_const
            .get(5)
            .unwrap()
            .value
            .parse::<i32>()
            .unwrap()
    );
    assert_eq!(
        game_data
            .buff_act
            .get(definition.damage_up_act_id())
            .unwrap()
            .r#type,
        "EmitterDamageUp"
    );
    assert_eq!(
        definition.damage_rate(2),
        game_data
            .fight_asfd_const
            .get(6)
            .unwrap()
            .value
            .parse::<i32>()
            .unwrap()
            * 2
    );
}

#[test]
fn normalizes_magic_circle_attributes_and_thresholds() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.magic_circle(30001),
        Some(MagicCircleDefinition {
            duration: 3,
            power_maintenance: None,
            allied_attributes: vec![(205, 150)],
            enemy_attributes: Vec::new(),
            allied_buffs: Vec::new(),
            enemy_buffs: Vec::new(),
            linked_buffs: Vec::new(),
            self_skills: Vec::new(),
            enemy_skills: Vec::new(),
            end_skills: Vec::new(),
        })
    );
    assert_eq!(
        catalog
            .magic_circle(100031)
            .and_then(|circle| circle.power_maintenance),
        Some((1, 2))
    );
    assert!(super::super::load::parse_magic_circle_power_maintenance("bad").is_err());
    assert!(super::super::load::parse_magic_circle_power_maintenance("1#0").is_err());
    assert_eq!(
        catalog.magic_circle_thresholds(),
        vec![
            FieldThreshold {
                level: 1,
                progress: 0,
                definition: FieldDefinition {
                    field_id: 30001,
                    duration: 3,
                },
            },
            FieldThreshold {
                level: 2,
                progress: 50,
                definition: FieldDefinition {
                    field_id: 30002,
                    duration: 3,
                },
            },
            FieldThreshold {
                level: 3,
                progress: 120,
                definition: FieldDefinition {
                    field_id: 30003,
                    duration: 2,
                },
            },
        ]
    );
}

#[test]
fn normalizes_wangqi_magic_circle_levels_and_linked_effects() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.next_magic_circle_level(42001),
        Some(MagicCircleLevel {
            definition: FieldDefinition {
                field_id: 42002,
                duration: -1,
            },
            level: 2,
            linked_buffs: vec![31410601, 31412602, 31410603],
        })
    );
    assert_eq!(
        catalog.next_magic_circle_level(42002),
        Some(MagicCircleLevel {
            definition: FieldDefinition {
                field_id: 42003,
                duration: -1,
            },
            level: 3,
            linked_buffs: vec![31410601, 31412602, 31410603],
        })
    );
    assert_eq!(
        catalog.next_magic_circle_level(42003),
        Some(MagicCircleLevel {
            definition: FieldDefinition {
                field_id: 42004,
                duration: 4,
            },
            level: 4,
            linked_buffs: vec![31410601, 31412602, 31410603, 31410604],
        })
    );
    assert_eq!(
        catalog.return_magic_circle_level(42004),
        Some(MagicCircleLevel {
            definition: FieldDefinition {
                field_id: 42003,
                duration: -1,
            },
            level: 3,
            linked_buffs: vec![31410601, 31412602, 31410603],
        })
    );
    assert_eq!(catalog.return_magic_circle_level(42003), None);
    let circle = catalog.magic_circle(42004).unwrap();
    assert_eq!(circle.self_skills, vec![31411153]);
    assert_eq!(
        circle.linked_buffs,
        vec![31410601, 31412602, 31410603, 31410604]
    );
}

#[test]
fn validates_magic_circle_complex_effect_grammar() {
    assert_eq!(
        parse_magic_circle_complex_effect("1:null,31411151,31410601#31412602"),
        Ok((Some(31411151), vec![31410601, 31412602]))
    );
    assert_eq!(
        parse_magic_circle_complex_effect(""),
        Ok((None, Vec::new()))
    );
    for invalid in [
        "null,31411151,31410601",
        "2:null,31411151,31410601",
        "1:value,31411151,31410601",
        "1:null,skill,31410601",
        "1:null,31411151,",
        "1:null,31411151,31410601,extra",
    ] {
        assert!(
            parse_magic_circle_complex_effect(invalid).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn normalizes_magic_circle_linked_battle_rules() {
    crate::test_support::init_config();

    let blood_domain = BattleCatalog::new(crate::test_support::game_data())
        .magic_circle(100051)
        .unwrap();

    assert_eq!(blood_domain.allied_buffs, vec![308801312]);
    assert_eq!(blood_domain.self_skills, vec![308801821]);
}

#[test]
fn normalizes_buff_consumption_and_action_expiry() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert!(catalog.buff_has_effect_count(6240530));
    assert!(!catalog.buff_has_effect_count(610091));
    assert!(catalog.buff_has_effect_count(90201));
    assert!(!catalog.buff_expires_after_owner_attack(90201));
    assert!(catalog.buff_expires_after_owner_attack(2220010));
    assert!(!catalog.buff_has_effect_count(-1));
    assert!(!catalog.buff_expires_after_owner_attack(-1));
}

#[test]
fn normalizes_configured_buff_features_in_order() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.buff_features(31260151),
        vec![
            ConfiguredBuffFeature {
                act_type: "CreateMaxHpAdditionalDamageAndRemove".to_owned(),
                effect_time: 203,
                effect_condition: 0,
                raw: "1026#1#750#31260171".to_owned(),
                values: vec![1026, 1, 750, 31260171],
            },
            ConfiguredBuffFeature {
                act_type: "SubBuff".to_owned(),
                effect_time: 0,
                effect_condition: 0,
                raw: "933#31260201".to_owned(),
                values: vec![933, 31260201],
            },
            ConfiguredBuffFeature {
                act_type: "Bullet".to_owned(),
                effect_time: 208,
                effect_condition: 3,
                raw: "827".to_owned(),
                values: vec![827],
            },
        ]
    );
    assert!(catalog.buff_features(-1).is_empty());
}

#[test]
fn normalizes_buff_feature_tokens_and_registry_identity() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.buff_feature_tokens(109320111),
        vec!["704#1#0", "100#211#50", "100#214#50", "100#206#50",]
    );
    assert_eq!(
        catalog
            .buff_act_definition(704)
            .map(|definition| definition.key),
        Some(crate::engine::skill::rule::DefinitionKey::new(
            704, "HaloBase"
        ))
    );
    assert!(catalog.buff_feature_tokens(-1).is_empty());
    assert!(catalog.buff_act_definition(-1).is_none());
}

#[test]
fn resolves_exact_buff_act_command_origins() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.buff_act_origin(
            1062,
            crate::engine::skill::buff_act::registry::BuffActKind::HeatScaleDecrCounter,
        ),
        Some(CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: crate::engine::skill::rule::DefinitionKey::new(1062, "HeatScaleDecrCounter",),
        })
    );
    use crate::engine::skill::buff_act::registry::{BuffActDestination, destination};
    for args in [[50], [100]] {
        assert_eq!(
            destination(None, 1062, "HeatScaleDecrCounter", &args, None),
            Some(BuffActDestination::StateConsumer)
        );
    }
    assert!(destination(None, 1062, "HeatScaleDecrCounter", &[50, 100], None).is_none());
    assert!(
        catalog
            .buff_act_origin(
                1062,
                crate::engine::skill::buff_act::registry::BuffActKind::AddAttrBySpecialCount,
            )
            .is_none()
    );
    assert!(
        catalog
            .buff_act_origin(
                -1,
                crate::engine::skill::buff_act::registry::BuffActKind::HeatScaleDecrCounter,
            )
            .is_none()
    );
}

#[test]
fn rejects_unsupported_lingering_glow_attribute_buff() {
    crate::test_support::init_config();
    let game_data = crate::test_support::game_data();

    assert_eq!(
        lingering_glow_attribute_origin(game_data, "1053#201#0#1000000"),
        None
    );
    assert!(lingering_glow_attribute_origin(game_data, "1053#201#5#1000000#10000").is_some());
}

#[test]
fn roguelike_career_owns_its_battle_start_side_skills() {
    crate::test_support::init_config();
    let game_data = crate::test_support::game_data();
    let fight = |data: &str| sonettobuf::Fight {
        custom_data: vec![sonettobuf::CustomData {
            r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
            data: Some(data.to_owned()),
        }],
        ..Default::default()
    };

    assert_eq!(
        rouge2_entry_rule_skills(
            game_data,
            &fight(r#"{"career":4,"attrFinalVal":{"101":5}}"#)
        )
        .into_iter()
        .map(|skill| (skill.owner_uid, skill.skill_id))
        .collect::<Vec<_>>(),
        [(0, 108300001), (0, 108300002), (0, 108300003)]
    );
    assert_eq!(
        rouge2_entry_rule_skills(
            game_data,
            &fight(r#"{"career":4,"eventType":7,"attrFinalVal":{"101":5}}"#)
        )
        .into_iter()
        .map(|skill| (skill.owner_uid, skill.skill_id))
        .collect::<Vec<_>>(),
        [
            (0, 108300005),
            (0, 108300001),
            (0, 108300002),
            (0, 108300003)
        ]
    );
    assert_eq!(
        rouge2_entry_rule_skills(
            game_data,
            &fight(r#"{"career":4,"eventType":3,"attrFinalVal":{"101":5}}"#)
        )
        .into_iter()
        .map(|skill| skill.skill_id)
        .collect::<Vec<_>>(),
        [108300001, 108300002, 108300003]
    );
    assert!(
        rouge2_entry_rule_skills(
            game_data,
            &fight(r#"{"career":99,"attrFinalVal":{"101":5}}"#)
        )
        .is_empty()
    );
    assert!(rouge2_entry_rule_skills(game_data, &sonettobuf::Fight::default()).is_empty());
}
