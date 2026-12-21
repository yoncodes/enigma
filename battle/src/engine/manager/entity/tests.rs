use sonettobuf::{BuffInfo, EnhanceInfoBox, FightTeam, HeroAttribute, PowerInfo};

use super::*;
use crate::engine::skill::rule::{DefinitionKey, RuleDomain};

fn catalog() -> crate::catalog::BattleCatalog {
    crate::catalog::BattleCatalog::new(crate::test_support::game_data())
}

#[test]
fn clearing_reserves_removes_only_the_owners_queue_in_roster_order() {
    use crate::engine::fight::reserve::ClearReserves;

    let entity = |uid, team_type, position, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(current_hp),
        ..Default::default()
    };
    let mut fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(1, 1, 1, 100)],
            sub_entitys: vec![entity(2, 1, -1, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0)],
            sub_entitys: vec![entity(-7, 2, -1, 100), entity(-3, 2, -2, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let command = ClearReserves {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60178, "ClearMonsterSub"),
        },
        owner_uid: -1,
    };
    assert!(manager.has_pending_reserve_promotion(-1, &hp));
    let change = manager.clear_reserves(command).unwrap().unwrap();
    assert_eq!(change.team_type, 2);
    assert_eq!(change.uids, [-7, -3]);
    assert_eq!(manager.roster_lane(-1), Some(RosterLane::Main));
    assert_eq!(hp.current(-7), 100);
    assert!(!manager.has_pending_reserve_promotion(-1, &hp));
    assert!(manager.clear_reserves(command).unwrap().is_none());

    manager.sync_to_fight(&mut fight);
    assert!(fight.defender.unwrap().sub_entitys.is_empty());
    assert_eq!(fight.attacker.unwrap().sub_entitys[0].uid, Some(2));
}

#[test]
fn configured_seed_preserves_defender_uid_reservations() {
    let fight = Fight {
        battle_id: Some(9_000_161),
        ..Default::default()
    };

    let configured = EntityManager::configured(catalog(), &fight);
    let legacy = EntityManager::seed_with_game_data(crate::test_support::game_data(), &fight);

    assert_eq!(configured.next_special_uid, -3);
    assert_eq!(configured.next_special_uid, legacy.next_special_uid);
}

#[test]
fn move_front_reorders_only_the_target_team() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: (10..=12)
                .enumerate()
                .map(|(index, uid)| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(1),
                    position: Some(index as i32 + 1),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);

    let changes = manager
        .execute_move_front(position::MoveFrontCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60061, "MoveFront"),
            },
            target_uid: 12,
            distance: 99,
        })
        .unwrap()
        .unwrap();

    assert_eq!(
        changes.target,
        position::PositionChange {
            uid: 12,
            before: 3,
            after: 1,
        }
    );
    assert_eq!(
        changes.displaced,
        vec![
            position::PositionChange {
                uid: 11,
                before: 2,
                after: 3,
            },
            position::PositionChange {
                uid: 10,
                before: 1,
                after: 2,
            },
        ]
    );
    assert_eq!(manager.snapshot(10).unwrap().position, Some(2));
    assert_eq!(manager.snapshot(11).unwrap().position, Some(3));
    assert_eq!(manager.snapshot(12).unwrap().position, Some(1));
    assert_eq!(manager.snapshot(-1).unwrap().position, Some(1));
}

