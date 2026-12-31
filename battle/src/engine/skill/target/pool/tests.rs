use super::*;
use sonettobuf::{FightTeam, HeroAttribute};

#[test]
fn grouped_career_exposes_each_configured_afflatus() {
    crate::test_support::init_config();
    let entity = TargetEntity::from_fight_entity(&FightEntityInfo {
        uid: Some(1),
        current_hp: Some(1),
        career: Some(101),
        ..Default::default()
    })
    .unwrap();

    assert!(entity.has_career(1));
    assert!(entity.has_career(2));
    assert!(!entity.has_career(3));
}

#[test]
fn selected_destiny_stone_replaces_character_battle_tags() {
    crate::test_support::init_config();
    let entity = TargetEntity::from_fight_entity(&FightEntityInfo {
        uid: Some(1),
        model_id: Some(3081),
        current_hp: Some(1),
        destiny_stone: Some(308101),
        destiny_rank: Some(1),
        ..Default::default()
    })
    .unwrap();

    assert_eq!(entity.battle_tags, vec![102, 114, 116]);
}

#[test]
fn monster_hidden_stats_use_the_instance_job_curve() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(30110801),
                entity_type: Some(2),
                level: Some(170),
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

    let entity = TargetPool::from_fight(&fight).defender_main.remove(0);

    assert_eq!(entity.crit_rate, 48);
    assert_eq!(entity.crit_dmg, 1200);
    assert_eq!(entity.crit_def, 387);
    assert_eq!(entity.add_dmg, 140);
    assert_eq!(entity.drop_dmg, 318);
}

#[test]
fn skill_slot_resolves_card_skill_ids_to_their_configured_effect() {
    crate::test_support::init_config();
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                skill_group1: vec![31260111, 31260112, 31260113],
                skill_group2: vec![31260121, 31260122, 31260123],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let managers = BattleManagers::default();

    assert_eq!(pool.skill_slot(&managers, 1, 31260171), 1);
    assert_eq!(pool.skill_slot(&managers, 1, 31260172), 1);
    assert_eq!(pool.skill_slot(&managers, 1, 31260121), 2);
}

#[test]
fn skill_slot_resolves_card_choice_child_skills_to_parent_group() {
    crate::test_support::init_config();
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(1),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    skill_group2: vec![312001215],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(2),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let managers = BattleManagers::default();

    assert_eq!(pool.skill_slot(&managers, 1, 31200231), 2);
    assert_eq!(pool.skill_slot(&managers, 2, 31200231), -1);
}

#[test]
fn trial_skill_identity_fills_only_missing_groups_without_changing_deck_ownership() {
    crate::test_support::init_config();
    let configured = crate::catalog::BattleCatalog::new(crate::test_support::game_data())
        .trial_skill_groups(116_385_001, 3_149)
        .unwrap();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(3_149),
                trial_id: Some(116_385_001),
                current_hp: Some(1),
                skill_group1: vec![999],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let entity = TargetPool::from_fight(&fight).attacker_main.remove(0);

    assert_eq!(entity.skill_group1, vec![999]);
    assert_eq!(entity.skill_group2, configured.group2);
    assert_eq!(crate::engine::manager::card::start::deck_size(&fight), 16);

    let empty_captured_groups = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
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
    let runtime_entity = TargetPool::from_fight(&empty_captured_groups)
        .attacker_main
        .remove(0);

    assert_eq!(runtime_entity.skill_group1, configured.group1);
    assert_eq!(
        crate::engine::manager::card::start::deck_size(&empty_captured_groups),
        0
    );
}

#[test]
fn trial_skill_identity_rejects_missing_or_mismatched_identity() {
    crate::test_support::init_config();

    for (trial_id, model_id) in [(None, 3_149), (Some(0), 3_149), (Some(116_385_001), 999)] {
        let entity = TargetEntity::from_fight_entity(&FightEntityInfo {
            uid: Some(1),
            model_id: Some(model_id),
            trial_id,
            current_hp: Some(1),
            ..Default::default()
        })
        .unwrap();

        assert!(entity.skill_group1.is_empty());
        assert!(entity.skill_group2.is_empty());
    }
}

