use battle::tooling::{
    replay::ConfiguredRuleKey,
    scan::{ParsedSkillEffect, effect_catalog},
};
use sonettobuf::{ActEffect, BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;

#[test]
fn opening_random_buffs_keep_the_configured_producer_and_eligibility() {
    crate::init_test_config();
    let fight = Fight {
        battle_id: Some(120380800),
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                passive_skill: vec![30630151],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(30630151),
            from_id: Some(10),
            act_effect: [30630112, 30630114]
                .map(|buff_id| ActEffect {
                    target_id: Some(11),
                    effect_type: Some(EffectType::Buffadd as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(buff_id),
                        from_uid: Some(10),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let slot = &effect_catalog::global().get(30630151).unwrap().slots[0];
    let rule = ConfiguredRuleKey::new(
        slot.behavior.effect_id,
        slot.behavior.slot,
        behavior::registry::find(&slot.behavior).unwrap().key,
    );
    let pool = [30630112, 30630113, 30630114, 30630115];
    let mut seeded = crate::opening_determinism(config::configs::get(), &fight, &round).unwrap();
    assert_eq!(seeded.take_random_buff_pool(rule, 20, 11, 2, &pool), None);
    assert_eq!(seeded.take_random_buff_pool(rule, 10, 12, 2, &pool), None);
    assert_eq!(
        seeded.take_random_buff_pool(rule, 10, 11, 2, &pool),
        Some(vec![30630112, 30630114])
    );

    let mut seeded = crate::opening_determinism(config::configs::get(), &fight, &round).unwrap();
    assert_eq!(
        seeded.take_random_buff_pool(rule, 10, 11, 2, &pool[..2]),
        None
    );
    assert_eq!(seeded.take_random_buff_pool(rule, 10, 11, 2, &pool), None);

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 30630151,
        slots: vec![slot.clone(), slot.clone()],
    });
    assert!(choices(&catalog, &round).is_empty());

    let mut one_draw = round.clone();
    one_draw.fight_step[0].act_effect.truncate(1);
    assert!(choices(effect_catalog::global(), &one_draw).is_empty());

    let mut competing = slot.clone();
    competing.behavior.spec =
        battle::tooling::scan::behavior::classify::BehaviorSpec::new(20022, "AddBuffRanTypeId");
    competing.behavior.slot = 3;
    competing.behavior.args[1] = 1;
    competing.behavior.raw_args.clear();
    catalog.insert(ParsedSkillEffect {
        skill_id: 30630151,
        slots: vec![slot.clone(), competing],
    });
    assert!(choices(&catalog, &round).is_empty());
}

#[test]
fn multi_slot_random_type_buffs_seed_each_slot_in_observed_order() {
    crate::init_test_config();
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(303201314),
            from_id: Some(10),
            act_effect: [303201414, 303201416, 303201411]
                .map(|buff_id| ActEffect {
                    target_id: Some(10),
                    effect_type: Some(EffectType::Buffadd as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(buff_id),
                        from_uid: Some(10),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .into(),
            ..Default::default()
        }],
        ..Default::default()
    };

    let seeded = choices(effect_catalog::global(), &round);
    assert_eq!(seeded.len(), 3);
    assert_eq!(
        seeded
            .iter()
            .map(|choice| (choice.rule.slot, choice.buff_ids.clone()))
            .collect::<Vec<_>>(),
        vec![
            (13, vec![303201414]),
            (14, vec![303201416]),
            (15, vec![303201411]),
        ]
    );
}

#[test]
fn random_type_group_extracts_observed_pool_choice() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [7253508], []);
    let expected = [725032006, 725032007, 725032010, 725032011];
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(7253508),
            from_id: Some(-1),
            act_effect: expected
                .map(|buff_id| ActEffect {
                    target_id: Some(-1),
                    effect_type: Some(EffectType::Buffadd as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(buff_id),
                        from_uid: Some(-1),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .into(),
            ..Default::default()
        }],
        ..Default::default()
    };

    let seeded = choices(&catalog, &round);
    let [choice] = seeded.as_slice() else {
        panic!("expected one AddBuffRanTypeGroup choice, got {seeded:?}");
    };
    assert_eq!(choice.rule.effect_id, 7253508);
    assert_eq!(choice.rule.slot, 1);
    assert_eq!(choice.rule.definition.opcode, 20023);
    assert_eq!(choice.rule.definition.type_name, "AddBuffRanTypeGroup");
    assert_eq!(choice.source_uid, -1);
    assert_eq!(choice.target_uid, -1);
    assert_eq!(choice.buff_ids, expected);
}

#[test]
fn self_random_copy_buffs_extracts_observed_copied_buff_choice() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370001020], []);
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(370001020),
            from_id: Some(-3),
            act_effect: vec![ActEffect {
                target_id: Some(-6),
                effect_type: Some(EffectType::Buffadd as i32),
                buff: Some(BuffInfo {
                    buff_id: Some(31040005),
                    from_uid: Some(-3),
                    duration: Some(2),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };

    let seeded = copy_choices(&catalog, &round);
    let [choice] = seeded.as_slice() else {
        panic!("expected one SelfRandomCopyBuffs choice, got {seeded:?}");
    };
    assert_eq!(choice.rule.effect_id, 370001020);
    assert_eq!(choice.rule.slot, 1);
    assert_eq!(choice.source_uid, -3);
    assert_eq!(choice.target_uid, -6);
    assert_eq!(
        choice.buffs,
        vec![CopiedBuffChoice {
            buff_id: 31040005,
            duration: Some(2),
        }]
    );
}

#[test]
fn self_random_copy_buffs_extracts_deduped_buffupdate_choice_with_original_applier() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370001020], []);
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(370001020),
            from_id: Some(-4),
            act_effect: vec![
                ActEffect {
                    target_id: Some(-8),
                    effect_type: Some(EffectType::Buffupdate as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(30030210),
                        from_uid: Some(232267281),
                        layer: Some(3),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ActEffect {
                    target_id: Some(-8),
                    effect_type: Some(EffectType::Buffupdate as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(30030210),
                        from_uid: Some(232267281),
                        layer: Some(9),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let seeded = copy_choices(&catalog, &round);
    let [choice] = seeded.as_slice() else {
        panic!("expected one SelfRandomCopyBuffs Buffupdate choice, got {seeded:?}");
    };
    assert_eq!(choice.rule.effect_id, 370001020);
    assert_eq!(choice.rule.slot, 1);
    assert_eq!(choice.source_uid, -4);
    assert_eq!(choice.target_uid, -8);
    assert_eq!(
        choice.buffs,
        vec![CopiedBuffChoice {
            buff_id: 30030210,
            duration: None,
        }]
    );
}

#[test]
fn self_random_copy_buffs_preserves_duration_on_timed_independent_stacks_buffupdate() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370001020], []);
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(370001020),
            from_id: Some(-2),
            act_effect: vec![
                ActEffect {
                    target_id: Some(-3),
                    effect_type: Some(EffectType::Buffdel as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(31425002),
                        duration: Some(1),
                        from_uid: Some(262204118),
                        layer: Some(4),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ActEffect {
                    target_id: Some(-3),
                    effect_type: Some(EffectType::Buffupdate as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(31425002),
                        duration: Some(2),
                        from_uid: Some(262204118),
                        layer: Some(8),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let seeded = copy_choices(&catalog, &round);
    let [choice] = seeded.as_slice() else {
        panic!("expected one SelfRandomCopyBuffs choice, got {seeded:?}");
    };
    assert_eq!(choice.source_uid, -2);
    assert_eq!(choice.target_uid, -3);
    assert_eq!(
        choice.buffs,
        vec![CopiedBuffChoice {
            buff_id: 31425002,
            duration: Some(2),
        }]
    );

    // Negative control: non-TimedIndependentStacks Buffupdate drops positive duration,
    // and zero duration on TimedIndependentStacks normalizes to None.
    let controls = FightRound {
        fight_step: vec![
            FightStep {
                act_id: Some(370001020),
                from_id: Some(-2),
                act_effect: vec![ActEffect {
                    target_id: Some(-3),
                    effect_type: Some(EffectType::Buffupdate as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(30030210),
                        duration: Some(3),
                        from_uid: Some(262204118),
                        layer: Some(4),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            },
            FightStep {
                act_id: Some(370001020),
                from_id: Some(-2),
                act_effect: vec![ActEffect {
                    target_id: Some(-3),
                    effect_type: Some(EffectType::Buffupdate as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(31425002),
                        duration: Some(0),
                        from_uid: Some(262204118),
                        layer: Some(4),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let control_choices = copy_choices(&catalog, &controls);
    assert_eq!(control_choices.len(), 2);
    assert_eq!(
        control_choices[0].buffs,
        vec![CopiedBuffChoice {
            buff_id: 30030210,
            duration: None,
        }]
    );
    assert_eq!(
        control_choices[1].buffs,
        vec![CopiedBuffChoice {
            buff_id: 31425002,
            duration: None,
        }]
    );
}

#[test]
fn self_random_copy_buffs_normalizes_zero_duration_buffadd_to_none() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370001020], []);
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(370001020),
            from_id: Some(-7),
            act_effect: vec![ActEffect {
                target_id: Some(-4),
                effect_type: Some(EffectType::Buffadd as i32),
                buff: Some(BuffInfo {
                    buff_id: Some(304),
                    from_uid: Some(-7),
                    duration: Some(0),
                    count: Some(1),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };

    let seeded = copy_choices(&catalog, &round);
    let [choice] = seeded.as_slice() else {
        panic!("expected one SelfRandomCopyBuffs Buffadd choice, got {seeded:?}");
    };
    assert_eq!(choice.rule.effect_id, 370001020);
    assert_eq!(choice.source_uid, -7);
    assert_eq!(choice.target_uid, -4);
    assert_eq!(
        choice.buffs,
        vec![CopiedBuffChoice {
            buff_id: 304,
            duration: None,
        }]
    );
}

#[test]
fn add_buff_ran_id_extracts_buffupdate_and_buffreplace_choices() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30390156], []);
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(30390156),
            from_id: Some(20),
            act_effect: vec![
                // Target -2: Rigidity (4081) upgraded into Petrify (4021) via BuffReplace.
                ActEffect {
                    target_id: Some(-2),
                    effect_type: Some(EffectType::Buffdel as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(4081),
                        from_uid: Some(10),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ActEffect {
                    target_id: Some(-2),
                    effect_type: Some(EffectType::Buffadd as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(4021),
                        from_uid: Some(20),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                // Target -3: Burn (4150001) stacked via repeated Buffupdate keeping original from_uid=10.
                ActEffect {
                    target_id: Some(-3),
                    effect_type: Some(EffectType::Buffupdate as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(4150001),
                        from_uid: Some(10),
                        layer: Some(2),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ActEffect {
                    target_id: Some(-3),
                    effect_type: Some(EffectType::Buffupdate as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(4150001),
                        from_uid: Some(10),
                        layer: Some(7),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let seeded = choices(&catalog, &round);
    assert_eq!(
        seeded
            .iter()
            .map(|choice| (
                choice.source_uid,
                choice.target_uid,
                choice.buff_ids.clone()
            ))
            .collect::<Vec<_>>(),
        vec![(20, -2, vec![4081]), (20, -3, vec![4150001])]
    );

    // Same-buff ReplaceExisting (BUFFDEL X + BUFFADD X) and in-pool displacement
    // (BUFFDEL A + BUFFADD B where both A and B are in the pool) must not duplicate or count A.
    let replace_round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(30390156),
            from_id: Some(20),
            act_effect: vec![
                // Target -2: same-buff refresh 300704 -> 300704
                ActEffect {
                    target_id: Some(-2),
                    effect_type: Some(EffectType::Buffdel as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(300704),
                        from_uid: Some(10),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ActEffect {
                    target_id: Some(-2),
                    effect_type: Some(EffectType::Buffadd as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(300704),
                        from_uid: Some(20),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                // Target -3: in-pool displacement 4081 -> 300704 (both in pool 30403)
                ActEffect {
                    target_id: Some(-3),
                    effect_type: Some(EffectType::Buffdel as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(4081),
                        from_uid: Some(10),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ActEffect {
                    target_id: Some(-3),
                    effect_type: Some(EffectType::Buffadd as i32),
                    buff: Some(BuffInfo {
                        buff_id: Some(300704),
                        from_uid: Some(20),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    let replace_seeded = choices(&catalog, &replace_round);
    assert_eq!(
        replace_seeded
            .iter()
            .map(|choice| (
                choice.source_uid,
                choice.target_uid,
                choice.buff_ids.clone()
            ))
            .collect::<Vec<_>>(),
        vec![(20, -2, vec![300704]), (20, -3, vec![300704])]
    );
}
