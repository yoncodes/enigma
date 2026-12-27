use super::*;

#[test]
fn use_ex_skill_checks_the_active_skill_payload() {
    init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3134),
                    ex_skill: Some(31345131),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3145),
                    ex_skill: Some(0),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let condition = ParsedCondition {
        opcode: 25210,
        type_name: String::new(),
        kind: ParsedConditionKind::AfterUltimate,
        raw_args: Vec::new(),
    };
    let matches = |active_skill_id| {
        condition_matches(
            &condition,
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext {
                active_skill_id,
                ..Default::default()
            },
        )
    };

    assert!(matches(31345131));
    assert!(matches(31340131));
    assert!(!matches(31345111));
    assert!(condition_matches(
        &condition,
        10,
        &[10],
        Some(&managers),
        &pool,
        TargetContext {
            active_skill_source_uid: 11,
            active_skill_id: 31450131,
            ..Default::default()
        },
    ));

    let slot_condition = ParsedCondition {
        opcode: 25203,
        type_name: "UseExSkill".into(),
        kind: ParsedConditionKind::UseExSkill { slot: 3 },
        raw_args: vec!["3".into()],
    };
    let matches_slot = |active_skill_slot| {
        condition_matches(
            &slot_condition,
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext {
                active_skill_id: 31345131,
                active_skill_slot,
                ..Default::default()
            },
        )
    };

    assert!(matches_slot(3));
    assert!(!matches_slot(2));
}