#[test]
fn configured_seed_marks_entity_battle_rule_passives() {
    let fight = Fight {
        battle_id: Some(119_385_110),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                passive_skill: vec![119_381_154],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let manager = EntityManager::configured(catalog(), &fight);

    assert_eq!(
        manager.passive_source(-1, 119_381_154),
        PassiveSourceKind::BattleRule
    );
}

#[test]
fn replacement_roster_inherits_entity_battle_rule_passives() {
    let fight = Fight {
        battle_id: Some(40_106),
        defender: Some(FightTeam::default()),
        ..Default::default()
    };
    let mut manager = EntityManager::configured(catalog(), &fight);
    let entity = FightEntityInfo {
        uid: Some(-4),
        team_type: Some(2),
        passive_skill: vec![201_004],
        ..Default::default()
    };

    manager.replace_team_roster(catalog(), 2, &[entity], &[]);

    assert_eq!(manager.passive_skills(-4), Some(&[70_053, 201_004][..]));
    assert_eq!(
        manager.passive_source(-4, 70_053),
        PassiveSourceKind::BattleRule
    );
}

fn summon_fixture() -> (Fight, EntityCommand) {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        battle_id: Some(9_000_261),
        episode_id: Some(90_002_601),
        defender: Some(FightTeam {
            sp_entitys: vec![FightEntityInfo {
                uid: Some(-7),
                model_id: Some(900_026_101),
                team_type: Some(2),
                position: Some(SPECIAL_POSITION),
                current_hp: Some(100),
                passive_skill: vec![523_004_901, 523_004_902, 370_003_002, 370_003_012],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let summon = EntityCommand {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60008, "Summon"),
        },
        source_uid: -7,
        target_uid: -7,
        operation: EntityOperation::SummonCombatant {
            model_id: 900_026_102,
            position: 1,
        },
    };
    (fight, summon)
}

#[test]
fn combatant_summon_appends_its_configured_battle_rules() {
    let (fight, summon) = summon_fixture();
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let summoned = managers.execute_entity(summon).unwrap();

    let expected = &[2307, 523_005_001, 370_003_002, 370_003_012][..];
    assert_eq!(summoned.entity.passive_skill, expected);
    let uid = summoned.entity.uid.unwrap();
    assert_eq!(managers.entity.passive_skills(uid), Some(expected));
    assert_eq!(
        managers.entity.passive_source(uid, 370_003_002),
        PassiveSourceKind::BattleRule
    );
}

#[test]
fn summon_uses_active_opposing_array_skills() {
    use crate::engine::manager::field::{FieldCommand, FieldDefinition, FieldOperation};

    let (fight, summon) = summon_fixture();
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(50019, "AddMagicCircle"),
    };
    managers
        .field
        .execute_command(FieldCommand {
            origin,
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 22_100_003,
                    duration: 2,
                },
                create_uid: 1,
                initial_level: 0,
                thresholds: Vec::new(),
            },
        })
        .unwrap();

    let active = managers.execute_entity(summon).unwrap();
    let uid = active.entity.uid.unwrap();
    let native = [2307, 523_005_001, 370_003_002, 370_003_012];
    assert_eq!(managers.entity.passive_skills(uid), Some(native.as_slice()));
    assert_eq!(
        active.entity.passive_skill,
        [2307, 523_005_001, 370_003_002, 370_003_012, 30_980_151]
    );

    managers
        .field
        .execute_command(FieldCommand {
            origin,
            team: 1,
            operation: FieldOperation::Remove,
        })
        .unwrap();
    let next = managers
        .execute_entity(EntityCommand {
            operation: EntityOperation::SummonCombatant {
                model_id: 900_026_102,
                position: 2,
            },
            ..summon
        })
        .unwrap();
    assert_eq!(next.entity.passive_skill, native);
}

#[test]
fn tower_passives_follow_the_defender_roster_into_summons_and_replacements() {
    let (fight, summon) = summon_fixture();
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    managers
        .entity
        .extend_battle_rule_passives(Side::Defender, vec![370_001_020]);
    let tower_summon = managers.execute_entity(summon).unwrap();
    assert_eq!(
        tower_summon.entity.passive_skill,
        [2307, 523_005_001, 370_003_002, 370_003_012, 370_001_020]
    );
    assert_eq!(
        managers
            .entity
            .passive_source(tower_summon.entity.uid.unwrap(), 370_001_020),
        PassiveSourceKind::BattleRule,
    );

    managers.entity.replace_team_roster(
        crate::catalog::BattleCatalog::new(config::configs::get()),
        Side::Defender.team_type(),
        &[FightEntityInfo {
            uid: Some(-100),
            team_type: Some(Side::Defender.team_type()),
            passive_skill: vec![2307, 523_005_001],
            ..Default::default()
        }],
        &[],
    );
    assert_eq!(
        managers.entity.passive_skills(-100),
        Some(&[370_003_002, 370_003_012, 370_001_020, 2307, 523_005_001][..]),
    );
    assert_eq!(
        managers.entity.passive_source(-100, 370_001_020),
        PassiveSourceKind::BattleRule
    );
}