#[test]
fn emitter_uses_average_attacker_stats_without_joining_the_team() {
    let entity = |uid, attack| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(1, 100), entity(2, 300)],
            player_entity: Some(entity(0, 0)),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 200)],
            ..Default::default()
        }),
        ..Default::default()
    });

    assert_eq!(
        pool.entity(crate::engine::manager::emitter::UID)
            .unwrap()
            .attack,
        200
    );
    assert_eq!(pool.attacker_main.len(), 2);
    assert_eq!(pool.team_type(0), Some(1));
    assert_eq!(
        pool.team_type(crate::engine::manager::emitter::UID),
        Some(1)
    );
    assert_eq!(
        pool.enemies(crate::engine::manager::emitter::UID, false)
            .iter()
            .map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        vec![-1]
    );
    assert!(pool.enemies(404, false).is_empty());
}

#[test]
fn team_uids_follow_roster_order() {
    crate::test_support::init_config();
    let roster = [41, 17, 93, 8, 65, 22, 70, 3];
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: roster
                .iter()
                .map(|&uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(1),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    });

    let mut expected = roster.to_vec();
    expected.extend([
        crate::engine::manager::emitter::UID,
        crate::engine::fight::rules::ATTACKER_SIDE_UID,
    ]);
    assert_eq!(pool.team_uids(1), expected);
}

#[test]
fn runtime_view_includes_a_committed_combatant_summon() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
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
    let base = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let summoned = managers
        .execute_entity(crate::engine::manager::entity::EntityCommand {
            origin: crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::Behavior,
                key: crate::engine::skill::rule::DefinitionKey::new(60008, "Summon"),
            },
            source_uid: -1,
            target_uid: -1,
            operation: crate::engine::manager::entity::EntityOperation::SummonCombatant {
                model_id: 116330100,
                position: 2,
            },
        })
        .unwrap()
        .entity
        .uid
        .unwrap();

    let current = base.runtime_view(&managers);

    assert_eq!(summoned, -2);
    assert_eq!(
        current
            .enemies(10, false)
            .iter()
            .map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        vec![-1, -2]
    );
    assert_eq!(current.entity(-2).unwrap().model_id, 116330100);
}

#[test]
fn runtime_view_keeps_a_replacement_before_its_defeated_event_subject() {
    crate::test_support::init_config();
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1), entity(-4, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let base = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.lose(-4, 100, 0, None);
    let replacement = managers
        .execute_entity(crate::engine::manager::entity::EntityCommand {
            origin: crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::Behavior,
                key: crate::engine::skill::rule::DefinitionKey::new(60008, "Summon"),
            },
            source_uid: -1,
            target_uid: -1,
            operation: crate::engine::manager::entity::EntityOperation::SummonCombatant {
                model_id: 116330100,
                position: 2,
            },
        })
        .unwrap()
        .entity
        .uid
        .unwrap();

    let current = base.runtime_view_including(&managers, Some(-4));

    assert_eq!(replacement, -5);
    assert_eq!(
        current
            .enemies(10, false)
            .iter()
            .map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        vec![-1, -5, -4]
    );
}

#[test]
fn combatant_sp_supporter_joins_attacker_main_and_card_pool_while_non_combatant_stays_out() {
    crate::test_support::init_config();
    let ally = |uid, position, skill_group1: Vec<i32>| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(uid as i32),
        team_type: Some(1),
        position: Some(position),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        skill_group1,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![ally(10, 1, vec![101])],
            sp_entitys: vec![ally(-6, 5, vec![22301911]), ally(-7, 6, Vec::new())],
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

    let from_fight = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    assert!(!from_fight.roster_changed(&managers));
    let from_managers = from_fight.runtime_view(&managers);

    assert_eq!(
        from_fight
            .attacker_main
            .iter()
            .map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        vec![10, -6]
    );
    assert_eq!(
        from_managers
            .attacker_main
            .iter()
            .map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        vec![10, -6]
    );
    assert_eq!(
        crate::engine::manager::card::pool::active_player_uids(&fight),
        vec![10, -6]
    );
}