#[test]
fn ultimate_triggers_recognize_active_configured_assist_ultimates() {
    use crate::engine::skill::action::SkillExecutionMode;
    use sonettobuf::{AssistBossInfo, AssistBossSkillInfo};

    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            assist_boss: Some(FightEntityInfo {
                uid: Some(-2),
                model_id: Some(3),
                ex_skill: Some(0),
                ..Default::default()
            }),
            assist_boss_info: Some(AssistBossInfo {
                skills: [12310012, 12310016]
                    .into_iter()
                    .map(|id| AssistBossSkillInfo {
                        skill_id: Some(id),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    for (uid, id, mode, expected) in [
        (-2, 12310012, SkillExecutionMode::Active, true),
        (-2, 12310012, SkillExecutionMode::Nested, false),
        (-2, 12310016, SkillExecutionMode::Active, false),
        (10, 12310012, SkillExecutionMode::Active, false),
    ] {
        for opcode in [25201, 25203, 25210] {
            let condition = exact_condition(opcode, "UseExSkill", &[]);
            assert_eq!(
                condition_matches(
                    &condition,
                    -2,
                    &[-2],
                    Some(&managers),
                    &pool,
                    TargetContext {
                        active_skill_id: id,
                        active_skill_source_uid: uid,
                        active_skill_mode: mode,
                        ..Default::default()
                    },
                ),
                expected,
                "condition {opcode}, assist skill {id} in {mode:?}"
            );
        }
    }
}

#[test]
fn negated_use_ex_skill_matches_basic_incantations_only() {
    init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3134),
                ex_skill: Some(31345131),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let condition = ParsedCondition {
        opcode: 25208,
        type_name: "UseExSkill".into(),
        kind: ParsedConditionKind::Not(Box::new(ParsedConditionKind::UseExSkill { slot: 0 })),
        raw_args: Vec::new(),
    };
    let matches = |active_skill_id| {
        condition_matches(
            &condition,
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext {
                active_skill_id,
                ..Default::default()
            },
        )
    };

    assert!(matches(31345111));
    assert!(!matches(31345131));
}

#[test]
fn use_ex_skill_does_not_treat_an_enhanced_basic_skill_as_an_ultimate() {
    init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3086),
                ex_skill: Some(30865234),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let condition = ParsedCondition {
        opcode: 25210,
        type_name: "UseExSkill".into(),
        kind: ParsedConditionKind::AfterUltimate,
        raw_args: Vec::new(),
    };
    let matches = |active_skill_id| {
        condition_matches(
            &condition,
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext {
                active_skill_id,
                ..Default::default()
            },
        )
    };

    assert!(matches(30865234));
    assert!(!matches(30865117));
}

#[test]
fn after_ultimate_matches_is_big_skill_incantations() {
    init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3116),
                ex_skill: Some(31160131),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let condition = ParsedCondition {
        opcode: 25210,
        type_name: "UseExSkill".into(),
        kind: ParsedConditionKind::AfterUltimate,
        raw_args: Vec::new(),
    };
    let matches = |active_skill_id| {
        condition_matches(
            &condition,
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext {
                active_skill_id,
                ..Default::default()
            },
        )
    };

    assert!(matches(31160102));
    assert!(matches(31160131));
    assert!(!matches(31160111));
}

#[test]
fn teammate_ex_skill_requires_the_other_ally_as_runtime_source() {
    init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    ex_skill: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    ex_skill: Some(200),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let condition = ParsedCondition {
        opcode: 720212,
        type_name: "TeammateUseExSkill".into(),
        kind: ParsedConditionKind::TeammateUseExSkill,
        raw_args: Vec::new(),
    };
    let matches = |active_skill_source_uid, active_skill_id| {
        condition_matches(
            &condition,
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext {
                active_skill_source_uid,
                active_skill_id,
                ..Default::default()
            },
        )
    };

    assert!(matches(11, 200));
    assert!(!matches(10, 100));
    assert!(!matches(11, 100));
}

#[test]
fn teammate_ex_skill_recognizes_active_v7_assist_ultimates_on_its_side() {
    use crate::engine::skill::action::SkillExecutionMode::{Active, Nested};

    init_config();
    let condition = exact_condition(720212, "TeammateUseExSkill", &[]);
    let assist = |uid| FightEntityInfo {
        uid: Some(uid),
        ex_skill: Some(0),
        ..Default::default()
    };
    for version in [6, 7] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    ..Default::default()
                }],
                assist_boss: Some(assist(-2)),
                ..Default::default()
            }),
            defender: Some(FightTeam {
                assist_boss: Some(assist(-3)),
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        for (owner, caster, skill, mode, expected) in [
            (10, -2, 1251001, Active, version == 7),
            (10, -2, 12510011, Active, version == 7),
            (10, -2, 12510031, Active, false),
            (10, -2, 1251001, Nested, false),
            (10, -3, 1251001, Active, false),
            (10, 0, 1251001, Active, false),
            (-2, -2, 1251001, Active, false),
        ] {
            assert_eq!(
                condition_matches(
                    &condition,
                    owner,
                    &[owner],
                    Some(&managers),
                    &pool,
                    TargetContext {
                        active_skill_source_uid: caster,
                        active_skill_id: skill,
                        active_skill_mode: mode,
                        ..Default::default()
                    },
                ),
                expected,
                "V{version}, owner {owner}, caster {caster}, skill {skill}, {mode:?}",
            );
        }
    }
}

#[test]
fn action_ultimate_recognizes_active_v7_assist_ultimates() {
    use crate::engine::skill::action::SkillExecutionMode::{Active, Device, DeviceCard};

    init_config();
    let condition = exact_condition(25212, "UseExSkill", &[]);
    for version in [6, 7] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    ex_skill: Some(100),
                    ..Default::default()
                }],
                assist_boss: Some(FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(5),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let matches = |active_skill_source_uid, active_skill_id, active_skill_mode| {
            condition_matches(
                &condition,
                -2,
                &[10],
                Some(&managers),
                &pool,
                TargetContext {
                    active_skill_source_uid,
                    active_skill_id,
                    active_skill_mode,
                    ..Default::default()
                },
            )
        };
        assert!(matches(10, 100, Active));
        assert_eq!(matches(-2, 1251001, Active), version == 7);
        assert_eq!(matches(-2, 12510011, Active), version == 7);
        assert!(!matches(-2, 12510031, Active));
        assert!(!matches(-2, 1251001, Device));
        assert!(!matches(-2, 1251001, DeviceCard));
    }
}

