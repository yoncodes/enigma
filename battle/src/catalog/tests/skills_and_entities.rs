use super::*;

#[test]
fn normalizes_card_skill_metadata() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(catalog.skill_effect_id(30020131), 710331);
    assert_eq!(catalog.skill_big_skill_point(30020131), 5);
    assert!(catalog.skill_is_big(30020131));
    assert_eq!(catalog.skill_effect_tag(30020131), 3);
    assert_eq!(catalog.skill_extra_kind(30020131), Some(0));
    assert_eq!(catalog.skill_type(30020131), 0);
    assert!(catalog.skill_is_attack(30020131));
    assert_eq!(catalog.skill_big_skill_point(30610131), 5);
    assert_eq!(catalog.skill_big_skill_point(31390111), 0);
    assert!(catalog.skill_is_big(30610131));
    assert!(!catalog.skill_is_big(31390111));
    assert_eq!(catalog.skill_effect_tag(31446011), 14);
    assert_eq!(catalog.skill_effect_tag(31390111), 3);
    assert!(catalog.skill_is_ultimate_for_model(31340131, 3134));
    assert!(!catalog.skill_is_ultimate_for_model(31340111, 3134));
    assert!(!catalog.skill_is_ultimate_for_model(31340131, 3139));
    assert!(!catalog.skill_is_ultimate_for_model(-1, 3134));
    assert_eq!(catalog.skill_big_skill_point(-1), 0);
    assert!(!catalog.skill_is_big(-1));
    assert_eq!(catalog.skill_effect_tag(-1), 0);
    assert_eq!(catalog.skill_extra_kind(-1), None);
    assert_eq!(catalog.skill_extra_kind(31340152), Some(2));
    assert_eq!(catalog.skill_type(-1), 0);
    assert!(!catalog.skill_is_attack(-1));
}

#[test]
#[should_panic(expected = "missing skill_effect metadata for skill 2147483647 (extra kind)")]
fn configured_extra_kind_rejects_missing_skill_effect() {
    crate::test_support::init_config();

    crate::engine::skill::effect::catalog::configured_extra_kind(i32::MAX);
}

#[test]
fn normalizes_player_skills_in_slot_order() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.player_skills(Some(1)),
        vec![
            ConfiguredPlayerSkill {
                skill_id: 30010201,
                need_power: Some(40),
            },
            ConfiguredPlayerSkill {
                skill_id: 30010202,
                need_power: Some(25),
            },
        ]
    );
    assert_eq!(catalog.player_skills(None), catalog.player_skills(Some(1)));
    assert!(catalog.player_skills(Some(-1)).is_empty());
}

#[test]
fn normalizes_cloth_power_and_skill_terms() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            cloth_id: Some(1),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(
        catalog.cloth_power(&fight),
        ClothPower::for_fight(crate::test_support::game_data(), &fight)
    );
    assert_eq!(
        catalog.cloth_skill_terms(Some(1), 30010201, 0),
        Some((40, 50, 1))
    );
    assert_eq!(
        catalog.cloth_skill_terms(Some(1), 30010201, 99),
        Some((60, 60, 1))
    );
    assert_eq!(
        catalog.cloth_skill_terms(Some(1), 30010202, 0),
        Some((25, 25, 0))
    );
    assert!(
        catalog
            .cloth_power(&sonettobuf::Fight {
                attacker: Some(sonettobuf::FightTeam {
                    cloth_id: Some(-1),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .is_none()
    );
    assert!(catalog.cloth_skill_terms(Some(1), -1, 0).is_none());
}

#[test]
fn normalizes_damage_affinity_data() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(catalog.fight_const_value(11), 100);
    assert_eq!(catalog.fight_const_value(12), 150);
    assert_eq!(catalog.fight_const_value(13), 300);
    assert_eq!(catalog.fight_const_value(14), 0);
    assert_eq!(catalog.fight_const_value(-1), 0);
    assert_eq!(catalog.career_multiplier(1, 4), 1300);
    assert_eq!(catalog.career_multiplier(1, 1), 1000);
    assert_eq!(catalog.career_multiplier(1, -1), 1000);
    assert_eq!(catalog.career_multiplier(-1, 4), 1000);
    assert_eq!(catalog.strongest_career_multiplier(1), 1300);
    assert_eq!(catalog.strongest_career_multiplier(-1), 1000);
}

#[test]
fn normalizes_current_wave_boss_models() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.boss_model_ids(&sonettobuf::Fight {
            episode_id: Some(90001601),
            ..Default::default()
        }),
        vec![900016101, 900016102]
    );
    assert!(
        catalog
            .boss_model_ids(&sonettobuf::Fight {
                episode_id: Some(90001601),
                battle_id: Some(i32::MAX),
                ..Default::default()
            })
            .is_empty()
    );
    assert!(
        catalog
            .boss_model_ids(&sonettobuf::Fight {
                episode_id: Some(90001601),
                cur_wave: Some(2),
                ..Default::default()
            })
            .is_empty()
    );
}

