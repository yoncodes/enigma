use super::*;

#[test]
fn selected_attack_without_client_input_uses_the_first_enemy() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1), entity_at(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();

    assert_eq!(
        resolve_code_with_context(
            1,
            10,
            &pool,
            &mut determinism,
            TargetContext {
                active_skill_is_attack: true,
                ..Default::default()
            },
        ),
        vec![-1]
    );
}

#[test]
fn mass_enemy_target_prioritizes_the_causing_skill_target() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2), entity_at(12, 3)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    assert!(!managers.catalog().skill_is_attack(109380004));

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
            109380004,
            -1,
            &pool,
            &mut RoundDeterminism::default(),
            Some(&managers),
            TargetContext {
                runtime_target_uid: -1,
                causing_skill_target_uid: 11,
                active_skill_is_attack: true,
                ..Default::default()
            },
        ),
        vec![11, 10, 12]
    );
}

#[test]
fn non_attack_mass_enemy_card_starts_with_the_selected_enemy() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1), entity_at(-2, 2), entity_at(-3, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    assert!(!managers.catalog().skill_is_attack(30200121));
    let resolve = |context| {
        TargetResolver::resolve(
            &TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
            30200121,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            Some(&managers),
            TargetContext {
                runtime_target_uid: -2,
                active_skill_id: 30200121,
                active_skill_source_uid: 10,
                ..context
            },
        )
    };

    assert_eq!(
        resolve(TargetContext {
            card_selected_target_uid: -2,
            ..Default::default()
        }),
        vec![-2, -1, -3]
    );
    assert_eq!(resolve(TargetContext::default()), vec![-1, -2, -3]);
    assert_eq!(
        resolve(TargetContext {
            causing_skill_target_uid: -3,
            ..Default::default()
        }),
        vec![-1, -2, -3]
    );
}

#[test]
fn selected_attack_rejects_an_ally_without_changing_non_attack_selection() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1), entity_at(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let selected = TargetContext {
        runtime_target_uid: 11,
        ..Default::default()
    };

    assert_eq!(
        resolve_code_with_context(
            1,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            TargetContext {
                active_skill_is_attack: true,
                ..selected
            },
        ),
        vec![-1]
    );
    assert_eq!(
        resolve_code_with_context(1, 10, &pool, &mut RoundDeterminism::default(), selected,),
        vec![11]
    );
}

#[test]
fn delegated_ultimate_draws_a_random_enemy_when_the_card_selected_an_ally() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1), entity_at(-2, 2), entity_at(-3, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let delegated = TargetContext {
        runtime_target_uid: 11,
        active_skill_id: 1001,
        active_skill_source_uid: 10,
        active_skill_is_attack: true,
        active_skill_mode: crate::engine::skill::action::SkillExecutionMode::DirectBig,
        ..Default::default()
    };
    let action = |determinism: &mut RoundDeterminism, context| {
        TargetResolver::resolve_action_targets(
            &TargetRequest {
                code: 1,
                raw: Vec::new(),
            },
            1001,
            10,
            &pool,
            determinism,
            None,
            context,
        )
    };
    let recorded = || {
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_skill_target_choices([SkillTargetChoice {
            skill_id: 1001,
            source_uid: 10,
            target_code: 1,
            targets: vec![-3],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        }]);
        determinism
    };

    assert_eq!(action(&mut recorded(), delegated), vec![-3]);
    assert_eq!(
        action(
            &mut RoundDeterminism::default(),
            TargetContext {
                runtime_target_uid: -2,
                ..delegated
            }
        ),
        vec![-2]
    );
    assert_eq!(
        action(
            &mut recorded(),
            TargetContext {
                active_skill_is_attack: false,
                ..delegated
            }
        ),
        vec![11]
    );
    assert_eq!(
        resolve_code_with_context(1, 10, &pool, &mut recorded(), delegated),
        vec![-1]
    );
}