#[test]
fn configured_ultimate_kind_applies_only_to_the_current_ultimate() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                ex_skill: Some(900),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);

    manager
        .execute_skill_command(EntitySkillCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(100012, "EzioBigSkillWeapon2"),
            },
            target_uid: 10,
            effect: EntitySkillEffect::UltimateKind(ExtraSkillKind::ExtraAction),
        })
        .unwrap();

    assert_eq!(
        manager.skill_kind(10, 900),
        Some(ExtraSkillKind::ExtraAction)
    );
    assert_eq!(manager.skill_kind(10, 901), None);
    assert_eq!(manager.skill_kind(11, 900), None);
}

#[test]
fn special_summon_uses_a_uid_after_the_configured_wave_roster() {
    crate::test_support::init_config();
    let mut fight = Fight {
        battle_id: Some(2514),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60056, "SummonSp2"),
    };

    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin,
                source_uid: -2,
                target_uid: -2,
                operation: EntityOperation::SummonSpecial { model_id: 151416 },
            },
            &HpManager::default(),
        )
        .unwrap();
    manager.sync_to_fight(&mut fight);

    assert_eq!(changes.entity.uid, Some(-8));
    assert_eq!(changes.entity.position, Some(SPECIAL_POSITION));
    assert_eq!(changes.entity.model_id, Some(151416));
    assert_eq!(fight.defender.unwrap().sp_entitys, vec![changes.entity]);
}

#[test]
fn attacker_summon_keeps_its_registered_team_despite_negative_uid() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60056, "SummonSp2"),
                },
                source_uid: 10,
                target_uid: 10,
                operation: EntityOperation::SummonSpecial { model_id: 151416 },
            },
            &HpManager::default(),
        )
        .unwrap();
    let summoned_uid = changes.entity.uid.unwrap();

    assert!(summoned_uid < 0);
    assert_eq!(manager.team_type(summoned_uid), Some(1));
}

#[test]
fn replacing_a_wave_roster_deactivates_the_previous_combatants() {
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        ..Default::default()
    };
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1)],
            sub_entitys: vec![entity(-2, -1)],
            sp_entitys: vec![entity(-9, SPECIAL_POSITION)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);

    manager.replace_team_roster(catalog(), 2, &[entity(-3, 1)], &[entity(-4, -1)]);
    manager.sync_to_fight(&mut fight);

    let defender = fight.defender.unwrap();
    assert_eq!(
        defender
            .entitys
            .iter()
            .filter_map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        vec![-3]
    );
    assert_eq!(
        defender
            .sub_entitys
            .iter()
            .filter_map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        vec![-4]
    );
    assert_eq!(defender.sp_entitys[0].uid, Some(-9));
}

