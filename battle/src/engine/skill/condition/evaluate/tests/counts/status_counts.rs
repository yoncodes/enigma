use super::*;

#[test]
fn per_buff_id_count_repeats_once_per_matching_layer() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    for _ in 0..5 {
        managers.buff.add(&managers.hp, 10, 10, 31260151, 1);
    }
    let condition = ParsedCondition {
        opcode: 61302,
        type_name: "PerBuffIdCount".into(),
        kind: ParsedConditionKind::BuffIdCount {
            buff_ids: vec![31260151],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        },
        raw_args: vec!["31260151".into()],
    };

    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        ),
        5
    );
}

#[test]
fn per_buff_id_counts_instances_and_explicit_layers() {
    init_config();
    let buff = |uid, id, layer| sonettobuf::BuffInfo {
        uid: Some(uid),
        buff_id: Some(id),
        from_uid: Some(10),
        layer: Some(layer),
        duration: Some(1),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![
                    buff(1, 90251, 1),
                    buff(2, 90251, 1),
                    buff(3, 12520121, 4),
                    buff(4, 6200507, 2),
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let raw_args = vec![
        "109320110".into(),
        "90251".into(),
        "12520121".into(),
        "6200507".into(),
    ];
    let condition = ParsedCondition {
        opcode: 59203,
        type_name: "PerBuffId".into(),
        kind: crate::engine::skill::condition::registry::parse(59203, "PerBuffId", &raw_args)
            .unwrap(),
        raw_args,
    };

    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        ),
        5
    );
}

#[test]
fn field_status_count_uses_distinct_authored_types_from_living_allies() {
    init_config();
    let entity = |uid, hp, buff_ids: &[i32]| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        buffs: buff_ids
            .iter()
            .enumerate()
            .map(|(index, &buff_id)| BuffInfo {
                buff_id: Some(buff_id),
                uid: Some(uid * 10 + index as i64),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let condition = exact_condition(
        539301,
        "PerSelfTeamTypeType2BuffTypeIdNum",
        &["3", "5", "1,3,5,7,14"],
    );
    for (special_hp, expected) in [(100, 1), (0, 0)] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![
                    entity(10, 100, &[30630113, 308301511, 101]),
                    entity(11, 100, &[30630113]),
                ],
                sp_entitys: vec![entity(12, special_hp, &[91130033])],
                sub_entitys: vec![entity(13, 100, &[91130034])],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .buff
            .register_entity(&fight.attacker.as_ref().unwrap().sp_entitys[0], 1);
        assert_eq!(
            conditions_fire_count(
                std::slice::from_ref(&condition),
                10,
                &[10, 11],
                Some(&managers),
                &TargetPool::from_fight(&fight),
                TargetContext::default(),
            ),
            expected,
        );
    }
}

#[test]
fn target_status_type_count_repeats_once_per_distinct_type() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![
                    BuffInfo {
                        buff_id: Some(400901),
                        uid: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(400902),
                        uid: Some(2),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(712313),
                        uid: Some(3),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let condition = ParsedCondition {
        opcode: 85203,
        type_name: "PerBuffTypeCountGroupByTypeId".into(),
        kind: ParsedConditionKind::PerTeamBuffStatusTypeCount {
            status_ids: vec![1, 3, 5, 14],
            divisor: 1,
            max_count: i32::MAX,
        },
        raw_args: vec!["1,3,5".into(), "14".into()],
    };

    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        ),
        2
    );
}

