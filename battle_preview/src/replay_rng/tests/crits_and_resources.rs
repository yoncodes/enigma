use super::*;
use sonettobuf::BuffInfo;

#[test]
fn observed_crits_follow_only_rolled_effects_of_their_own_step_in_order() {
    crate::init_test_config();
    use sonettobuf::{ActEffect, FightHurtInfo, effect_type_enum::EffectType};

    let effect = |effect_type: EffectType, target_id: i64, config_effect: i32| ActEffect {
        effect_type: Some(effect_type as i32),
        target_id: Some(target_id),
        config_effect: Some(config_effect),
        ..Default::default()
    };
    let nested = FightStep {
        act_id: Some(999),
        from_id: Some(30),
        act_effect: vec![
            ActEffect {
                effect_type: Some(EffectType::Buffupdate as i32),
                buff: Some(BuffInfo {
                    buff_id: Some(31090112),
                    from_uid: Some(20),
                    ..Default::default()
                }),
                ..Default::default()
            },
            effect(EffectType::Healcrit, 10, 0),
            effect(EffectType::Healcrit, 11, 0),
        ],
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(31090111),
            from_id: Some(10),
            act_effect: vec![
                // Life loss and plain heals are not crit rolls.
                effect(EffectType::Damage, 10, 30006),
                effect(EffectType::Heal, 10, 0),
                effect(EffectType::Crit, -1, -1),
                effect(EffectType::Additionaldamage, -1, -1),
                ActEffect {
                    fight_step: Some(nested),
                    ..Default::default()
                },
                effect(EffectType::Additionaldamagecrit, -1, -1),
                effect(EffectType::Heal, 10, 20016),
                effect(EffectType::Damage, -2, -1),
                effect(EffectType::Heal, 10, 20001),
                effect(EffectType::Healcrit, 10, 60179),
                effect(EffectType::Buffadd, -2, 0),
                ActEffect {
                    effect_type: Some(EffectType::Eziobigskilldamage as i32),
                    target_id: Some(-1),
                    config_effect: Some(100002),
                    hurt_info: Some(FightHurtInfo {
                        hurt_effect: Some(EffectType::Crit as i32),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ActEffect {
                    effect_type: Some(EffectType::Eziobigskillorigindamage as i32),
                    target_id: Some(-1),
                    config_effect: Some(100003),
                    hurt_info: Some(FightHurtInfo {
                        hurt_effect: Some(EffectType::Damage as i32),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let (hidden, additional, indirect_heals) = crit_choices(config::configs::get(), &round);

    assert_eq!(
        hidden,
        vec![
            ((31090111, 10), true),
            ((31090111, 10), false),
            ((31090111, 10), false),
            ((31090111, 10), true),
            ((31090111, 10), true),
            ((31090111, 10), false)
        ]
    );
    assert_eq!(
        additional,
        vec![((31090111, 10, -1), false), ((31090111, 10, -1), true)]
    );
    assert_eq!(
        indirect_heals,
        vec![
            ((31090111, 10, 10), false),
            ((31090112, 20, 10), true),
            ((31090112, 20, 11), true),
        ]
    );
}

#[test]
fn observed_crits_extract_periodic_poison_and_skill_step_deadly_poison_rolls() {
    crate::init_test_config();
    use sonettobuf::{ActEffect, FightHurtInfo, effect_type_enum::EffectType, fight_step::ActType};

    let round = FightRound {
        fight_step: vec![
            FightStep {
                act_type: Some(ActType::Skill as i32),
                act_id: Some(31040121),
                from_id: Some(10),
                act_effect: vec![
                    ActEffect {
                        effect_type: Some(EffectType::Crit as i32),
                        target_id: Some(-1),
                        config_effect: Some(-1),
                        ..Default::default()
                    },
                    ActEffect {
                        effect_type: Some(EffectType::Deadlypoisonorigincrit as i32),
                        target_id: Some(-1),
                        config_effect: Some(0),
                        buff_act_id: Some(844),
                        hurt_info: Some(FightHurtInfo {
                            from_uid: Some(10),
                            buff_act_id: Some(844),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    ActEffect {
                        effect_type: Some(EffectType::Deadlypoisonorigindamage as i32),
                        target_id: Some(-1),
                        config_effect: Some(0),
                        buff_act_id: Some(844),
                        hurt_info: Some(FightHurtInfo {
                            from_uid: Some(10),
                            buff_act_id: Some(844),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            FightStep {
                act_type: Some(ActType::Effect as i32),
                act_id: Some(30980111),
                from_id: Some(11),
                act_effect: vec![
                    ActEffect {
                        effect_type: Some(EffectType::Origincrit as i32),
                        target_id: Some(-1),
                        config_effect: Some(0),
                        buff_act_id: Some(803),
                        ..Default::default()
                    },
                    ActEffect {
                        effect_type: Some(EffectType::Origindamage as i32),
                        target_id: Some(-1),
                        config_effect: Some(0),
                        buff_act_id: Some(803),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            // Round-end Effect-step 1105 (PowerfulPoison) belongs to hidden_crits like 803.
            FightStep {
                act_type: Some(ActType::Effect as i32),
                act_id: Some(31425003),
                from_id: Some(12),
                act_effect: vec![
                    ActEffect {
                        effect_type: Some(EffectType::Origincrit as i32),
                        target_id: Some(-1),
                        config_effect: Some(0),
                        buff_act_id: Some(1105),
                        ..Default::default()
                    },
                    ActEffect {
                        effect_type: Some(EffectType::Origindamage as i32),
                        target_id: Some(-2),
                        config_effect: Some(0),
                        buff_act_id: Some(1105),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            // Round-end Effect-step 844 belongs to periodic_origin_crit, not hidden_crits.
            FightStep {
                act_type: Some(ActType::Effect as i32),
                act_id: Some(31040001),
                from_id: Some(10),
                act_effect: vec![ActEffect {
                    effect_type: Some(EffectType::Deadlypoisonorigincrit as i32),
                    target_id: Some(-1),
                    config_effect: Some(0),
                    buff_act_id: Some(844),
                    ..Default::default()
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let (hidden, additional, indirect_heals) = crit_choices(config::configs::get(), &round);
    assert_eq!(
        hidden,
        vec![
            ((31040121, 10), true),
            ((844, 10), true),
            ((844, 10), false),
            ((30980111, 11), true),
            ((30980111, 11), false),
            ((31425003, 12), true),
            ((31425003, 12), false),
        ]
    );
    assert!(additional.is_empty());
    assert!(indirect_heals.is_empty());
}

#[test]
fn crystal_reuse_import_preserves_failures_before_a_success() {
    crate::init_test_config();
    let parent = |child: Option<(i32, i64)>| FightStep {
        act_id: Some(31340151),
        from_id: Some(10),
        act_effect: child
            .into_iter()
            .map(|(skill_id, source_uid)| sonettobuf::ActEffect {
                fight_step: Some(FightStep {
                    act_id: Some(skill_id),
                    from_id: Some(source_uid),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![
            parent(Some((31340152, 30))),
            FightStep {
                act_id: Some(31340151),
                from_id: Some(10),
                act_effect: vec![sonettobuf::ActEffect {
                    fight_step: Some(FightStep {
                        act_id: Some(1),
                        from_id: Some(10),
                        act_effect: vec![sonettobuf::ActEffect {
                            fight_step: Some(FightStep {
                                act_id: Some(31340152),
                                from_id: Some(10),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            },
            parent(None),
            parent(Some((31340152, 10))),
        ],
        ..Default::default()
    };

    assert_eq!(
        crystal_reuse_choices(battle::tooling::scan::effect_catalog::global(), &round),
        vec![
            CrystalReuseChoice {
                source_uid: 10,
                skill_id: 31340151,
                result_skill_id: 31340152,
                success: false,
            },
            CrystalReuseChoice {
                source_uid: 10,
                skill_id: 31340151,
                result_skill_id: 31340152,
                success: false,
            },
            CrystalReuseChoice {
                source_uid: 10,
                skill_id: 31340151,
                result_skill_id: 31340152,
                success: false,
            },
            CrystalReuseChoice {
                source_uid: 10,
                skill_id: 31340151,
                result_skill_id: 31340152,
                success: true,
            },
        ]
    );
}

#[test]
fn card_energy_import_keeps_allocations_from_both_step_lists() {
    use sonettobuf::effect_type_enum::EffectType;
    let record = |allocated: Option<i32>, energy| sonettobuf::ActEffect {
        effect_type: Some(EffectType::Allocatecardenergy as i32),
        effect_num1: allocated,
        card_info_list: vec![CardInfo {
            uid: Some(1),
            skill_id: Some(10),
            energy: Some(energy),
            ..Default::default()
        }],
        ..Default::default()
    };
    let step = |effects| FightStep {
        act_effect: effects,
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![step(vec![record(None, 0), record(Some(1), 2)])],
        next_round_begin_step: vec![step(vec![record(Some(1), 3)])],
        ..Default::default()
    };

    assert_eq!(
        card_energy_allocations(&round)
            .iter()
            .map(|hand| hand[0].energy)
            .collect::<Vec<_>>(),
        vec![Some(2), Some(3)]
    );
}

#[test]
fn nuodika_replay_import_collects_random_targets_and_hit_crits() {
    use sonettobuf::effect_type_enum::EffectType;
    crate::init_test_config();
    let hit = |kind: EffectType, target_uid: i64, crit: bool| sonettobuf::ActEffect {
        effect_type: Some(kind as i32),
        target_id: Some(target_uid),
        config_effect: Some(60209),
        effect_num1: Some(if crit {
            EffectType::Crit as i32
        } else {
            EffectType::Damage as i32
        }),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(31200173),
            from_id: Some(10),
            act_effect: vec![
                hit(EffectType::Nuodikarandomattack, -2, true),
                hit(EffectType::Nuodikarandomattack, -1, false),
                hit(EffectType::Nuodikarandomattack, -2, true),
                hit(EffectType::Nuodikateamattack, -1, false),
                hit(EffectType::Nuodikateamattack, -2, true),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let targets = skill_target_choices(&SkillEffectCatalog::default(), &round);
    assert_eq!(
        targets,
        vec![SkillTargetChoice {
            skill_id: 31200173,
            source_uid: 10,
            target_code: 0,
            targets: vec![-2, -1, -2],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        }]
    );

    let (hidden, additional, indirect_heals) = crit_choices(config::configs::get(), &round);
    assert_eq!(
        hidden,
        vec![
            ((31200173, 10), true),
            ((31200173, 10), false),
            ((31200173, 10), true),
            ((31200173, 10), false),
            ((31200173, 10), true),
        ]
    );
    assert!(additional.is_empty());
    assert!(indirect_heals.is_empty());
}

#[test]
fn damage_real_lost_life_crit_rolls_are_collected_as_hidden_crits() {
    use sonettobuf::effect_type_enum::EffectType;
    crate::init_test_config();
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(31200165),
            from_id: Some(10),
            act_effect: vec![
                sonettobuf::ActEffect {
                    effect_type: Some(EffectType::Damage as i32),
                    target_id: Some(-1),
                    config_effect: Some(60212),
                    ..Default::default()
                },
                sonettobuf::ActEffect {
                    effect_type: Some(EffectType::Crit as i32),
                    target_id: Some(-1),
                    config_effect: Some(60216),
                    ..Default::default()
                },
                sonettobuf::ActEffect {
                    effect_type: Some(EffectType::Damage as i32),
                    target_id: Some(-2),
                    config_effect: Some(60216),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let (hidden, additional, indirect_heals) = crit_choices(config::configs::get(), &round);
    assert_eq!(
        hidden,
        vec![((31200165, 10), true), ((31200165, 10), false)]
    );
    assert!(additional.is_empty());
    assert!(indirect_heals.is_empty());
}

#[test]
fn opening_determinism_seeds_opening_round_crit_outcomes() {
    use sonettobuf::effect_type_enum::EffectType;

    let _ = config::configs::init("data");
    let fight = Fight {
        battle_id: Some(9000431),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(123100161),
            from_id: Some(-1),
            act_effect: vec![
                sonettobuf::ActEffect {
                    effect_type: Some(EffectType::Crit as i32),
                    target_id: Some(-2),
                    config_effect: Some(-1),
                    ..Default::default()
                },
                sonettobuf::ActEffect {
                    effect_type: Some(EffectType::Damage as i32),
                    target_id: Some(-3),
                    config_effect: Some(-1),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let mut determinism = opening_determinism(config::configs::get(), &fight, &round).unwrap();
    assert!(determinism.roll_hidden_crit(123100161, -1, -2, 0));
    assert!(!determinism.roll_hidden_crit(123100161, -1, -3, 1000));
}

#[test]
fn consume_buff_use_skill2_extracts_random_child_target_choice() {
    crate::init_test_config();
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [303052018, 303052015], []);
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(303052018),
            from_id: Some(7084072),
            act_effect: vec![sonettobuf::ActEffect {
                fight_step: Some(FightStep {
                    act_id: Some(303052015),
                    from_id: Some(7084072),
                    to_id: Some(-5),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };

    let targets = skill_target_choices(&catalog, &round);
    assert_eq!(
        targets,
        vec![SkillTargetChoice {
            skill_id: 303052018,
            source_uid: 7084072,
            target_code: 206,
            targets: vec![-5],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        }]
    );
}