#[test]
fn pending_promotions_match_dead_mains_to_available_reserves_in_roster_order() {
    let entity = |uid, hp, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(hp),
        position: Some(position),
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 0, 1), entity(-2, 0, 2)],
            sub_entitys: vec![entity(-3, 100, -1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    assert!(manager.has_pending_reserve_promotion(-1, &hp));
    assert!(!manager.has_pending_reserve_promotion(-2, &hp));
    assert_eq!(
        manager
            .promote_reserves(&hp)
            .into_iter()
            .map(|promotion| (promotion.defeated_uid, promotion.entering_uid))
            .collect::<Vec<_>>(),
        [(-1, -3)]
    );
}

#[test]
fn promoted_defeated_unit_moves_behind_the_remaining_reserves() {
    let entity = |uid, hp, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(hp),
        position: Some(position),
        ..Default::default()
    };
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 0, 1)],
            sub_entitys: vec![entity(-2, 100, -1), entity(-3, 100, -2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    manager.promote_reserves(&hp);
    manager.sync_to_fight(&mut fight);

    let defender = fight.defender.unwrap();
    assert_eq!(defender.entitys[0].uid, Some(-2));
    assert_eq!(
        defender
            .sub_entitys
            .iter()
            .filter_map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        [-3, -1]
    );
}

#[test]
fn cycle_substitution_queues_a_fresh_copy_of_the_entrant() {
    let entity = |uid, hp, position| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(if uid == -1 { 120384122 } else { 120384123 }),
        team_type: Some(2),
        current_hp: Some(hp),
        ex_point: Some(3),
        shield_value: Some(20),
        position: Some(position),
        enhance_info_box: Some(EnhanceInfoBox {
            uid: Some(uid),
            upgraded_options: vec![7],
            ..Default::default()
        }),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        buffs: vec![BuffInfo {
            uid: Some(uid.unsigned_abs() as i64),
            buff_id: Some(99),
            from_uid: Some(uid),
            ..Default::default()
        }],
        power_infos: vec![PowerInfo {
            power_id: Some(4),
            num: Some(2),
            max: Some(5),
        }],
        ..Default::default()
    };
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 0, 1)],
            sub_entitys: vec![entity(-2, 100, -1), entity(-3, 100, -2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    let promotion = manager.promote_reserves(&hp).remove(0);
    let queued = manager.queue_reserve_cycle(
        catalog(),
        crate::engine::fight::reserve::CycleCommand {
            defeated_uid: promotion.defeated_uid,
            entering_uid: promotion.entering_uid,
            team_type: promotion.team_type,
        },
    );
    manager.sync_to_fight(&mut fight);

    assert_eq!(queued.entity.uid, Some(-4));
    assert_eq!(queued.entity.model_id, Some(120384123));
    let enhance = queued.entity.enhance_info_box.unwrap();
    assert_eq!(enhance.uid, queued.entity.uid);
    assert_eq!(enhance.upgraded_options, [7]);
    assert_eq!(
        manager.snapshot(-2).unwrap().enhance_info_box.unwrap().uid,
        Some(-2)
    );
    assert_eq!(queued.entity.current_hp, Some(100));
    assert_eq!(queued.entity.position, Some(-2));
    assert_eq!(queued.entity.ex_point, Some(3));
    assert_eq!(queued.entity.shield_value, Some(20));
    assert_eq!(queued.entity.buffs[0].buff_id, Some(99));
    assert_eq!(queued.entity.power_infos[0].num, Some(2));
    assert_eq!(manager.snapshot(-3).unwrap().position, Some(-1));
    assert_eq!(manager.roster_lane(-1), Some(RosterLane::RetiringReserve));
    assert_eq!(manager.retire_reserve(-1).unwrap().uid, -1);
    assert_eq!(manager.roster_lane(-1), Some(RosterLane::Inactive));
    assert_eq!(
        manager.retire_reserve(-1),
        Err(EntityCommandError::InvalidCommand)
    );
    let defender = fight.defender.unwrap();
    assert_eq!(defender.entitys[0].uid, Some(-2));
    assert_eq!(
        defender
            .sub_entitys
            .iter()
            .filter_map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        [-3, -4]
    );
}

#[test]
fn reserve_cycle_appends_defender_battle_rule_passives_after_intrinsic_passives() {
    crate::test_support::init_config();
    let entity = |uid: i64, current_hp: i32, position: i32| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(120393512),
        position: Some(position),
        team_type: Some(2),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        passive_skill: vec![9260008, 201002, 9260001, 9260007],
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 0, 1)],
            sub_entitys: vec![entity(-2, 100, -1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    manager.extend_battle_rule_passives(Side::Defender, vec![9260008]);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    let promotion = manager.promote_reserves(&hp).remove(0);
    let queued = manager.queue_reserve_cycle(
        catalog(),
        crate::engine::fight::reserve::CycleCommand {
            defeated_uid: promotion.defeated_uid,
            entering_uid: promotion.entering_uid,
            team_type: promotion.team_type,
        },
    );

    assert_eq!(
        queued.entity.passive_skill,
        vec![201002, 9260001, 9260007, 9260008]
    );
    assert_eq!(
        manager.passive_skills(queued.entity.uid.unwrap()),
        Some(&[201002, 9260001, 9260007, 9260008][..])
    );
}

#[test]
fn defeated_combatant_count_keeps_prior_waves_and_excludes_special_entities() {
    let entity = |uid, current_hp, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 0, 1)],
            sub_entitys: vec![entity(-2, 100, -1)],
            sp_entitys: vec![entity(-9, 0, SPECIAL_POSITION)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    assert_eq!(manager.defeated_combatant_count(2, &hp), 1);

    let next = entity(-3, 0, 1);
    hp.register(&next);
    manager.replace_team_roster(catalog(), 2, std::slice::from_ref(&next), &[]);
    manager.sync_to_fight(&mut fight);

    assert_eq!(manager.defeated_combatant_count(2, &hp), 2);
}

