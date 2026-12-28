use super::*;

#[test]
fn provoke_redirects_single_target_attacks_to_the_buff_source() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(229103),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let attack = TargetContext {
        runtime_target_uid: 11,
        active_skill_is_attack: true,
        ..Default::default()
    };

    assert_eq!(
        TargetResolver::resolve_action_targets(
            &TargetRequest {
                code: 1,
                raw: Vec::new(),
            },
            1,
            -1,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            attack,
        ),
        vec![10]
    );
    assert_eq!(
        TargetResolver::resolve_action_targets(
            &TargetRequest {
                code: 1,
                raw: Vec::new(),
            },
            1,
            -1,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            TargetContext {
                active_skill_is_attack: false,
                ..attack
            },
        ),
        vec![11]
    );
}

#[test]
fn provoke_makes_its_source_the_primary_multi_target_attack_target() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2), entity_at(12, 3)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(229103),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    assert_eq!(
        TargetResolver::resolve_action_targets(
            &TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
            109380001,
            -1,
            &TargetPool::from_fight(&fight),
            &mut RoundDeterminism::default(),
            None,
            TargetContext {
                runtime_target_uid: 11,
                active_skill_is_attack: true,
                ..Default::default()
            },
        ),
        vec![10, 11, 12]
    );
}

#[test]
fn taunt_and_mock_taunt_each_redirect_single_target_attacks() {
    init_config();
    for (buff_id, expected_uid) in [(5042, 10), (2220011, 11)] {
        let mut first = entity_at(10, 1);
        let mut second = entity_at(11, 2);
        let holder = if expected_uid == 10 {
            &mut first
        } else {
            &mut second
        };
        holder.buffs.push(BuffInfo {
            uid: Some(20),
            buff_id: Some(buff_id),
            from_uid: Some(expected_uid),
            ..Default::default()
        });
        let pool = TargetPool::from_fight(&Fight {
            attacker: Some(FightTeam {
                entitys: vec![first, second, entity_at(12, 3)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity_at(-1, 1)],
                ..Default::default()
            }),
            ..Default::default()
        });

        assert_eq!(
            TargetResolver::resolve_action_targets(
                &TargetRequest {
                    code: 1,
                    raw: Vec::new(),
                },
                1,
                -1,
                &pool,
                &mut RoundDeterminism::default(),
                None,
                TargetContext {
                    runtime_target_uid: 12,
                    active_skill_is_attack: true,
                    ..Default::default()
                },
            ),
            vec![expected_uid]
        );
    }
}

#[test]
fn taunt_does_not_redirect_followup_or_riposte_single_target_attacks() {
    init_config();
    let mut taunter = entity_at(10, 1);
    taunter.buffs.push(BuffInfo {
        uid: Some(20),
        buff_id: Some(5042),
        from_uid: Some(10),
        ..Default::default()
    });
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![taunter, entity_at(12, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    });

    for extra_kind in [
        crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp,
        crate::engine::skill::condition::extra::ExtraSkillKind::Riposte,
    ] {
        assert_eq!(
            TargetResolver::resolve_action_targets(
                &TargetRequest {
                    code: 1,
                    raw: Vec::new(),
                },
                1,
                -1,
                &pool,
                &mut RoundDeterminism::default(),
                None,
                TargetContext {
                    runtime_target_uid: 12,
                    active_skill_is_attack: true,
                    extra_skill_kind: extra_kind.id(),
                    ..Default::default()
                },
            ),
            vec![12]
        );
    }
}