#[test]
fn normalizes_defender_uid_reservations() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.defender_reservation_count(&sonettobuf::Fight {
            battle_id: Some(9_000_161),
            ..Default::default()
        }),
        2
    );
    assert_eq!(
        catalog.defender_reservation_count(&sonettobuf::Fight {
            episode_id: Some(90_001_601),
            ..Default::default()
        }),
        0
    );
    assert_eq!(
        catalog.defender_reservation_count(&sonettobuf::Fight {
            battle_id: Some(i32::MAX),
            ..Default::default()
        }),
        0
    );
}

#[test]
fn normalizes_boss_rush_target_models() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.boss_rush_target_models(12_800_101, 1_014_201),
        Some(vec![10_142_011])
    );
    assert_eq!(catalog.boss_rush_target_models(12_800_101, 1_014_202), None);
    assert_eq!(catalog.boss_rush_target_models(-1, -1), None);
}

#[test]
fn normalizes_battle_outcome_rules() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(catalog.battle_max_round(1_211), Some(20));
    assert_eq!(catalog.battle_win_target_model(1_211), Some(121_103));
    assert_eq!(catalog.battle_win_target_model(1_001), None);
    assert_eq!(catalog.battle_max_round(-1), None);
    assert_eq!(catalog.battle_win_target_model(-1), None);
}

#[test]
fn normalizes_grouped_careers() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(catalog.careers(101), vec![1, 2]);
    assert_eq!(catalog.careers(1), vec![1]);
    assert_eq!(catalog.careers(-1), vec![-1]);
}

#[test]
fn normalizes_entity_identity_metadata() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(catalog.model_label(900016101), 7);
    assert_eq!(catalog.model_label(-1), 0);
    assert_eq!(catalog.entity_damage_type(3081, Some(1)), 1);
    assert_eq!(catalog.entity_damage_type(3081, Some(2)), 0);
    assert_eq!(catalog.entity_damage_type(900016101, Some(2)), 1);
    assert_eq!(catalog.entity_damage_type(3, Some(5)), 2);
    assert_eq!(catalog.entity_damage_type(2, Some(5)), 1);
    assert_eq!(catalog.entity_damage_type(-1, Some(5)), 0);
    assert_eq!(catalog.entity_damage_type(-1, Some(1)), 0);
    assert_eq!(catalog.entity_damage_type(-1, Some(2)), 0);
}

#[test]
fn normalizes_monster_resistances() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.monster_resistances(10_212_111),
        Some(MonsterResistances {
            dizzy: 1000,
            frozen: 2000,
            seal: 1000,
            cant_get_exskill: 1000,
            control_resilience: 2000,
            ..Default::default()
        })
    );
    assert_eq!(catalog.monster_resistances(-1), None);
    assert_eq!(catalog.monster_resistances(900_016_101), None);
}