#[test]
fn status_layer_count_with_limit_sums_neg_status_layers_and_clamps_to_max() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    buffs: vec![
                        BuffInfo {
                            buff_id: Some(4150001),
                            uid: Some(1),
                            layer: Some(6),
                            ..Default::default()
                        },
                        BuffInfo {
                            buff_id: Some(4081),
                            uid: Some(2),
                            ..Default::default()
                        },
                        BuffInfo {
                            buff_id: Some(4081),
                            uid: Some(3),
                            ..Default::default()
                        },
                        BuffInfo {
                            buff_id: Some(31110143),
                            uid: Some(4),
                            ..Default::default()
                        },
                        BuffInfo {
                            buff_id: Some(4021),
                            uid: Some(5),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        buff_id: Some(4150001),
                        uid: Some(6),
                        layer: Some(14),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let condition = ParsedCondition {
        opcode: 706203,
        type_name: "PerBuffLayerCountWithLimit".into(),
        kind: ParsedConditionKind::PerBuffStatusLayerCount {
            status_ids: vec![6],
            divisor: 1,
            max_count: 10,
        },
        raw_args: vec!["6".into(), "1".into(), "10".into()],
    };

    assert_eq!(
        conditions_fire_count(
            std::slice::from_ref(&condition),
            10,
            &[-1],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        9
    );
    assert_eq!(
        conditions_fire_count(
            std::slice::from_ref(&condition),
            10,
            &[-2],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        10
    );
    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[-3],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        0
    );
}

#[test]
fn have_trigger_buff_matches_only_other_unit_additions_in_current_scope() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3111),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let condition = ParsedCondition {
        opcode: 7042032,
        type_name: "HaveTriggerBuff".into(),
        kind: ParsedConditionKind::HaveTriggerBuff(31110141),
        raw_args: vec!["31110141".into()],
    };

    assert_eq!(
        conditions_fire_count(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        0
    );

    managers.buff.record_triggered_buff_addition(10, 31110141);
    assert_eq!(
        conditions_fire_count(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        0
    );

    managers.buff.record_triggered_buff_addition(-1, 31110141);
    assert_eq!(
        conditions_fire_count(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        1
    );

    managers.buff.clear_triggered_buff_additions();
    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        0
    );
}

#[test]
fn have_trigger_buff_clears_on_reaction_round_and_subsequent_active_skill() {
    use crate::engine::{
        manager::buff::{BuffCommand, BuffGrant},
        runtime::{
            determinism::RoundDeterminism,
            drain::{BattleAccess, run_action},
        },
        skill::{
            action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
            effect::SkillEffectCatalog,
            rule::{CommandOrigin, DefinitionKey, RuleDomain},
        },
    };

    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3111),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let condition = ParsedCondition {
        opcode: 704100,
        type_name: "HaveTriggerBuff".into(),
        kind: ParsedConditionKind::HaveTriggerBuff(31110141),
        raw_args: vec!["31110141".into()],
    };
    let grant_spotlight = || {
        BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: -1,
            buff_id: 31110141,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };

    managers.execute_buff(grant_spotlight()).unwrap();
    assert_eq!(
        conditions_fire_count(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        1
    );

    managers.begin_reaction_round();
    assert_eq!(
        conditions_fire_count(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        0
    );

    managers.execute_buff(grant_spotlight()).unwrap();
    assert_eq!(
        conditions_fire_count(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        1
    );

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31110121], []);
    let mut determinism = RoundDeterminism::default();
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31110121,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    invocation.mode = SkillExecutionMode::Active;
    run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();
    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        0
    );
}

#[test]
fn visible_status_thresholds_evaluate_targets_without_team_aggregation() {
    init_config();
    let buffs = |ids: &[i32], uid_offset| {
        ids.iter()
            .enumerate()
            .map(|(index, buff_id)| BuffInfo {
                buff_id: Some(*buff_id),
                uid: Some(index as i64 + uid_offset),
                from_uid: Some(10),
                ..Default::default()
            })
            .collect()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: buffs(
                        &[
                            31450171, 31450141, 31450143, 30250001, 31440116, 31450111, 31450132,
                        ],
                        1,
                    ),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    buffs: buffs(
                        &[
                            31450171, 30250001, 31440116, 31450111, 31450132, 31440113, 30250003,
                        ],
                        20,
                    ),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);

    assert_eq!(managers.buff.visible_buff_status_type_count(10, &[1, 5]), 5);
    assert_eq!(managers.buff.visible_buff_status_type_count(11, &[1, 5]), 7);
    assert!(conditions_match(
        &[exact_condition(43203, "HasTypeBuffLessThan", &["7", "1,5"],)],
        10,
        &[11],
        Some(&managers),
        &TargetPool::from_fight(&fight),
        TargetContext::default(),
    ));
    assert!(!conditions_match(
        &[exact_condition(43203, "HasTypeBuffLessThan", &["6", "1,5"],)],
        10,
        &[11],
        Some(&managers),
        &TargetPool::from_fight(&fight),
        TargetContext::default(),
    ));
    assert!(conditions_match(
        &[exact_condition(43203, "HasTypeBuffLessThan", &["6", "1,5"],)],
        10,
        &[10, 11],
        Some(&managers),
        &TargetPool::from_fight(&fight),
        TargetContext::default(),
    ));
    assert!(!conditions_match(
        &[exact_condition(
            42203,
            "HasTypeBuffMoreThan",
            &["10", "1,5"],
        )],
        10,
        &[10, 11],
        Some(&managers),
        &TargetPool::from_fight(&fight),
        TargetContext::default(),
    ));
}

#[test]
fn bullet_count_repeats_per_distinct_effective_type() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![
                    BuffInfo {
                        buff_id: Some(722501),
                        uid: Some(1),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(722502),
                        uid: Some(2),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(31020111),
                        uid: Some(3),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(31020112),
                        uid: Some(4),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(31020113),
                        uid: Some(5),
                        count: Some(0),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(400901),
                        uid: Some(6),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let repeats = |divisor, max_count| {
        conditions_fire_count(
            &[ParsedCondition {
                opcode: 651203,
                type_name: "PerBullet".into(),
                kind: ParsedConditionKind::PerBullet { divisor, max_count },
                raw_args: vec![divisor.to_string(), max_count.to_string()],
            }],
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        )
    };

    assert_eq!(repeats(1, 8), 3);
    assert_eq!(repeats(2, 8), 1);
    assert_eq!(repeats(4, 8), 0);
    assert_eq!(repeats(1, 2), 2);
}

#[test]
fn buff_group_count_repeats_once_per_layer_across_targets() {
    init_config();
    let poison = |uid, amount| BuffInfo {
        uid: Some(uid),
        buff_id: Some(30560101),
        from_uid: Some(10),
        count: Some(amount),
        layer: Some(amount),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    buffs: vec![poison(1, 2)],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    buffs: vec![poison(2, 1)],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let condition = ParsedCondition {
        opcode: 669203,
        type_name: "PerBuffGroupCount".into(),
        kind: ParsedConditionKind::PerBuffGroupCount { group_id: 7 },
        raw_args: vec!["7".into()],
    };

    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[-1, -2],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        ),
        3
    );
}

#[test]
fn accumulated_team_buff_count_preserves_all_crossed_thresholds() {
    init_config();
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
    let mut managers = BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, 90071, 30);
    let condition = ParsedCondition {
        opcode: 583004,
        type_name: "AccTeamAddBuffCountByBuffId".into(),
        kind: ParsedConditionKind::AccBuffAddedCount {
            buff_ids: vec![90071],
            threshold: 8,
            scope: BuffAddedScope::Team,
        },
        raw_args: vec!["90071".into(), "8".into()],
    };

    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext {
                added_buff_id: 90071,
                added_buff_amount: 30,
                added_buff_target_uid: 10,
                ..Default::default()
            },
        ),
        3
    );
}