#[test]
fn taunt_target_redirects_non_extra_attack_explicit_target_and_skips_non_attacks_or_extras() {
    init_config();
    let mut taunter = entity_at(-3, 3);
    taunter.buffs.push(BuffInfo {
        uid: Some(20),
        buff_id: Some(500301),
        from_uid: Some(-3),
        ..Default::default()
    });
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1), taunter],
            ..Default::default()
        }),
        ..Default::default()
    });

    // Redirects both enemy-selected and ally-selected non-extra attack invocations.
    assert_eq!(taunt_target(10, Some(-1), &pool, true, 0), Some(-3));
    assert_eq!(taunt_target(10, Some(11), &pool, true, 0), Some(-3));
    // Keeps target when already pointing at a taunting enemy.
    assert_eq!(taunt_target(10, Some(-3), &pool, true, 0), None);
    // Skips non-attack skills and FollowUp/Riposte extra skills.
    assert_eq!(taunt_target(10, Some(-1), &pool, false, 0), None);
    assert_eq!(
        taunt_target(
            10,
            Some(-1),
            &pool,
            true,
            crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp.id()
        ),
        None
    );
    assert_eq!(
        taunt_target(
            10,
            Some(-1),
            &pool,
            true,
            crate::engine::skill::condition::extra::ExtraSkillKind::Riposte.id()
        ),
        None
    );
}

#[test]
fn runtime_view_sees_buffs_and_deaths_applied_after_fight_setup() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let initial_pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
            crate::engine::manager::buff::BuffGrant {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: -1,
                buff_id: 229103,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))
        .unwrap();
    managers.hp.lose(11, 100, 0, None);

    let pool = initial_pool.runtime_view(&managers);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([SkillTargetChoice {
        skill_id: 1,
        source_uid: -1,
        target_code: 201,
        targets: vec![11],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    }]);
    let targets = TargetResolver::resolve_action_targets(
        &TargetRequest {
            code: 201,
            raw: Vec::new(),
        },
        1,
        -1,
        &pool,
        &mut determinism,
        Some(&managers),
        TargetContext {
            active_skill_is_attack: true,
            ..Default::default()
        },
    );

    assert_eq!(targets, vec![10]);
    assert!(pool.entity(11).is_none());
}

#[test]
fn runtime_view_uses_the_committed_transformed_identity() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(30111001),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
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
    managers
        .execute_entity(crate::engine::manager::entity::EntityCommand {
            origin: crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::Behavior,
                key: crate::engine::skill::rule::DefinitionKey::new(40006, "MonsterChange"),
            },
            source_uid: -1,
            target_uid: -1,
            operation: crate::engine::manager::entity::EntityOperation::Transform {
                model_id: 30111005,
                parameters: [1000, 0],
            },
        })
        .unwrap();

    let transformed = base.runtime_view(&managers);

    assert_eq!(transformed.entity(-1).unwrap().model_id, 30111005);
}