#[test]
fn effect_entity_supplies_the_selected_actor_gate_for_ally_ultimates() {
    init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    ex_skill: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    ex_skill: Some(200),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let ultimate = exact_condition(25212, "UseExSkill", &[]);
    let effect_entity = exact_condition(737212, "IsEffectEntity", &[]);
    let matches = |conditions: &[ParsedCondition], condition_targets: &[i64]| {
        conditions_match(
            conditions,
            10,
            condition_targets,
            Some(&managers),
            &pool,
            TargetContext {
                active_skill_source_uid: 11,
                active_skill_id: 200,
                ..Default::default()
            },
        )
    };

    assert!(matches(std::slice::from_ref(&ultimate), &[10]));
    let conditions = [ultimate, effect_entity];
    assert!(matches(&conditions, &[11]));
    assert!(!matches(&conditions, &[10]));
}

#[test]
fn effect_entity_requires_the_selected_runtime_actor() {
    let condition = ParsedCondition {
        opcode: 737212,
        type_name: "IsEffectEntity".into(),
        kind: ParsedConditionKind::ActiveSkillSourceIsTarget,
        raw_args: Vec::new(),
    };
    let matches = |condition_targets: &[i64], active_skill_source_uid| {
        condition_matches(
            &condition,
            10,
            condition_targets,
            None,
            &TargetPool::default(),
            TargetContext {
                active_skill_source_uid,
                ..Default::default()
            },
        )
    };

    assert!(matches(&[11], 11));
    assert!(!matches(&[11], 10));
    assert!(!matches(&[11], 0));
}

#[test]
fn ally_action_targets_excluding_the_observer_scope_the_action_actor() {
    init_config();
    let condition = ParsedCondition {
        opcode: 212,
        type_name: "None".into(),
        kind: ParsedConditionKind::None(
            crate::engine::skill::condition::none::NoneMode::AllyAction,
        ),
        raw_args: Vec::new(),
    };
    let condition = satisfied_condition(&condition, DefinitionKey::new(212, "None"));
    let matches = |condition_targets: &[i64], active_skill_source_uid| {
        condition_matches(
            &condition,
            10,
            condition_targets,
            None,
            &TargetPool::default(),
            TargetContext {
                active_skill_source_uid,
                ..Default::default()
            },
        )
    };

    assert!(!matches(&[11], 10));
    assert!(matches(&[11], 11));
    assert!(matches(&[10], 11));
}

#[test]
fn ally_ultimate_and_summon_selectors_use_runtime_owners() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3074),
                    skill_group1: vec![30740121],
                    ex_skill: Some(30740141),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    ex_skill: Some(999),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.summon.add(10, 10, 150011, 1, 1);
    managers.summon.add(10, 10, 150021, 1, 1);
    let matches = |condition: ParsedCondition,
                   condition_targets: &[i64],
                   active_skill_source_uid,
                   active_skill_id| {
        condition_matches(
            &condition,
            10,
            condition_targets,
            Some(&managers),
            &pool,
            TargetContext {
                active_skill_source_uid,
                active_skill_id,
                active_skill_rank: 1,
                ..Default::default()
            },
        )
    };

    assert!(matches(
        exact_condition(25212, "UseExSkill", &[]),
        &[10],
        11,
        999
    ));
    assert!(matches(
        exact_condition(66203, "UseSpecificSkill", &["1", "0"]),
        &[10],
        10,
        30740121
    ));
    assert!(matches(
        exact_condition(66210, "UseSpecificSkill", &["4"]),
        &[10],
        10,
        30740121
    ));
    assert!(matches(
        exact_condition(66203, "UseSpecificSkill", &["3", "0"]),
        &[10],
        10,
        30740141
    ));
    assert!(matches(
        exact_condition(66203, "UseSpecificSkill", &["5", "1"]),
        &[10],
        10,
        30740121
    ));
    assert!(matches(
        exact_condition(524302, "GroupSummonedNumEqual", &["3074", "0", "2"]),
        &[10],
        10,
        0
    ));
}