#[test]
fn accumulated_owner_buff_type_count_crosses_the_configured_threshold() {
    init_config();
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
    let mut managers = BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31402004, 8);
    let condition = exact_condition(
        730212,
        "AccAddBuffCountByBuffTypeIdAllEffect",
        &["31400004", "8"],
    );

    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext {
                added_buff_id: 31402004,
                added_buff_type_id: 31400004,
                added_buff_amount: 8,
                added_buff_target_uid: 10,
                ..Default::default()
            },
        ),
        1
    );
}

#[test]
fn owner_buff_type_threshold_keeps_spent_layers_across_rounds() {
    init_config();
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
    let mut managers = BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31350131, 10);
    managers
        .buff
        .consume_by_type_or_id(10, 31350131, 10)
        .unwrap();
    managers.begin_round();
    let gain = managers
        .buff
        .add(&managers.hp, 10, 10, 31350131, 5)
        .unwrap();
    let condition = exact_condition(
        730004,
        "AccAddBuffCountByBuffTypeIdAllEffect",
        &["31350131", "15"],
    );

    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext {
                added_buff_id: 31350131,
                added_buff_type_id: 31350131,
                added_buff_amount: 5,
                added_buff_type_total: gain.added_totals.map(|totals| totals.owner_type_total),
                added_buff_target_uid: 10,
                ..Default::default()
            },
        ),
        1
    );
}