#[test]
fn select_last_705_deprioritizes_secondary_and_default_targets_and_emits_wire_cue() {
    init_config();
    let def = crate::engine::skill::buff_act::registry::find(705, "SelectLast")
        .expect("705 SelectLast is registered");
    let supports = def.supports.expect("705 SelectLast supports validator");
    assert!(supports(&[]));
    assert!(!supports(&[1]));
    let wire = def.wire.expect("705 SelectLast wire definition");
    assert_eq!(
        wire.markers(crate::engine::skill::buff_act::wire::WirePhase::Add),
        &[sonettobuf::effect_type_enum::EffectType::Selectlast as i32]
    );

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    position: Some(1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(104331122),
                        from_uid: Some(-1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                entity_at(-2, 2),
                entity_at(-3, 3),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    // Secondary targets (TargetRule::SecondaryEnemies = 216) put SelectLast (-1) last.
    assert_eq!(
        TargetResolver::resolve_action_targets(
            &TargetRequest {
                code: 216,
                raw: Vec::new(),
            },
            1,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            TargetContext {
                runtime_target_uid: -2,
                active_skill_is_attack: true,
                ..Default::default()
            },
        ),
        vec![-3, -1]
    );

    // Unselected random enemy (TargetRule::RandomEnemy = 236) skips SelectLast (-1) when non-SelectLast enemies exist.
    assert_eq!(
        TargetResolver::resolve_action_targets(
            &TargetRequest {
                code: 236,
                raw: Vec::new(),
            },
            1,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            TargetContext {
                runtime_target_uid: 0,
                active_skill_is_attack: true,
                ..Default::default()
            },
        ),
        vec![-2]
    );

    // Explicit selection still targets the SelectLast entity (-1).
    assert_eq!(
        TargetResolver::resolve_action_targets(
            &TargetRequest {
                code: 236,
                raw: Vec::new(),
            },
            1,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            TargetContext {
                runtime_target_uid: -1,
                active_skill_is_attack: true,
                ..Default::default()
            },
        ),
        vec![-1]
    );
}

#[test]
fn confusion_redirects_cards_to_matching_target_limit_side() {
    init_config();
    let mut confused_actor = entity_at(10, 1);
    confused_actor.skill_group1 = vec![31270121];
    confused_actor.skill_group2 = vec![31460214];
    confused_actor.buffs.push(sonettobuf::BuffInfo {
        buff_id: Some(22301871),
        uid: Some(1001),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![confused_actor, entity_at(11, 2), entity_at(12, 3)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1), entity_at(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = crate::engine::skill::effect::SkillEffectCatalog::from_fight(
        crate::test_support::game_data(),
        &fight,
    );
    let mut determinism = RoundDeterminism::with_seed(7);

    // Unconfused ally is not redirected.
    assert_eq!(
        crate::engine::skill::target::resolve::confused_target(
            11,
            31270121,
            1,
            &pool,
            &catalog,
            &mut determinism,
        ),
        None
    );

    // Confused actor with ally-side skill (targetLimit = 2) picks a living ally and honors valid seeds.
    determinism.replace_confused_targets([
        crate::engine::runtime::determinism::ConfusedTargetChoice {
            source_uid: 10,
            skill_id: 31270121,
            card_index: 2,
            target_uid: 12,
        },
        crate::engine::runtime::determinism::ConfusedTargetChoice {
            source_uid: 10,
            skill_id: 31270121,
            card_index: 3,
            target_uid: -1, // invalid for ally-side skill; ignored
        },
        crate::engine::runtime::determinism::ConfusedTargetChoice {
            source_uid: 10,
            skill_id: 31460214,
            card_index: 4,
            target_uid: -2,
        },
    ]);
    assert_eq!(
        crate::engine::skill::target::resolve::confused_target(
            10,
            31270121,
            2,
            &pool,
            &catalog,
            &mut determinism,
        ),
        Some(12)
    );
    let fallback_ally = crate::engine::skill::target::resolve::confused_target(
        10,
        31270121,
        3,
        &pool,
        &catalog,
        &mut determinism,
    )
    .expect("ally-side confused cast should choose a living ally");
    assert!([10, 11, 12].contains(&fallback_ally));

    // Confused actor with enemy-side skill (targetLimit = 1) honors valid enemy seed.
    assert_eq!(
        crate::engine::skill::target::resolve::confused_target(
            10,
            31460214,
            4,
            &pool,
            &catalog,
            &mut determinism,
        ),
        Some(-2)
    );

    // Mid-round runtime_view reflects both defeated candidates and dispelled Chaos.
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.lose(12, 100, 0, None);
    let after_death_pool = pool.runtime_view(&managers);
    determinism.replace_confused_targets([
        crate::engine::runtime::determinism::ConfusedTargetChoice {
            source_uid: 10,
            skill_id: 31270121,
            card_index: 5,
            target_uid: 12, // defeated mid-round; must not be picked
        },
    ]);
    let living_ally = crate::engine::skill::target::resolve::confused_target(
        10,
        31270121,
        5,
        &after_death_pool,
        &catalog,
        &mut determinism,
    )
    .expect("ally-side confused cast should choose a living ally");
    assert!([10, 11].contains(&living_ally));

    managers
        .execute_buff(crate::engine::manager::buff::BuffCommand::Remove(
            crate::engine::manager::buff::BuffRemove {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
                },
                target_uid: 10,
                selector: crate::engine::manager::buff::BuffRemoveSelector::Uid(1001),
            },
        ))
        .unwrap();
    let after_dispel_pool = pool.runtime_view(&managers);
    assert_eq!(
        crate::engine::skill::target::resolve::confused_target(
            10,
            31270121,
            6,
            &after_dispel_pool,
            &catalog,
            &mut determinism,
        ),
        None
    );
}