#[test]
fn unselected_active_attack_draws_a_random_enemy_while_explicit_selection_stays_selected() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1), entity_at(-2, 2), entity_at(-3, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let unselected = TargetContext {
        runtime_target_uid: 0,
        active_card_index: 5,
        active_skill_id: 370001002,
        active_skill_source_uid: 10,
        active_skill_is_attack: true,
        active_skill_mode: crate::engine::skill::action::SkillExecutionMode::Active,
        ..Default::default()
    };
    let action = |determinism: &mut RoundDeterminism, context| {
        TargetResolver::resolve_action_targets(
            &TargetRequest {
                code: 1,
                raw: Vec::new(),
            },
            370001002,
            10,
            &pool,
            determinism,
            None,
            context,
        )
    };
    let recorded = || {
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_skill_target_choices([SkillTargetChoice {
            skill_id: 370001002,
            source_uid: 10,
            target_code: 1,
            targets: vec![-3],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        }]);
        determinism
    };

    assert_eq!(action(&mut recorded(), unselected), vec![-3]);
    let mut expanded_capture = RoundDeterminism::default();
    expanded_capture.enqueue_skill_target_choices([SkillTargetChoice {
        skill_id: 370001002,
        source_uid: 10,
        target_code: 1,
        targets: vec![-2, -3],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    }]);
    assert_eq!(action(&mut expanded_capture, unselected), vec![-2]);
    let mut unrecorded = RoundDeterminism::default();
    let mut expected_rng = RoundDeterminism::default();
    let expected_target = resolve_code(206, 10, &pool, &mut expected_rng);
    assert_eq!(action(&mut unrecorded, unselected), expected_target);
    assert_eq!(
        unrecorded.lua_random_index(100),
        expected_rng.lua_random_index(100)
    );
    assert_eq!(
        action(
            &mut recorded(),
            TargetContext {
                active_card_index: 0,
                ..unselected
            }
        ),
        vec![-1]
    );
    assert_eq!(
        action(
            &mut recorded(),
            TargetContext {
                runtime_target_uid: -2,
                ..unselected
            }
        ),
        vec![-2]
    );
    assert_eq!(
        action(
            &mut recorded(),
            TargetContext {
                active_skill_is_attack: false,
                ..unselected
            }
        ),
        Vec::<i64>::new()
    );
    assert_eq!(
        resolve_code_with_context(1, 10, &pool, &mut recorded(), unselected),
        vec![-1]
    );
}

#[test]
fn ally_single_target_opcodes_keep_their_exact_selection_rules() {
    init_config();
    let mut first = entity_stats(10, 1, 40, 100, 0);
    first.attr.as_mut().unwrap().attack = Some(100);
    let mut second = entity_stats(11, 2, 30, 50, 0);
    second.attr.as_mut().unwrap().attack = Some(300);
    let mut third = entity_stats(12, 3, 80, 100, 0);
    third.attr.as_mut().unwrap().attack = Some(200);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![first, second, third],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([SkillTargetChoice {
        skill_id: 1001,
        source_uid: 10,
        target_code: 106,
        targets: vec![12],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    }]);

    assert_eq!(resolve_code(106, 10, &pool, &mut determinism), vec![12]);
    assert_eq!(
        resolve_code(107, 10, &pool, &mut RoundDeterminism::default()),
        vec![10]
    );
    assert_eq!(
        resolve_code(108, 10, &pool, &mut RoundDeterminism::default()),
        vec![11]
    );
    assert_eq!(
        resolve_code(109, 10, &pool, &mut RoundDeterminism::default()),
        vec![10]
    );
}

#[test]
fn lowest_ally_codes_differ_on_caster_eligibility_in_v7() {
    init_config();
    for (version, other) in [(6, 10), (7, 11)] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![
                    entity_stats(10, 1, 40, 100, 0),
                    entity_stats(11, 2, 30, 50, 0),
                    entity_stats(12, 3, 80, 100, 0),
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let managers = BattleManagers::seeded(&fight);
        for (code, expected) in [(107, other), (109, 10)] {
            assert_eq!(
                TargetResolver::resolve(
                    &TargetRequest {
                        code,
                        raw: Vec::new()
                    },
                    430811,
                    10,
                    &pool,
                    &mut RoundDeterminism::default(),
                    Some(&managers),
                    TargetContext::default(),
                ),
                [expected]
            );
        }
    }
}