#[test]
fn resolves_resistance_ids_including_petrified_config_spelling() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    for (act_type, expected_id) in [
        ("Dizzy", 401),
        ("Sleep", 402),
        ("Petrified", 403),
        ("Frozen", 404),
        ("Disarm", 405),
        ("Forbid", 406),
        ("Seal", 407),
        ("CantGetExskill", 408),
        ("Charm", 411),
    ] {
        assert_eq!(
            catalog.resistance_id_for_act(act_type),
            Some(expected_id),
            "expected resistance id {expected_id} for buff act {act_type}"
        );
    }

    let fight = sonettobuf::Fight {
        version: Some(7),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                model_id: Some(117_371_020),
                current_hp: Some(100_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    assert_eq!(managers.buff.buff_resistance(-1, 4021), 1000);
    let result = managers
        .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
            crate::engine::manager::buff::BuffGrant {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: -1,
                buff_id: 4021,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))
        .unwrap();
    assert!(result.change.added.is_none());
    let rejected = result
        .change
        .rejected
        .as_ref()
        .expect("Petrify 4021 must be resisted on 117371020");
    assert_eq!(rejected.buff.buff_id, Some(4021));
    assert_eq!(
        rejected.reason,
        crate::engine::manager::buff::BuffRejection::Resisted
    );
}

#[test]
fn normalizes_entity_base_technic() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(catalog.entity_base_technic(3081, 1, Some(1), 99), 273);
    assert_eq!(catalog.entity_base_technic(3081, 2, Some(1), 99), 99);
    assert_eq!(catalog.entity_base_technic(3081, 1, Some(2), 99), 99);
    assert_eq!(catalog.entity_base_technic(-1, 1, Some(1), 99), 99);
}

#[test]
fn normalizes_entity_battle_tags() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(catalog.entity_battle_tags(3081, 0, 0), vec![101, 105, 117]);
    assert_eq!(
        catalog.entity_battle_tags(3081, 308101, 1),
        vec![102, 114, 116]
    );
    assert_eq!(
        catalog.entity_battle_tags(3081, 308101, 0),
        vec![101, 105, 117]
    );
    assert_eq!(
        catalog.entity_battle_tags(3146, 0, 0),
        vec![
            102, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 131, 10000
        ]
    );
    assert!(catalog.entity_battle_tags(-1, -1, -1).is_empty());
}

#[test]
fn normalizes_entity_ex_attributes() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert_eq!(
        catalog.entity_ex_attributes(3081, Some(1), Some(1)),
        EntityExAttributes {
            crit_rate: 0,
            crit_resist: 0,
            crit_dmg: 1300,
            crit_def: 0,
            add_dmg: 0,
            drop_dmg: 0,
        }
    );
    assert_eq!(
        catalog.entity_ex_attributes(30110801, Some(170), Some(2)),
        EntityExAttributes {
            crit_rate: 48,
            crit_resist: 0,
            crit_dmg: 1200,
            crit_def: 387,
            add_dmg: 140,
            drop_dmg: 318,
        }
    );
    assert_eq!(
        catalog.entity_ex_attributes(-1, None, Some(1)),
        EntityExAttributes::default()
    );
    assert_eq!(
        catalog.entity_ex_attributes(-1, None, Some(2)),
        EntityExAttributes::default()
    );
}

#[test]
fn normalizes_card_enchant_compatibility() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());

    assert!(catalog.card_enchant_excluded_ids(10_001).is_empty());
    assert_eq!(
        catalog.card_enchant_rejected_ids(10_001),
        vec![10_002, 10_005, 10_007, 10_010, 10_011]
    );
    assert_eq!(catalog.card_enchant_rejected_ids(10_006), vec![10_003]);
    assert!(catalog.card_enchant_rejected_ids(-1).is_empty());
    assert_eq!(
        catalog.card_enchant_current_hp_loss_permille(10_002),
        Some(100)
    );
    assert_eq!(catalog.card_enchant_current_hp_loss_permille(10_010), None);
    assert_eq!(catalog.card_enchant_current_hp_loss_permille(-1), None);
}

#[test]
fn normalizes_card_skill_rank() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::new(crate::test_support::game_data());
    let card = |skill_id, card_effect| sonettobuf::CardInfo {
        skill_id,
        card_effect,
        ..Default::default()
    };

    assert_eq!(catalog.skill_rank(31_345_111), 1);
    assert_eq!(catalog.skill_rank(-1), 0);
    assert_eq!(catalog.card_skill_rank(&card(Some(31_345_111), Some(9))), 1);
    assert_eq!(catalog.card_skill_rank(&card(Some(-1), Some(9))), 9);
    assert_eq!(catalog.card_skill_rank(&card(None, Some(9))), 9);
}