#[test]
fn transform_replaces_identity_without_changing_uid_or_position() {
    crate::test_support::init_config();
    let mut original = Defender::test_monster(251417, -7, 1, 2).unwrap();
    original.passive_skill.push(71004);
    original.buffs.push(BuffInfo {
        buff_id: Some(229103),
        uid: Some(100_007),
        from_uid: Some(-7),
        ..Default::default()
    });
    let mut fight = Fight {
        battle_id: Some(2514),
        defender: Some(FightTeam {
            entitys: vec![original],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(40006, "MonsterChange"),
                },
                source_uid: -7,
                target_uid: -7,
                operation: EntityOperation::Transform {
                    model_id: 251407,
                    parameters: [1000, 1],
                },
            },
            &hp,
        )
        .unwrap();
    manager.sync_to_fight(&mut fight);

    assert_eq!(changes.entity.uid, Some(-7));
    assert_eq!(changes.entity.position, Some(1));
    assert_eq!(changes.entity.model_id, Some(251407));
    assert!(changes.entity.passive_skill.contains(&1144005));
    assert!(!changes.entity.passive_skill.contains(&1144006));
    assert!(changes.entity.passive_skill.contains(&71004));
    assert!(changes.entity.buffs.is_empty());
    assert_eq!(
        manager.passive_override(-7),
        Some(changes.entity.passive_skill.as_slice())
    );
    assert_eq!(fight.defender.unwrap().entitys[0].model_id, Some(251407));
}

#[test]
fn transform_carries_encounter_attribute_scaling_into_the_new_form() {
    crate::test_support::init_config();
    let mut original = Defender::test_monster(30111001, -1, 1, 2).unwrap();
    original.passive_skill.splice(0..0, [530000151, 71004]);
    let captured = HeroAttribute {
        hp: Some(67_680),
        attack: Some(1_696),
        defense: Some(1_000),
        mdefense: Some(736),
        technic: Some(210),
        multi_hp_idx: Some(0),
        multi_hp_num: Some(0),
    };
    original.current_hp = Some(0);
    original.attr = Some(captured);
    original.base_attr = Some(captured);
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![original],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(40006, "MonsterChange"),
                },
                source_uid: -1,
                target_uid: -1,
                operation: EntityOperation::Transform {
                    model_id: 30111005,
                    parameters: [1000, 0],
                },
            },
            &hp,
        )
        .unwrap();

    let restored = HeroAttribute {
        multi_hp_idx: Some(-1),
        ..captured
    };
    assert_eq!(changes.entity.attr, Some(restored));
    assert_eq!(changes.entity.base_attr, Some(restored));
    assert_eq!(changes.entity.current_hp, captured.hp);
    assert_eq!(
        changes.entity.passive_skill,
        [
            530000151, 71004, 530000741, 530000742, 530002746, 530000747, 530000153,
        ]
    );
}

#[test]
fn transform_without_hp_restoration_preserves_current_hp_and_phase_marker() {
    crate::test_support::init_config();
    let mut original = Defender::test_monster(900110103, -2, 1, 2).unwrap();
    original.current_hp = Some(658_185);
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![original],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(40006, "MonsterChange"),
                },
                source_uid: -2,
                target_uid: -2,
                operation: EntityOperation::Transform {
                    model_id: 900110104,
                    parameters: [0, 0],
                },
            },
            &hp,
        )
        .unwrap();

    assert_eq!(changes.entity.current_hp, Some(658_185));
    assert_eq!(changes.entity.attr.unwrap().multi_hp_idx, Some(0));
    assert_eq!(changes.entity.base_attr.unwrap().multi_hp_idx, Some(0));
}

