use sonettobuf::BuffInfo;

use super::{super::skill_target_choices, *};

#[test]
fn opening_imports_a_distinct_random_enemy_grant() {
    use sonettobuf::{ActEffect, Fight, FightEntityInfo, FightTeam};

    crate::init_test_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                passive_skill: vec![118353060],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let cast = FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(118353060),
        from_id: Some(-1),
        to_id: Some(-1),
        act_effect: vec![ActEffect {
            effect_type: Some(EffectType::Buffadd as i32),
            target_id: Some(14),
            effect_num: Some(118353061),
            buff: Some(BuffInfo {
                buff_id: Some(118353061),
                from_uid: Some(-1),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let choice = |fight_step| {
        super::super::opening_determinism(
            config::configs::get(),
            &fight,
            &FightRound {
                fight_step,
                ..Default::default()
            },
        )
        .unwrap()
        .take_skill_target_choice(118353060, -1, 206)
    };
    assert_eq!(choice(vec![cast.clone()]).unwrap().targets, [14]);
    assert!(choice(vec![cast.clone(), cast]).is_none());
}

#[test]
fn opening_grant_imports_only_the_unambiguous_random_ally() {
    use sonettobuf::{ActEffect, Fight};

    crate::init_test_config();
    let fight = Fight {
        version: Some(7),
        battle_id: Some(9000321),
        episode_id: Some(90003201),
        ..Default::default()
    };
    let source = -99999;
    let grant = |buff_id, target_id| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(target_id),
        buff: Some(BuffInfo {
            buff_id: Some(buff_id),
            from_uid: Some(source),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(7253202),
            from_id: Some(source),
            act_effect: vec![grant(7253202, -5), grant(7253203, -3)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let choices = |round: &FightRound| {
        super::super::opening_determinism(config::configs::get(), &fight, round)
            .unwrap()
            .skill_targets
    };
    let picked = choices(&round);
    let [choice] = picked.as_slice() else {
        panic!("expected exactly one opening target choice, got {picked:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (7253202, source, 106)
    );
    assert_eq!(choice.targets, [-5]);

    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [7253202, 6190330, 3180480], []);
    assert!(super::choices(&catalog, &round).is_empty());
    for (skill_id, buff_id) in [(6190330, 90201), (3180480, 3180001)] {
        let mut outside_opening = round.clone();
        outside_opening.fight_step[0].act_id = Some(skill_id);
        outside_opening.fight_step[0].act_effect = vec![grant(buff_id, -5)];
        assert!(opening_choices(&catalog, &outside_opening).is_empty());
    }

    round.fight_step[0].act_effect.push(grant(7253202, -4));
    assert!(choices(&round).is_empty());
}

#[test]
fn opening_grant_imports_enter_fight_random_enemy_rule_grant() {
    use sonettobuf::{ActEffect, Fight};

    crate::init_test_config();
    let fight = Fight {
        version: Some(7),
        battle_id: Some(119401060),
        episode_id: Some(1412),
        ..Default::default()
    };
    let source = -99999;
    let grant = |target_id| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(target_id),
        buff: Some(BuffInfo {
            buff_id: Some(119401201),
            from_uid: Some(source),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(119401201),
            from_id: Some(source),
            act_effect: vec![grant(101)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let choices = |round: &FightRound| {
        super::super::opening_determinism(config::configs::get(), &fight, round)
            .unwrap()
            .skill_targets
    };
    let picked = choices(&round);
    let [choice] = picked.as_slice() else {
        panic!("expected exactly one opening target choice, got {picked:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (119401201, source, 206)
    );
    assert_eq!(choice.targets, [101]);

    round.fight_step[0].act_effect.push(grant(102));
    assert!(choices(&round).is_empty());
}

#[test]
fn random_grant_target_reads_one_direct_refresh_from_its_own_cast() {
    use sonettobuf::{ActEffect, effect_type_enum::EffectType, fight_step::ActType};

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [3180480], []);
    let cast = |source, target| FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(3180480),
        from_id: Some(source),
        to_id: Some(source),
        act_effect: vec![ActEffect {
            effect_type: Some(EffectType::Buffupdate as i32),
            target_id: Some(target),
            buff: Some(BuffInfo {
                buff_id: Some(3180001),
                from_uid: Some(-4),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut round = FightRound {
        fight_step: vec![cast(-5, -1), cast(-6, 11)],
        ..Default::default()
    };
    let targets = |round: &FightRound| {
        skill_target_choices(&catalog, round)
            .into_iter()
            .map(|choice| {
                (
                    choice.skill_id,
                    choice.source_uid,
                    choice.target_code,
                    choice.targets,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        targets(&round),
        [(3180480, -6, 206, vec![11]), (3180480, -5, 206, vec![-1])]
    );

    let mut ambiguous = cast(-5, 11);
    ambiguous.act_effect.clear();
    round.fight_step.insert(0, ambiguous);
    assert_eq!(targets(&round), [(3180480, -6, 206, vec![11])]);
}

#[test]
fn random_grant_target_ignores_a_roll_shared_with_the_condition_target() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [4120995], []);
    let skill = catalog.get(4120995).unwrap();
    let [slot] = skill.slots.as_slice() else {
        panic!("expected one grant slot");
    };
    assert_eq!(slot.condition_target.code, slot.target.code);
    let step = FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(4120995),
        from_id: Some(-5),
        ..Default::default()
    };
    assert!(grant(&catalog, &step).is_none());
}

#[test]
fn random_grant_target_ignores_a_direct_same_buff_replacement() {
    use sonettobuf::ActEffect;

    let buff_change = |kind| ActEffect {
        effect_type: Some(kind as i32),
        target_id: Some(-1),
        buff: Some(BuffInfo {
            buff_id: Some(3180001),
            from_uid: Some(-5),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut step = FightStep {
        act_effect: vec![buff_change(EffectType::Buffadd)],
        ..Default::default()
    };
    assert_eq!(direct_target(&step, -5, 3180001), Some(-1));

    step.act_effect.insert(0, buff_change(EffectType::Buffdel));
    assert_eq!(direct_target(&step, -5, 3180001), None);
    step.act_effect[0].effect_type = Some(EffectType::Buffdelnoeffect as i32);
    assert_eq!(direct_target(&step, -5, 3180001), None);
}

#[test]
fn opening_stage_cast_imports_each_random_ally_slot_in_order() {
    use sonettobuf::ActEffect;

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [725400122], []);
    let grant = |buff_id, target_id| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(target_id),
        buff: Some(BuffInfo {
            buff_id: Some(buff_id),
            ..Default::default()
        }),
        ..Default::default()
    };
    let round = |effects| FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(725400122),
            act_effect: effects,
            ..Default::default()
        }],
        ..Default::default()
    };

    let picked = opening_choices(
        &catalog,
        &round(vec![
            grant(72540007, 12),
            grant(72540008, 11),
            grant(72540009, 12),
        ]),
    );
    assert_eq!(
        picked
            .iter()
            .map(|choice| (
                choice.skill_id,
                choice.source_uid,
                choice.target_code,
                choice.targets.clone()
            ))
            .collect::<Vec<_>>(),
        [12, 11, 12].map(|target| (725400122, 0, 106, vec![target]))
    );

    let missing = round(vec![grant(72540007, 12), grant(72540009, 12)]);
    assert!(opening_choices(&catalog, &missing).is_empty());
    let repeated = round(vec![
        grant(72540007, 12),
        grant(72540008, 11),
        grant(72540008, 12),
        grant(72540009, 12),
    ]);
    assert!(opening_choices(&catalog, &repeated).is_empty());
}

#[test]
fn round_start_grant_imports_recurring_random_enemy_rule_grant() {
    use sonettobuf::ActEffect;

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [119401201], []);
    let source = -99999;
    let round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(119401201),
            from_id: Some(source),
            to_id: Some(source),
            act_effect: vec![ActEffect {
                effect_type: Some(EffectType::Buffadd as i32),
                target_id: Some(209497709),
                buff: Some(BuffInfo {
                    buff_id: Some(119401201),
                    from_uid: Some(source),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };

    let picked = skill_target_choices(&catalog, &round);
    let [choice] = picked.as_slice() else {
        panic!("expected one round-start random target choice, got {picked:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (119401201, source, 206)
    );
    assert_eq!(choice.targets, [209497709]);
}

#[test]
fn round_start_late_grant_imports_45104_random_ally_rule_grant() {
    use sonettobuf::ActEffect;

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [32821010], [4031]);
    let round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(32821010),
            from_id: Some(0),
            act_effect: vec![ActEffect {
                effect_type: Some(EffectType::Buffadd as i32),
                target_id: Some(205497633),
                buff: Some(BuffInfo {
                    buff_id: Some(4031),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };

    let picked = round_start_choices(&catalog, &round);
    let [choice] = picked.as_slice() else {
        panic!("expected one round-start-late random target choice, got {picked:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (32821010, 0, 106)
    );
    assert_eq!(choice.targets, [205497633]);
}

#[test]
fn status_copy_imports_target_131_random_other_ally() {
    use sonettobuf::ActEffect;

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370001020], []);
    let round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(370001020),
            from_id: Some(-3),
            to_id: Some(-3),
            act_effect: vec![ActEffect {
                effect_type: Some(EffectType::Buffadd as i32),
                target_id: Some(-6),
                buff: Some(BuffInfo {
                    buff_id: Some(31040005),
                    from_uid: Some(-3),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };

    let picked = choices(&catalog, &round);
    let [choice] = picked.as_slice() else {
        panic!("expected one SelfRandomCopyBuffs target choice, got {picked:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (370001020, -3, 131)
    );
    assert_eq!(choice.targets, [-6]);
}

#[test]
fn self_random_copy_buffs_extracts_target_from_buffupdate_with_original_applier() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370001020], []);
    let round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(370001020),
            from_id: Some(-4),
            to_id: Some(-4),
            act_effect: vec![
                sonettobuf::ActEffect {
                    effect_type: Some(EffectType::Buffupdate as i32),
                    target_id: Some(-8),
                    buff: Some(BuffInfo {
                        buff_id: Some(30030210),
                        from_uid: Some(232267281),
                        layer: Some(3),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                sonettobuf::ActEffect {
                    effect_type: Some(EffectType::Buffupdate as i32),
                    target_id: Some(-8),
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

    let picked = choices(&catalog, &round);
    let [choice] = picked.as_slice() else {
        panic!("expected one SelfRandomCopyBuffs Buffupdate target choice, got {picked:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (370001020, -4, 131)
    );
    assert_eq!(choice.targets, [-8]);
}

#[test]
fn self_random_copy_buffs_preserves_ordered_multi_cast_targets_and_fails_closed_on_ambiguity() {
    use sonettobuf::{ActEffect, BuffInfo, FightStep, effect_type_enum::EffectType};

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370001020], []);
    let copy_step = |target_uid: i64| FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(370001020),
        from_id: Some(-2),
        act_effect: vec![ActEffect {
            effect_type: Some(EffectType::Buffadd as i32),
            target_id: Some(target_uid),
            buff: Some(BuffInfo {
                buff_id: Some(31423000),
                from_uid: Some(-2),
                duration: Some(1),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![copy_step(-2), copy_step(-2), copy_step(-3), copy_step(-3)],
        ..Default::default()
    };

    let picked = choices(&catalog, &round);
    let targets: Vec<_> = picked
        .iter()
        .map(|entry| {
            (
                entry.skill_id,
                entry.source_uid,
                entry.target_code,
                entry.targets.clone(),
            )
        })
        .collect();
    assert_eq!(
        targets,
        vec![
            (370001020, -2, 131, vec![-2]),
            (370001020, -2, 131, vec![-2]),
            (370001020, -2, 131, vec![-3]),
            (370001020, -2, 131, vec![-3]),
        ]
    );

    // Fail-closed: if any cast for the same CastKey is ambiguous (no target), drop all entries.
    let ambiguous = FightRound {
        fight_step: vec![
            copy_step(-2),
            FightStep {
                act_type: Some(ActType::Skill as i32),
                act_id: Some(370001020),
                from_id: Some(-2),
                ..Default::default()
            },
            copy_step(-3),
        ],
        ..Default::default()
    };
    assert!(choices(&catalog, &ambiguous).is_empty());
}

#[test]
fn move_front_choices_extracts_explicit_target_noop_front_fallback_and_suppresses_duplicates() {
    use sonettobuf::{ActEffect, FightExPointInfo};

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [104332132], []);
    let ex_point_info = vec![
        FightExPointInfo {
            uid: Some(-1),
            ..Default::default()
        },
        FightExPointInfo {
            uid: Some(10),
            ..Default::default()
        },
        FightExPointInfo {
            uid: Some(11),
            ..Default::default()
        },
    ];

    // 1. Explicit MOVEFRONT target extraction.
    let explicit_round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(104332132),
            from_id: Some(-1),
            act_effect: vec![ActEffect {
                effect_type: Some(EffectType::Movefront as i32),
                target_id: Some(11),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ex_point_info: ex_point_info.clone(),
        ..Default::default()
    };
    let explicit = choices(&catalog, &explicit_round);
    let [choice] = explicit.as_slice() else {
        panic!("expected one MoveFront choice, got {explicit:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (104332132, -1, 206)
    );
    assert_eq!(choice.targets, [11]);

    // 2. No-op fallback to front opposite-team enemy from ex_point_info when no MOVEFRONT occurs.
    let noop_step = FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(104332132),
        from_id: Some(-1),
        ..Default::default()
    };
    let noop_round = FightRound {
        fight_step: vec![noop_step.clone()],
        ex_point_info: ex_point_info.clone(),
        ..Default::default()
    };
    let noop = choices(&catalog, &noop_round);
    let [choice] = noop.as_slice() else {
        panic!("expected one no-op MoveFront choice, got {noop:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (104332132, -1, 206)
    );
    assert_eq!(choice.targets, [10]);

    // 3. Ambiguity suppression when the same cast key appears twice in one round.
    let duplicate_round = FightRound {
        fight_step: vec![noop_step.clone(), noop_step],
        ex_point_info,
        ..Default::default()
    };
    assert!(choices(&catalog, &duplicate_round).is_empty());
}

#[test]
fn logic_target_random_buff_grant_reads_direct_add_and_same_target_replacement() {
    use sonettobuf::ActEffect;

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30840171], []);
    let buff_effect = |kind, target_uid| ActEffect {
        effect_type: Some(kind as i32),
        target_id: Some(target_uid),
        buff: Some(BuffInfo {
            buff_id: Some(30840112),
            from_uid: Some(10),
            ..Default::default()
        }),
        ..Default::default()
    };

    let initial_round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(30840171),
            from_id: Some(10),
            to_id: Some(-2),
            act_effect: vec![buff_effect(EffectType::Buffadd, -1)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let initial = choices(&catalog, &initial_round);
    let [choice] = initial.as_slice() else {
        panic!("expected one logicTarget grant choice, got {initial:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (30840171, 10, 206)
    );
    assert_eq!(choice.targets, [-1]);

    let refresh_round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(30840171),
            from_id: Some(10),
            to_id: Some(-2),
            act_effect: vec![
                buff_effect(EffectType::Buffdel, -1),
                buff_effect(EffectType::Buffadd, -1),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    let refresh = choices(&catalog, &refresh_round);
    let [choice] = refresh.as_slice() else {
        panic!("expected one refreshed logicTarget grant choice, got {refresh:?}");
    };
    assert_eq!(choice.targets, [-1]);
}

#[test]
fn dead_owner_grant_extracts_random_ally_death_marker_and_fails_closed_when_ambiguous() {
    use sonettobuf::ActEffect;

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [7253201], []);
    let death_marker = |target_uid| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(target_uid),
        buff: Some(BuffInfo {
            buff_id: Some(7253204),
            from_uid: Some(-2),
            ..Default::default()
        }),
        ..Default::default()
    };

    let round = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(7253201),
            from_id: Some(-99_999),
            to_id: Some(-2),
            act_effect: vec![death_marker(-3)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let picked = choices(&catalog, &round);
    let [choice] = picked.as_slice() else {
        panic!("expected one dead-owner random ally grant choice, got {picked:?}");
    };
    assert_eq!(
        (choice.skill_id, choice.source_uid, choice.target_code),
        (7253201, -2, 106)
    );
    assert_eq!(choice.targets, [-3]);

    // Non-team-sentinel step and ambiguous double-add step both produce no choice.
    let non_sentinel = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(7253201),
            from_id: Some(-2),
            to_id: Some(-2),
            act_effect: vec![death_marker(-3)],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(choices(&catalog, &non_sentinel).is_empty());

    // Team-sentinel to_id (battle-rule step, not dead entity owner) emits nothing here.
    let team_rule = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(7253201),
            from_id: Some(-99_999),
            to_id: Some(-99_999),
            act_effect: vec![ActEffect {
                effect_type: Some(EffectType::Buffadd as i32),
                target_id: Some(-3),
                buff: Some(BuffInfo {
                    buff_id: Some(7253204),
                    from_uid: Some(-99_999),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(choices(&catalog, &team_rule).is_empty());

    // Dead-owner step without the matching buff add emits nothing.
    let unobserved = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(7253201),
            from_id: Some(-99_999),
            to_id: Some(-2),
            act_effect: Vec::new(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(choices(&catalog, &unobserved).is_empty());

    let ambiguous = FightRound {
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(7253201),
            from_id: Some(-99_999),
            to_id: Some(-2),
            act_effect: vec![death_marker(-3), death_marker(-4)],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(choices(&catalog, &ambiguous).is_empty());
}