#[test]
fn highest_attack_ally_code_108_excludes_caster_in_v7() {
    init_config();
    for (version, expected) in [(6, 10), (7, 11)] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        position: Some(1),
                        current_hp: Some(100),
                        attr: Some(HeroAttribute {
                            hp: Some(100),
                            attack: Some(2_187),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        position: Some(2),
                        current_hp: Some(100),
                        attr: Some(HeroAttribute {
                            hp: Some(100),
                            attack: Some(1_640),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let managers = BattleManagers::seeded(&fight);
        assert_eq!(
            TargetResolver::resolve(
                &TargetRequest {
                    code: 108,
                    raw: Vec::new()
                },
                7253701,
                10,
                &pool,
                &mut RoundDeterminism::default(),
                Some(&managers),
                TargetContext::default(),
            ),
            [expected]
        );
    }
}

#[test]
fn resolves_lowest_highest_and_position_targets() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity_stats(10, 1, 80, 100, 1),
                entity_stats(11, 2, 30, 100, 5),
                entity_stats(12, 3, 50, 100, 2),
                entity_stats(13, 4, 60, 100, 3),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity_stats(-10, 1, 70, 100, 0),
                entity_stats(-11, 2, 90, 100, 0),
                entity_stats(-12, 3, 20, 100, 0),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();

    assert_eq!(resolve_code(109, 10, &pool, &mut determinism), vec![11]);
    assert_eq!(resolve_code(112, 10, &pool, &mut determinism), vec![11]);
    assert_eq!(resolve_code(113, 10, &pool, &mut determinism), vec![10]);
    assert_eq!(resolve_code(208, 10, &pool, &mut determinism), vec![-11]);
    assert_eq!(resolve_code(223, 10, &pool, &mut determinism), vec![-11]);
    assert_eq!(resolve_code(228, 10, &pool, &mut determinism), vec![-12]);
    assert_eq!(resolve_code(117, 11, &pool, &mut determinism), vec![10, 12]);
    assert_eq!(resolve_code(118, 11, &pool, &mut determinism), vec![12]);
    assert_eq!(resolve_code(128, 11, &pool, &mut determinism), vec![10]);
    assert_eq!(resolve_code(120, 11, &pool, &mut determinism), vec![11, 10]);
    assert_eq!(resolve_code(123, 11, &pool, &mut determinism), vec![12, 13]);
    assert_eq!(resolve_code(127, 11, &pool, &mut determinism), vec![13]);
}

#[test]
fn burn_priority_uses_current_stacks_and_observed_ties() {
    init_config();
    for layers in [[8, 7, 13], [0, 0, 0]] {
        let enemy = |uid, position, layers| FightEntityInfo {
            buffs: if layers > 0 {
                vec![BuffInfo {
                    buff_id: Some(4150001),
                    uid: Some(100 - uid),
                    from_uid: Some(10),
                    layer: Some(layers),
                    ..Default::default()
                }]
            } else {
                Vec::new()
            },
            ..entity_at(uid, position)
        };
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![entity_at(10, 1)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    enemy(-1, 1, layers[0]),
                    enemy(-2, 2, layers[1]),
                    enemy(-3, 3, layers[2]),
                ],
                sub_entitys: vec![enemy(-4, 4, 99)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_skill_target_choices([SkillTargetChoice {
            skill_id: 31020141,
            source_uid: 10,
            target_code: 231,
            targets: vec![-3],
            additional_targets: vec![],
            crit_targets: vec![],
            additional_crit_targets: vec![],
        }]);
        let request = TargetRequest {
            code: 231,
            raw: vec![],
        };
        let context = TargetContext {
            runtime_target_uid: -2,
            ..Default::default()
        };
        let mut expected = determinism.clone();
        assert_eq!(
            TargetResolver::resolve(
                &request,
                31020141,
                10,
                &pool,
                &mut determinism,
                Some(&managers),
                // The hit target, even when it no longer has the most Burn.
                TargetContext {
                    runtime_target_uid: -1,
                    ..context
                },
            ),
            vec![-1],
        );
        assert_eq!(determinism.skill_targets.len(), 1);
        assert_eq!(
            determinism.lua_random_index(100),
            expected.lua_random_index(100)
        );
        assert_eq!(
            TargetResolver::resolve_action_targets(
                &request,
                31020141,
                10,
                &pool,
                &mut determinism,
                Some(&managers),
                context,
            ),
            vec![-3],
        );
        assert_eq!(resolve_code(223, 10, &pool, &mut determinism), vec![-2]);
        if layers == [8, 7, 13] {
            for captured in [None, Some(-2)] {
                let mut determinism = RoundDeterminism::default();
                if let Some(target) = captured {
                    determinism.enqueue_skill_target_choices([SkillTargetChoice {
                        skill_id: 31020141,
                        source_uid: 10,
                        target_code: 231,
                        targets: vec![target],
                        additional_targets: vec![],
                        crit_targets: vec![],
                        additional_crit_targets: vec![],
                    }]);
                }
                let mut expected = determinism.clone();
                assert_eq!(
                    TargetResolver::resolve_action_targets(
                        &request,
                        31020141,
                        10,
                        &pool,
                        &mut determinism,
                        Some(&managers),
                        context,
                    ),
                    vec![-3],
                );
                assert_eq!(
                    determinism.lua_random_index(100),
                    expected.lua_random_index(100),
                );
            }
        }
    }
}
#[test]
fn highest_ex_point_uses_current_main_ally_moxie() {
    let mut recoleta = entity_stats(10, 1, 100, 100, 0);
    recoleta.model_id = Some(3114);
    let mut device = entity_stats(13, 3, 100, 100, 65);
    device.ex_point_type =
        Some(crate::engine::manager::ex_point::ExPointKind::DevicePower.as_wire());
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![recoleta, entity_stats(11, 2, 100, 100, 0), device],
            sub_entitys: vec![entity_stats(12, -1, 100, 100, 10)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.ex_point.set(11, 11, 3, 0);

    let targets = TargetResolver::resolve(
        &TargetRequest {
            code: 112,
            raw: Vec::new(),
        },
        1001,
        10,
        &pool,
        &mut RoundDeterminism::default(),
        Some(&managers),
        TargetContext::default(),
    );

    assert_eq!(targets, vec![11]);

    managers.ex_point.set(10, 10, 7, 0);
    let catalog = crate::engine::skill::effect::SkillEffectCatalog::from_roots(
        crate::test_support::game_data(),
        [311401511],
        [],
    );
    let request = catalog.logic_request(311401511);
    assert!(!is_supported_target(request));
    assert!(
        TargetResolver::resolve(
            request,
            311401511,
            0,
            &pool,
            &mut RoundDeterminism::default(),
            Some(&managers),
            TargetContext::default(),
        )
        .is_empty()
    );
    let resolve = |request: &TargetRequest, pool: &TargetPool| {
        TargetResolver::resolve_action_targets(
            request,
            311401511,
            0,
            pool,
            &mut RoundDeterminism::default(),
            Some(&managers),
            TargetContext::default(),
        )
    };
    assert_eq!(resolve(request, &pool), vec![11]);
    assert_eq!(
        resolve(
            &TargetRequest {
                code: 112,
                raw: Vec::new()
            },
            &pool
        ),
        vec![10]
    );

    let mut solo = fight;
    solo.attacker.as_mut().unwrap().entitys.truncate(1);
    assert!(resolve(request, &TargetPool::from_fight(&solo)).is_empty());
}

#[test]
fn highest_moxie_action_prefers_selected_ally_only_when_tied() {
    let mut recoleta = entity_stats(10, 2, 100, 100, 4);
    recoleta.model_id = Some(3114);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity_stats(11, 1, 100, 100, 2),
                recoleta,
                entity_stats(12, 3, 100, 100, 2),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let request = TargetRequest {
        code: 112,
        raw: vec![3114],
    };
    let bare = TargetRequest {
        code: 112,
        raw: vec![],
    };
    let resolve = |request: &TargetRequest, skill_id, selected, managers: &BattleManagers| {
        TargetResolver::resolve_action_targets(
            request,
            skill_id,
            0,
            &pool,
            &mut RoundDeterminism::default(),
            Some(managers),
            TargetContext {
                runtime_target_uid: selected,
                ..Default::default()
            },
        )
    };
    // The tie order without a usable selection is unproven, so it is not pinned here.
    assert_eq!(resolve(&request, 311401511, 12, &managers), vec![12]);
    assert!(TargetResolver::tied_highest_moxie(
        &request, 0, 12, 11, &pool, &managers
    ));
    assert!(!TargetResolver::tied_highest_moxie(
        &request, 0, 12, 10, &pool, &managers
    ));
    managers.ex_point.set(10, 10, 0, 0);
    assert_eq!(resolve(&bare, 31140151, 12, &managers), vec![12]);
    // Effect slots have no selection of their own; the action's target must not
    // steer them.
    let effect = |selected| {
        TargetResolver::resolve(
            &bare,
            1001,
            11,
            &pool,
            &mut RoundDeterminism::default(),
            Some(&managers),
            TargetContext {
                runtime_target_uid: selected,
                ..Default::default()
            },
        )
    };
    assert_eq!(effect(12), effect(-1));
    managers.ex_point.set(12, 12, 1, 0);
    assert_eq!(resolve(&request, 311401511, 12, &managers), vec![11]);
    assert!(!TargetResolver::tied_highest_moxie(
        &request, 0, 11, 12, &pool, &managers
    ));
}
#[test]
fn bound_ally_target_requires_the_sources_completed_contract() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2), entity_at(12, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let request = TargetRequest {
        code: 309,
        raw: Vec::new(),
    };
    let resolve = |source_uid, managers: &BattleManagers| {
        TargetResolver::resolve(
            &request,
            433611,
            source_uid,
            &pool,
            &mut RoundDeterminism::default(),
            Some(managers),
            TargetContext::default(),
        )
    };

    assert!(resolve(10, &managers).is_empty());
    let origin = crate::engine::skill::rule::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(60092, "NotifyHeroContract"),
    };
    managers
        .contract
        .execute(crate::engine::manager::contract::ContractCommand::Offer {
            origin,
            owner_uid: 10,
            candidates: vec![11, 12],
        })
        .unwrap();
    managers
        .contract
        .execute(
            crate::engine::manager::contract::ContractCommand::SelectOwner {
                owner_uid: 10,
                bound_uid: 11,
            },
        )
        .unwrap();
    managers
        .contract
        .execute(
            crate::engine::manager::contract::ContractCommand::SelectBound {
                owner_uid: 10,
                bound_uid: 11,
            },
        )
        .unwrap();

    assert_eq!(resolve(10, &managers), vec![11]);
    assert!(resolve(12, &managers).is_empty());
}

#[test]
fn random_target_codes_validate_captured_choice() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-10, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    assert_eq!(resolve_code(206, 10, &pool, &mut determinism), vec![-10]);

    let mut determinism = RoundDeterminism::default();
    determinism.skill_targets.push(SkillTargetChoice {
        skill_id: 1001,
        source_uid: 10,
        target_code: 236,
        targets: vec![-10],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    });
    assert_eq!(resolve_code(236, 10, &pool, &mut determinism), vec![-10]);

    let mut determinism = RoundDeterminism::default();
    determinism.skill_targets.push(SkillTargetChoice {
        skill_id: 1001,
        source_uid: 10,
        target_code: 236,
        targets: vec![-99],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    });
    assert_eq!(resolve_code(236, 10, &pool, &mut determinism), vec![-10]);
}

#[test]
fn resolves_runtime_secondary_and_deterministic_random_targets() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity_stats(-10, 1, 70, 100, 0),
                entity_stats(-11, 2, 90, 100, 0),
                entity_stats(-12, 3, 20, 100, 0),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        runtime_target_uid: -11,
        logic_target: 202,
        extra_skill_kind: 0,
        ..Default::default()
    };

    assert_eq!(
        resolve_code_with_context(1, 10, &pool, &mut determinism, context),
        vec![-11]
    );
    assert_eq!(
        resolve_code_with_context(7, 10, &pool, &mut determinism, context),
        vec![-11]
    );
    assert_eq!(
        resolve_code_with_context(216, 10, &pool, &mut determinism, context),
        vec![-10, -12]
    );
    assert_eq!(
        resolve_code_with_context(252, 10, &pool, &mut determinism, context),
        vec![-10, -12]
    );
    assert_eq!(
        resolve_code_with_context(
            216,
            10,
            &pool,
            &mut determinism,
            TargetContext {
                logic_target: 201,
                ..context
            },
        ),
        vec![-10, -12]
    );

    let target = resolve_code_with_context(
        206,
        -10,
        &pool,
        &mut determinism,
        TargetContext {
            runtime_target_uid: -11,
            ..Default::default()
        },
    );
    assert_eq!(target.len(), 1);
    assert!(
        pool.attacker_all
            .iter()
            .any(|entity| entity.uid == target[0])
    );
    assert_eq!(
        resolve_code_with_context(236, 10, &pool, &mut determinism, context),
        vec![-11]
    );
    assert_eq!(
        resolve_code_with_context(201, 10, &pool, &mut determinism, TargetContext::default()),
        vec![-10, -11]
    );
}