#[test]
fn combatant_summon_joins_the_active_team_at_the_allocated_position() {
    crate::test_support::init_config();
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60008, "Summon"),
                },
                source_uid: -1,
                target_uid: -1,
                operation: EntityOperation::SummonCombatant {
                    model_id: 30111003,
                    position: 2,
                },
            },
            &HpManager::default(),
        )
        .unwrap();
    manager.sync_to_fight(&mut fight);

    assert_eq!(changes.entity.uid, Some(-2));
    assert_eq!(changes.entity.position, Some(2));
    assert_eq!(changes.entity.model_id, Some(30111003));
    assert_eq!(fight.defender.unwrap().entitys[1], changes.entity);

    let error = manager
        .execute_command_with_capacity(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60008, "Summon"),
                },
                source_uid: -1,
                target_uid: -1,
                operation: EntityOperation::SummonCombatant {
                    model_id: 30111003,
                    position: 4,
                },
            },
            &HpManager::default(),
            3,
        )
        .unwrap_err();
    assert_eq!(error, EntityCommandError::InvalidCommand);
}

#[test]
fn combatant_summon_takes_the_defeated_occupants_encounter_order() {
    crate::test_support::init_config();
    let entity = |uid, position, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1, 100), entity(-2, 2, 100), entity(-3, 3, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = EntityManager::seed(&fight);

    let summoned = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60008, "Summon"),
                },
                source_uid: -1,
                target_uid: -1,
                operation: EntityOperation::SummonCombatant {
                    model_id: 30111003,
                    position: 3,
                },
            },
            &hp,
        )
        .unwrap()
        .entity
        .uid
        .unwrap();

    assert_eq!(
        manager.ordered_uids().collect::<Vec<_>>(),
        [-1, -2, summoned, -3]
    );
    assert_eq!(manager.roster_lane(-3), Some(RosterLane::Replaced));

    manager.sync_to_fight(&mut fight);
    assert_eq!(
        fight
            .defender
            .unwrap()
            .entitys
            .iter()
            .filter_map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        [-1, -2, summoned]
    );
}

#[test]
fn passive_overrides_follow_roster_order() {
    let roster = [41, 17, 93, 8, 65, 22, 70, 3];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: roster
                .iter()
                .map(|&uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(1),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    for &uid in roster.iter().rev() {
        manager.update(FightEntityInfo {
            uid: Some(uid),
            passive_skill: vec![uid as i32],
            ..Default::default()
        });
    }

    assert_eq!(
        manager
            .passive_overrides()
            .map(|(uid, _)| uid)
            .collect::<Vec<_>>(),
        roster
    );
}

#[test]
fn move_back_and_move_front_keep_entity_order_synced_with_positions() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(1),
                    position: Some(2),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(30),
                    team_type: Some(1),
                    position: Some(3),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = EntityManager::seed(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60345, "MoveBack"),
    };

    manager
        .execute_move_back(
            super::position::MoveBackCommand {
                origin,
                target_uid: 10,
            },
            &hp,
        )
        .unwrap();
    assert_eq!(manager.ordered_uids().collect::<Vec<_>>(), [20, 10, 30, -1]);

    manager
        .execute_move_front(super::position::MoveFrontCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60292, "MoveFront"),
            },
            target_uid: 30,
            distance: 2,
        })
        .unwrap();
    assert_eq!(manager.ordered_uids().collect::<Vec<_>>(), [30, 20, 10, -1]);
}

#[test]
fn summon_combatant_clears_buffs_on_replaced_defeated_owner_only() {
    crate::test_support::init_config();
    let halo = |uid| sonettobuf::BuffInfo {
        uid: Some(uid),
        buff_id: Some(31340001),
        from_uid: Some(10),
        layer: Some(4),
        count: Some(1),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(1_000),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(0),
                    buffs: vec![halo(101)],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    team_type: Some(2),
                    position: Some(3),
                    current_hp: Some(0),
                    buffs: vec![halo(102)],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    assert!(managers.buff.has_buff_id(-2, 31340001));
    assert!(managers.buff.has_buff_id(-3, 31340001));

    let changes = managers
        .execute_entity(EntityCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60008, "Summon"),
            },
            source_uid: -1,
            target_uid: -1,
            operation: EntityOperation::SummonCombatant {
                model_id: 900043102,
                position: 2,
            },
        })
        .unwrap();

    assert_eq!(changes.replaced_uid, Some(-2));
    assert!(!managers.buff.has_buff_id(-2, 31340001));
    assert!(managers.buff.has_buff_id(-3, 31340001));
}
