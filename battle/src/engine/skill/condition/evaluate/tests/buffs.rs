use super::*;

#[test]
fn round_start_card_buff_gate_matches_an_active_type_variant_only() {
    init_config();
    let matches = |duration| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1),
                    buffs: vec![BuffInfo {
                        buff_id: Some(30870331),
                        duration: Some(duration),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let condition = ParsedCondition {
            opcode: 19106,
            type_name: "HasBuffId".into(),
            kind: ParsedConditionKind::BuffId {
                mode: BuffConditionMode::Present,
                buff_ids: vec![30870131],
            },
            raw_args: vec!["30870131".into()],
        };

        conditions_match(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        )
    };

    assert!(matches(1));
    assert!(!matches(0));
}

#[test]
fn exact_buff_id_condition_does_not_match_a_buff_type() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                buffs: vec![BuffInfo {
                    buff_id: Some(26030),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let condition = ParsedCondition {
        opcode: 19205,
        type_name: "HasBuffId".into(),
        kind: ParsedConditionKind::BuffId {
            mode: BuffConditionMode::ExactPresent,
            buff_ids: vec![5022],
        },
        raw_args: vec!["5022".into()],
    };

    assert!(managers.buff.has_active_buff_id_or_type(10, 5022));
    assert!(!conditions_match(
        &[condition],
        10,
        &[10],
        Some(&managers),
        &TargetPool::from_fight(&fight),
        TargetContext::default(),
    ));
}

#[test]
fn repeated_absence_conditions_require_every_buff_to_be_absent() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                buffs: vec![BuffInfo {
                    buff_id: Some(530000111),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let conditions = [530000111, 530000112].map(|buff_id| ParsedCondition {
        opcode: 57104,
        type_name: String::new(),
        kind: ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![buff_id],
        },

        raw_args: vec![buff_id.to_string()],
    });

    assert!(!conditions_match(
        &conditions,
        -1,
        &[-1],
        Some(&managers),
        &TargetPool::from_fight(&fight),
        TargetContext::default(),
    ));

    let managers = BattleManagers::seeded(&Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    assert!(conditions_match(
        &conditions,
        -1,
        &[-1],
        Some(&managers),
        &TargetPool::from_fight(&fight),
        TargetContext::default(),
    ));
}

#[test]
fn ally_action_buff_absence_reads_each_configured_holder() {
    init_config();
    let entity = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, Vec::new()),
                entity(
                    11,
                    vec![BuffInfo {
                        buff_id: Some(12520201),
                        ..Default::default()
                    }],
                ),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let condition = exact_condition(57212, "NoBuffId", &["12520201"]);
    let matches = |targets| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            targets,
            Some(&managers),
            &pool,
            TargetContext::default(),
        )
    };
    assert!(matches(&[10]));
    assert!(!matches(&[10, 11]));
}

#[test]
fn round_end_status_check_ignores_storage_categories() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: [(-1, 30081), (-2, 601001), (-3, 300403), (-4, 4031)]
                .map(|(uid, buff_id)| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    shield_value: (buff_id == 601001).then_some(100),
                    buffs: vec![BuffInfo {
                        buff_id: Some(buff_id),
                        uid: Some(-uid),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let matches = |raw, targets: &[i64]| {
        let conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), raw);
        conditions_match(
            &conditions,
            -1,
            targets,
            Some(&managers),
            &pool,
            TargetContext::default(),
        )
    };

    assert!(!matches("18304#3,7", &[-1]));
    assert!(matches("18304#3,7", &[-1, -2]));
    assert!(!matches("18304#4", &[-3]));
    assert!(matches("18304#4", &[-3, -4]));
}