#[test]
fn round_power_conditions_preserve_consumed_and_overflow_counts() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                power_infos: vec![PowerInfo {
                    power_id: Some(1),
                    num: Some(4),
                    max: Some(5),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.eureka.add(10, 10, 1, -3, 0);
    managers.eureka.add(10, 10, 1, 8, 0);
    let condition = |kind| ParsedCondition {
        opcode: 0,
        type_name: String::new(),
        kind,
        raw_args: Vec::new(),
    };

    for (kind, expected) in [
        (
            ParsedConditionKind::PowerConsumed {
                power_id: 1,
                max_count: 99,
            },
            3,
        ),
        (
            ParsedConditionKind::PowerOverflow {
                power_id: 1,
                max_count: 2,
            },
            2,
        ),
    ] {
        assert_eq!(
            conditions_fire_count(
                &[condition(kind)],
                10,
                &[10],
                Some(&managers),
                &TargetPool::from_fight(&fight),
                TargetContext::default(),
            ),
            expected
        );
    }
}

#[test]
fn power_ratio_reads_current_and_max_resource_values() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                power_infos: vec![PowerInfo {
                    power_id: Some(9),
                    num: Some(10),
                    max: Some(10),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let condition = exact_condition(749301, "PowerRatio", &["9", "1", "1000"]);
    let matches = |managers: &BattleManagers| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(managers),
            &pool,
            TargetContext::default(),
        )
    };

    assert!(matches(&managers));
    managers.eureka.add(10, 10, 9, -1, 0);
    assert!(!matches(&managers));
}

#[test]
fn bound_pair_threshold_does_not_sum_layers_across_entities() {
    init_config();
    let matches = |layer| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: [10, 11]
                    .into_iter()
                    .map(|uid| FightEntityInfo {
                        uid: Some(uid),
                        current_hp: Some(1),
                        buffs: vec![BuffInfo {
                            buff_id: Some(31000303),
                            uid: Some(uid),
                            duration: Some(1),
                            layer: Some(layer),
                            ..Default::default()
                        }],
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        conditions_match(
            &[exact_condition(
                535212,
                "TypeIdBuffCountMoreThan",
                &["31000303", "8"],
            )],
            10,
            &[10, 11],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        )
    };

    assert!(!matches(4));
    assert!(matches(8));
}

#[test]
fn poison_group_presence_is_evaluated_per_target() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        buff_id: Some(31040005),
                        uid: Some(400001),
                        duration: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let has = ParsedCondition {
        opcode: 77208,
        type_name: "HasBuffGroup".into(),
        kind: ParsedConditionKind::BuffGroup(vec![7]),
        raw_args: vec!["7".into()],
    };
    let absent = ParsedCondition {
        opcode: 78208,
        type_name: "NoBuffGroup".into(),
        kind: ParsedConditionKind::NoBuffGroup(vec![7]),
        raw_args: vec!["7".into()],
    };

    assert!(conditions_match(
        std::slice::from_ref(&has),
        10,
        &[-1],
        Some(&managers),
        &pool,
        TargetContext::default(),
    ));
    assert!(conditions_match(
        std::slice::from_ref(&absent),
        10,
        &[-2],
        Some(&managers),
        &pool,
        TargetContext::default(),
    ));
    assert!(!conditions_match(
        &[absent],
        10,
        &[-1],
        Some(&managers),
        &pool,
        TargetContext::default(),
    ));
}

#[test]
fn has_buff_checks_primary_status_instead_of_the_include_policy() {
    init_config();
    let buff = |uid, buff_id| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(10),
        duration: Some(2),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(crate::engine::fight::versions::FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![buff(1, 120380010)],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    buffs: vec![buff(2, 120380010), buff(3, 3120001)],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let negative = exact_condition(18201, "HasBuff", &["6"]);
    let matches = |uid| {
        condition_matches(
            &negative,
            -1,
            &[uid],
            Some(&managers),
            &pool,
            TargetContext::default(),
        )
    };

    assert!(!matches(10));
    assert!(matches(11));
}