#[test]
fn use_specific_skill_group_5_rank_3_matches_judged_rank_3_ultimate() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ex_skill: Some(31040131),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let rank_3 = exact_condition(66203, "UseSpecificSkill", &["5", "3"]);

    assert!(!condition_matches(
        &rank_3,
        10,
        &[10],
        None,
        &pool,
        TargetContext {
            active_skill_id: 31040131,
            active_skill_rank: 0,
            judged_skill_rank: None,
            ..Default::default()
        },
    ));
    assert!(condition_matches(
        &rank_3,
        10,
        &[10],
        None,
        &pool,
        TargetContext {
            active_skill_id: 31040131,
            active_skill_rank: 0,
            judged_skill_rank: Some(3),
            ..Default::default()
        },
    ));
}

#[test]
fn use_specific_skill_group_5_matches_ranked_skill3_incantations() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3116),
                current_hp: Some(10_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                skill_group1: vec![31160111, 31160112, 31160113],
                skill_group2: vec![31160121, 31160122, 31160123],
                ex_skill: Some(31160131),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let group_5_rank_2 = exact_condition(66203, "UseSpecificSkill", &["5", "2"]);
    let group_1_rank_2 = exact_condition(66203, "UseSpecificSkill", &["1", "2"]);

    assert!(condition_matches(
        &group_5_rank_2,
        10,
        &[10],
        None,
        &pool,
        TargetContext {
            active_skill_id: 31160102,
            active_skill_rank: 2,
            ..Default::default()
        },
    ));
    assert!(!condition_matches(
        &group_5_rank_2,
        10,
        &[10],
        None,
        &pool,
        TargetContext {
            active_skill_id: 31160101,
            active_skill_rank: 1,
            ..Default::default()
        },
    ));
    assert!(!condition_matches(
        &group_5_rank_2,
        10,
        &[10],
        None,
        &pool,
        TargetContext {
            active_skill_id: 31160131,
            active_skill_rank: 0,
            ..Default::default()
        },
    ));
    assert!(!condition_matches(
        &group_1_rank_2,
        10,
        &[10],
        None,
        &pool,
        TargetContext {
            active_skill_id: 31160102,
            active_skill_rank: 2,
            ..Default::default()
        },
    ));
}

#[test]
fn divination_attack_type_rejects_nonattacking_mass_actions() {
    init_config();
    let condition = exact_condition(500212, "SkillType", &["2"]);
    for (kind, is_attack, expected) in [(1, true, false), (2, false, false), (2, true, true)] {
        assert_eq!(
            condition_matches(
                &condition,
                10,
                &[11],
                None,
                &TargetPool::default(),
                TargetContext {
                    active_skill_type: kind,
                    damage_target_count_kind: kind,
                    active_skill_is_attack: is_attack,
                    ..Default::default()
                },
            ),
            expected
        );
    }
}

#[test]
fn resonance_energy_active_use_matches_non_ultimate_slots_only() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let condition = exact_condition(502203, "ActiveUseSkill", &["4"]);
    let matches = |active_skill_slot| {
        condition_matches(
            &condition,
            10,
            &[10],
            None,
            &pool,
            TargetContext {
                active_skill_source_uid: 10,
                active_skill_mode: crate::engine::skill::action::SkillExecutionMode::Device,
                active_skill_slot,
                direct_skill_body: true,
                ..Default::default()
            },
        )
    };

    assert!(matches(1));
    assert!(matches(2));
    assert!(!matches(3));
}

#[test]
fn healed_condition_rejects_buff_originated_heals() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let condition = satisfied_condition(
        &exact_condition(591, "None", &[]),
        crate::engine::skill::rule::DefinitionKey::new(591, "None"),
    );
    let matches = |heal_from_buff| {
        condition_matches(
            &condition,
            10,
            &[10],
            None,
            &pool,
            TargetContext {
                heal_from_buff,
                ..Default::default()
            },
        )
    };

    assert!(matches(false));
    assert!(!matches(true));
}