#[test]
fn status_absence_rejects_any_matching_category() {
    init_config();
    let matches = |statuses, buffs| {
        let fight = Fight {
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(1),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let condition = ParsedCondition {
            opcode: 56208,
            type_name: "NoBuff".into(),
            kind: ParsedConditionKind::PrimaryStatusAbsent(statuses),
            raw_args: Vec::new(),
        };
        conditions_match(
            std::slice::from_ref(&condition),
            -1,
            &[-1],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        )
    };

    let debuffs = vec![
        crate::engine::manager::buff::BuffStatus::StatsDown,
        crate::engine::manager::buff::BuffStatus::Control,
        crate::engine::manager::buff::BuffStatus::NegativeStatus,
    ];
    assert!(matches(debuffs.clone(), Vec::new()));
    assert!(matches(
        debuffs.clone(),
        vec![BuffInfo {
            buff_id: Some(31340007),
            uid: Some(1),
            ..Default::default()
        }]
    ));
    assert!(!matches(
        debuffs,
        vec![BuffInfo {
            buff_id: Some(4031),
            uid: Some(1),
            ..Default::default()
        }]
    ));
    assert!(!matches(
        vec![crate::engine::manager::buff::BuffStatus::Shield],
        vec![BuffInfo {
            buff_id: Some(2130047),
            uid: Some(1),
            ..Default::default()
        }]
    ));
}

#[test]
fn status_category_absent_checks_exact_status_id_only() {
    init_config();
    let matches = |status_ids, buffs| {
        let fight = Fight {
            version: Some(7),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-5),
                    current_hp: Some(100),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let condition = ParsedCondition {
            opcode: 56102,
            type_name: "NoBuff".into(),
            kind: ParsedConditionKind::StatusCategoryAbsent(status_ids),
            raw_args: Vec::new(),
        };
        conditions_match(
            std::slice::from_ref(&condition),
            -5,
            &[-5],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        )
    };

    // Standard primary statuses (4 = Control, 7 = Shield) still block when held.
    assert!(!matches(
        vec![4],
        vec![BuffInfo {
            buff_id: Some(4021),
            uid: Some(1),
            ..Default::default()
        }]
    ));
    assert!(!matches(
        vec![7],
        vec![BuffInfo {
            buff_id: Some(2130047),
            uid: Some(1),
            ..Default::default()
        }]
    ));
    // includeTypes="7" (separate-copy policy on 117371081) must not match Shield status 7.
    assert!(matches(
        vec![7],
        vec![BuffInfo {
            buff_id: Some(117371081),
            uid: Some(1),
            duration: Some(2),
            ..Default::default()
        }]
    ));
    // Non-standard status category IDs (e.g. 117371041/117371042) must not match buff_id
    // or collapse via BuffStatus::Unknown against unmapped numeric status categories (type=10).
    let unmapped_and_channel = vec![
        BuffInfo {
            buff_id: Some(117371041),
            uid: Some(1),
            ..Default::default()
        },
        BuffInfo {
            buff_id: Some(4150055),
            uid: Some(2),
            ..Default::default()
        },
    ];
    assert!(matches(vec![117371041], unmapped_and_channel.clone()));
    assert!(!matches(vec![10], unmapped_and_channel));
}

#[test]
fn attack_shield_check_uses_primary_status() {
    init_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: [(10, 12590011), (11, 601001)]
                .into_iter()
                .map(|(uid, buff_id)| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        buff_id: Some(buff_id),
                        uid: Some(uid + 100),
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
    let pool = TargetPool::from_fight(&fight);
    let raw_args = vec!["7".to_owned()];
    let condition = ParsedCondition {
        opcode: 18203,
        type_name: "HasBuff".into(),
        kind: crate::engine::skill::condition::registry::parse(18203, "HasBuff", &raw_args)
            .unwrap(),
        raw_args,
    };
    for (uid, expected) in [(10, false), (11, true)] {
        assert_eq!(
            conditions_match(
                std::slice::from_ref(&condition),
                1,
                &[uid],
                Some(&managers),
                &pool,
                TargetContext::default(),
            ),
            expected
        );
    }
}

#[test]
fn master_halo_requires_an_owned_master_instance() {
    init_config();
    let fight_with = |buffs| Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                passive_skill: vec![30860161],
                buffs,
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let condition = ParsedCondition {
        opcode: 701212,
        type_name: "HasMasterHalo".into(),
        kind: ParsedConditionKind::MasterHalo,
        raw_args: Vec::new(),
    };
    let matches = |fight: &Fight| {
        let managers = BattleManagers::seeded(fight);
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(&managers),
            &TargetPool::from_fight(fight),
            TargetContext::default(),
        )
    };

    assert!(!matches(&fight_with(Vec::new())));
    assert!(!matches(&fight_with(vec![BuffInfo {
        buff_id: Some(31450141),
        ..Default::default()
    }])));
    assert!(matches(&fight_with(vec![BuffInfo {
        buff_id: Some(31340005),
        ..Default::default()
    }])));
    assert!(matches(&fight_with(vec![BuffInfo {
        buff_id: Some(30860153),
        ..Default::default()
    }])));
    assert!(matches(&fight_with(vec![BuffInfo {
        buff_id: Some(31050141),
        ..Default::default()
    }])));
    assert!(!matches(&fight_with(vec![BuffInfo {
        buff_id: Some(31340006),
        ..Default::default()
    }])));
    assert!(!matches(&fight_with(vec![BuffInfo {
        buff_id: Some(31560152),
        r#type: Some(2),
        ..Default::default()
    }])));
    assert!(matches(&fight_with(vec![BuffInfo {
        buff_id: Some(31560152),
        r#type: Some(1),
        ..Default::default()
    }])));
}

#[test]
fn final_settlement_buff_threshold_reads_accumulated_layers() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let condition = exact_condition(581307, "AccAddBuffCountByBuffId", &["118353082", "5"]);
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

    for _ in 0..4 {
        managers.buff.add(&managers.hp, 10, 10, 118353082, 1);
    }
    assert!(!matches(&managers));
    managers.buff.add(&managers.hp, 10, 10, 118353082, 1);
    assert!(matches(&managers));
}