#[test]
fn single_and_random_enemy_wraps_around_when_targeting_last_enemy() {
    let unit = |uid, team, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(100),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![unit(10, 1, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-10, 2, 1), unit(-11, 2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut determinism = RoundDeterminism::default();

    assert_eq!(
        resolve_code_with_context(
            201,
            10,
            &pool,
            &mut determinism,
            TargetContext {
                runtime_target_uid: -11,
                ..Default::default()
            },
        ),
        vec![-11, -10]
    );
    assert_eq!(
        resolve_code_with_context(
            201,
            10,
            &pool,
            &mut determinism,
            TargetContext {
                runtime_target_uid: -10,
                ..Default::default()
            },
        ),
        vec![-10, -11]
    );

    let solo_pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![unit(10, 1, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-10, 2, 1)],
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(
        resolve_code_with_context(
            201,
            10,
            &solo_pool,
            &mut determinism,
            TargetContext {
                runtime_target_uid: -10,
                ..Default::default()
            },
        ),
        vec![-10]
    );
}

#[test]
fn selected_ally_target_falls_back_to_first_living_field_ally_when_unselected() {
    init_config();
    let unit = |uid, team_type, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                unit(10, 1, 1),
                unit(11, 1, 2),
                unit(12, 1, 3),
                unit(13, 1, 4),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-10, 2, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let request = TargetRequest {
        code: 1,
        raw: Vec::new(),
    };
    let mut determinism = RoundDeterminism::default();

    // Vila's Wordless Song (30870122) has targetLimit=2 and logicTarget=1.
    assert_eq!(
        TargetResolver::resolve_action_targets(
            &request,
            30870122,
            13,
            &pool,
            &mut determinism,
            Some(&managers),
            TargetContext::default(),
        ),
        vec![10]
    );
    assert_eq!(
        TargetResolver::resolve_action_targets(
            &request,
            30870122,
            13,
            &pool,
            &mut determinism,
            Some(&managers),
            TargetContext {
                runtime_target_uid: 12,
                ..Default::default()
            },
        ),
        vec![12]
    );
    // An invalid/non-ally target falls back to the first living field ally.
    assert_eq!(
        TargetResolver::resolve_action_targets(
            &request,
            30870122,
            13,
            &pool,
            &mut determinism,
            Some(&managers),
            TargetContext {
                runtime_target_uid: -10,
                ..Default::default()
            },
        ),
        vec![10]
    );
}
