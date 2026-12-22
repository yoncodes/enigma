use super::*;
use crate::engine::skill::rule::{DefinitionKey, RuleDomain};
use sonettobuf::{BuffInfo, EnhanceInfoBox, FightTeam, HeroAttribute, PowerInfo};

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
                distance: 1,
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