#[test]
fn player_buff_condition_reads_only_side_state() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let condition = exact_condition(750101, "PlayerHasBuff", &["2", "0", "109320002"]);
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
    managers.buff.add(&managers.hp, 10, -1, 109320002, 1);
    assert!(matches(&managers));

    let mut side_managers = BattleManagers::seeded(&fight);
    side_managers
        .buff
        .add(
            &side_managers.hp,
            10,
            crate::engine::fight::rules::ATTACKER_SIDE_UID,
            109320002,
            1,
        )
        .unwrap();
    assert!(!matches(&side_managers));
}

#[test]
fn career_check_parameter_selects_share_or_not_share() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    career: Some(1),
                    current_hp: Some(1),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    career: Some(1),
                    current_hp: Some(1),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let condition = |param| ParsedCondition {
        opcode: 508104,
        type_name: String::new(),
        kind: ParsedConditionKind::TargetSharesCasterCareer { param },
        raw_args: vec![param.to_string()],
    };

    assert!(conditions_match(
        &[condition(0)],
        10,
        &[11],
        None,
        &pool,
        TargetContext::default(),
    ));
    assert!(!conditions_match(
        &[condition(1)],
        10,
        &[11],
        None,
        &pool,
        TargetContext::default(),
    ));
}

#[test]
fn buff_id_add_matches_the_buff_or_its_type_added_to_the_condition_target() {
    let condition = ParsedCondition {
        opcode: 10,
        type_name: "BuffIdAdd".into(),
        kind: ParsedConditionKind::BuffAdded(vec![229502]),
        raw_args: vec!["229502".into()],
    };
    let added_to = |target_uid, buff_id, type_id| {
        condition_matches(
            &condition,
            10,
            &[10],
            None,
            &TargetPool::default(),
            TargetContext {
                added_buff_id: buff_id,
                added_buff_type_id: type_id,
                added_buff_amount: 1,
                added_buff_target_uid: target_uid,
                ..Default::default()
            },
        )
    };

    // Master Assassin 2295023 is of type 229502; an ally's copy of the same type is not ours.
    assert!(added_to(10, 2295023, 229502));
    assert!(added_to(10, 229502, 0));
    assert!(!added_to(10, 2295013, 229501));
    assert!(!added_to(11, 2295033, 229502));
}
