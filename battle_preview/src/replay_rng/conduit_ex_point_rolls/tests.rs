use super::*;
use sonettobuf::{ActEffect, Fight, FightExPointInfo};

fn gain(target: i64, amount: i32) -> ActEffect {
    ActEffect {
        target_id: Some(target),
        effect_type: Some(EffectType::Expointchange as i32),
        effect_num: Some(amount),
        ..Default::default()
    }
}

fn nested(step: FightStep) -> ActEffect {
    ActEffect {
        effect_type: Some(EffectType::Fightstep as i32),
        fight_step: Some(step),
        ..Default::default()
    }
}

fn bank_update(uid: i64) -> ActEffect {
    bank_at(uid, 0)
}

fn bank_at(uid: i64, balance: i32) -> ActEffect {
    nested(FightStep {
        from_id: Some(uid),
        to_id: Some(uid),
        act_effect: vec![ActEffect {
            target_id: Some(uid),
            effect_type: Some(EffectType::Buffactinfoupdate as i32),
            reserve_id: Some(17),
            buff_act_info: Some(sonettobuf::BuffActInfo {
                act_id: Some(conduit_ex_point_overflow_bank_act()),
                param: vec![balance],
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    })
}

fn group(grants: &[(i64, i32)]) -> FightStep {
    FightStep {
        act_effect: grants
            .iter()
            .map(|&(target, amount)| {
                nested(FightStep {
                    act_effect: vec![gain(target, amount)],
                    ..Default::default()
                })
            })
            .collect(),
        ..Default::default()
    }
}

fn change_round() -> FightStep {
    FightStep {
        act_effect: vec![ActEffect {
            effect_type: Some(EffectType::Changeround as i32),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn holder(uid: i64) -> FightExPointInfo {
    FightExPointInfo {
        uid: Some(uid),
        ex_point_type: Some(conduit_ex_point_type()),
        ..Default::default()
    }
}

fn rolls(choices: &[ConditionRandomChoice]) -> Vec<(i64, i32)> {
    choices
        .iter()
        .map(|choice| (choice.source_uid, choice.roll))
        .collect()
}

#[test]
fn opening_choices_keep_the_existing_holder_outcomes() {
    let round = FightRound {
        ex_point_info: vec![holder(1), holder(2)],
        fight_step: vec![
            group(&[(1, 30)]),
            change_round(),
            FightStep::default(),
            change_round(),
            group(&[(2, 50), (1, 25)]),
        ],
        ..Default::default()
    };
    let choices = observed_opening_choices(&[(7, 1022101)], &round);
    assert!(
        choices
            .iter()
            .all(|choice| choice.skill_id == 7 && choice.opcode == 1022101)
    );
    assert_eq!(rolls(&choices), [(1, PASS), (2, FAIL)]);
}

#[test]
fn a_capped_character_that_only_banks_still_passed() {
    let mut capped = group(&[(2, 0)]);
    if let Some(child) = capped.act_effect[0].fight_step.as_mut() {
        child.act_effect = vec![bank_update(2)];
    }
    capped.act_effect.extend(group(&[(1, 42)]).act_effect);
    let round = FightRound {
        ex_point_info: vec![holder(1), holder(2)],
        fight_step: vec![capped],
        ..Default::default()
    };
    assert_eq!(
        rolls(&observed_opening_choices(&[(7, 1022101)], &round)),
        [(1, PASS), (2, PASS)]
    );
}

#[test]
fn several_harmonization_receipts_for_one_holder_keep_the_grant_group() {
    let grouped = |bank, last_target| FightRound {
        ex_point_info: vec![holder(1), holder(2)],
        fight_step: vec![FightStep {
            act_effect: vec![
                nested(FightStep {
                    act_effect: vec![gain(1, 50)],
                    ..Default::default()
                }),
                nested(FightStep {
                    act_effect: vec![gain(2, 50), bank, gain(last_target, 20)],
                    ..Default::default()
                }),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    let valid = grouped(bank_update(2), 2);
    assert_eq!(
        rolls(&observed_opening_choices(&[(7, 1022101)], &valid)),
        [(1, PASS), (2, PASS)]
    );
    assert!(granted_uids(&grouped(bank_update(2), 1).fight_step[0]).is_none());
    let mut wrong_bank_source = bank_update(2);
    wrong_bank_source.fight_step.as_mut().unwrap().from_id = Some(1);
    assert!(granted_uids(&grouped(wrong_bank_source, 2).fight_step[0]).is_none());
    let mut wrong_bank_target = bank_update(2);
    wrong_bank_target.fight_step.as_mut().unwrap().to_id = Some(1);
    assert!(granted_uids(&grouped(wrong_bank_target, 2).fight_step[0]).is_none());
    let mut skill_frame = bank_update(2);
    skill_frame.fight_step.as_mut().unwrap().act_id = Some(7);
    assert!(granted_uids(&grouped(skill_frame, 2).fight_step[0]).is_none());
}

#[test]
fn steps_with_a_source_or_other_effects_are_not_roll_groups() {
    let mut sourced = group(&[(1, 50)]);
    if let Some(child) = sourced.act_effect[0].fight_step.as_mut() {
        child.act_id = Some(31450173);
    }
    let mut mixed = group(&[(1, 50)]);
    mixed.act_effect.push(ActEffect {
        effect_type: Some(EffectType::Devicepowerclear as i32),
        ..Default::default()
    });
    let round = FightRound {
        ex_point_info: vec![holder(1)],
        fight_step: vec![sourced, mixed],
        ..Default::default()
    };
    assert_eq!(
        rolls(&observed_opening_choices(&[(7, 1022101)], &round)),
        [(1, FAIL)]
    );
}

fn setup(skill: i32, source: i64) -> FightStep {
    FightStep {
        act_effect: vec![nested(FightStep {
            act_id: Some(skill),
            from_id: Some(source),
            ..Default::default()
        })],
        ..Default::default()
    }
}

fn observed_holders(catalog: &SkillEffectCatalog, round: &FightRound, amount: i32) -> Vec<i64> {
    let Some((index, holders)) = round_start::observed_group(catalog, round) else {
        return Vec::new();
    };
    conduit_holders(round)
        .into_iter()
        .filter(|&uid| {
            let entity = sonettobuf::FightEntityInfo {
                uid: Some(uid),
                ..Default::default()
            };
            round_start::observed_passes(round, &[], index, &holders, &entity, amount, 1) == Some(1)
        })
        .collect()
}

#[test]
fn round_start_walks_the_configured_prelude_and_imports_positive_holders() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let wave = FightStep {
        act_effect: vec![ActEffect {
            effect_type: Some(EffectType::Newchangewave as i32),
            fight: Some(sonettobuf::Fight {
                defender: Some(sonettobuf::FightTeam {
                    entitys: vec![sonettobuf::FightEntityInfo {
                        uid: Some(-5),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let round = FightRound {
        ex_point_info: vec![holder(1), holder(2)],
        fight_step: vec![
            wave,
            change_round(),
            setup(103376002, -5),
            setup(116320022, -99999),
            group(&[(1, 50)]),
        ],
        ..Default::default()
    };
    assert_eq!(observed_holders(&catalog, &round, 50), [1]);
}

#[test]
fn unknown_or_ambiguous_round_start_boundaries_leave_rolls_unseeded() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let repeated = FightStep {
        act_effect: vec![nested(FightStep {
            act_effect: vec![gain(1, 50), gain(1, 20)],
            ..Default::default()
        })],
        ..Default::default()
    };
    let full_with_bank = FightStep {
        act_effect: vec![nested(FightStep {
            act_effect: vec![gain(1, 50), bank_update(1)],
            ..Default::default()
        })],
        ..Default::default()
    };
    for steps in [
        vec![change_round()],
        vec![change_round(), FightStep::default(), group(&[(1, 50)])],
        vec![change_round(), setup(103376002, -5), group(&[(1, 50)])],
        vec![change_round(), group(&[(1, 25), (1, 25)])],
        vec![change_round(), repeated],
        vec![change_round(), full_with_bank],
        vec![change_round(), group(&[(1, 42)])],
        vec![change_round(), group(&[(1, 60)])],
        vec![change_round(), change_round(), group(&[(1, 50)])],
    ] {
        let round = FightRound {
            ex_point_info: vec![holder(1)],
            fight_step: steps,
            ..Default::default()
        };
        assert!(observed_holders(&catalog, &round, 50).is_empty());
    }
}

#[test]
fn round_start_distinguishes_bank_credit_from_a_refill() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let observe = |previous, receipts| {
        let marker = bank_at(1, previous)
            .fight_step
            .unwrap()
            .act_effect
            .remove(0);
        let round = FightRound {
            ex_point_info: vec![holder(1)],
            fight_step: vec![
                FightStep {
                    from_id: Some(2),
                    act_effect: vec![gain(1, 50), marker],
                    ..Default::default()
                },
                change_round(),
                FightStep {
                    act_effect: vec![nested(FightStep {
                        act_effect: receipts,
                        ..Default::default()
                    })],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        observed_holders(&catalog, &round, 50)
    };
    assert_eq!(observe(0, vec![bank_at(1, 8), gain(1, 42)]), [1]);
    assert!(observe(50, vec![bank_at(1, 8), gain(1, 42)]).is_empty());
    assert_eq!(
        observe(50, vec![bank_at(1, 9), gain(1, 41), bank_at(1, 50)]),
        [1]
    );
    assert!(observe(50, vec![bank_at(1, 9), gain(1, 41), bank_at(1, 9)]).is_empty());
}

#[test]
fn an_absent_holder_is_a_miss_only_if_a_gain_would_be_visible() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let entity = sonettobuf::FightEntityInfo {
        uid: Some(2),
        ex_point_max: Some(100),
        ..Default::default()
    };
    let observe = |end, late_change| {
        let round = FightRound {
            ex_point_info: vec![
                holder(1),
                FightExPointInfo {
                    ex_point: Some(end),
                    current_hp: Some(500),
                    ..holder(2)
                },
            ],
            fight_step: vec![
                change_round(),
                group(&[(1, 50)]),
                group(&[(2, late_change)]),
            ],
            ..Default::default()
        };
        let (index, holders) = round_start::observed_group(&catalog, &round).unwrap();
        round_start::observed_passes(&round, &[], index, &holders, &entity, 50, 1)
    };
    assert_eq!(observe(70, 15), Some(0));
    assert_eq!(observe(100, 15), None);
    assert_eq!(observe(70, -30), None);
}

#[test]
fn a_full_gauge_can_still_show_a_gain_in_its_active_bank() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let entity = sonettobuf::FightEntityInfo {
        uid: Some(2),
        ex_point_max: Some(100),
        buffs: vec![sonettobuf::BuffInfo {
            buff_id: Some(31450173),
            uid: Some(17),
            ..Default::default()
        }],
        ..Default::default()
    };
    let observe = |before, after| {
        let round = FightRound {
            ex_point_info: vec![
                holder(1),
                FightExPointInfo {
                    ex_point: Some(100),
                    current_hp: Some(500),
                    ..holder(2)
                },
            ],
            fight_step: vec![
                FightStep {
                    act_effect: vec![bank_at(2, before)],
                    ..Default::default()
                },
                change_round(),
                group(&[(1, 50)]),
            ],
            next_round_begin_step: vec![FightStep {
                act_effect: vec![bank_at(2, after)],
                ..Default::default()
            }],
            ..Default::default()
        };
        let (index, holders) = round_start::observed_group(&catalog, &round).unwrap();
        round_start::observed_passes(&round, &[], index, &holders, &entity, 50, 1)
    };
    assert_eq!(observe(10, 25), Some(0));
    assert_eq!(observe(50, 50), None);
    assert_eq!(observe(10, 5), None);
}

#[test]
fn a_mixed_grant_reads_the_bank_balance_from_an_earlier_reply() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let entity = sonettobuf::FightEntityInfo {
        uid: Some(2),
        ex_point_max: Some(100),
        buffs: vec![sonettobuf::BuffInfo {
            buff_id: Some(31450173),
            uid: Some(17),
            ..Default::default()
        }],
        ..Default::default()
    };
    let round = FightRound {
        ex_point_info: vec![FightExPointInfo {
            ex_point: Some(100),
            current_hp: Some(500),
            ..holder(2)
        }],
        fight_step: vec![
            change_round(),
            FightStep {
                act_effect: vec![nested(FightStep {
                    act_effect: vec![bank_at(2, 10), gain(2, 40)],
                    ..Default::default()
                })],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let earlier = |balance| FightRound {
        fight_step: vec![FightStep {
            act_effect: vec![bank_at(2, balance)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let observe = |earlier: &[FightRound]| {
        let (index, holders) = round_start::observed_group(&catalog, &round).unwrap();
        round_start::observed_passes(&round, earlier, index, &holders, &entity, 50, 2)
    };
    let next_round_begin = FightRound {
        next_round_begin_step: vec![FightStep {
            act_effect: vec![bank_at(2, 0)],
            ..Default::default()
        }],
        ..earlier(10)
    };
    assert_eq!(observe(&[earlier(0)]), Some(1));
    assert_eq!(observe(&[earlier(0), earlier(10)]), None);
    assert_eq!(observe(&[next_round_begin]), Some(1));
    assert_eq!(observe(&[]), None);
}

#[test]
fn a_full_gauge_miss_ignores_bank_balances_from_earlier_replies() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let entity = sonettobuf::FightEntityInfo {
        uid: Some(2),
        ex_point_max: Some(100),
        buffs: vec![sonettobuf::BuffInfo {
            buff_id: Some(31450173),
            uid: Some(17),
            ..Default::default()
        }],
        ..Default::default()
    };
    let round = FightRound {
        ex_point_info: vec![
            holder(1),
            FightExPointInfo {
                ex_point: Some(100),
                current_hp: Some(500),
                ..holder(2)
            },
        ],
        fight_step: vec![change_round(), group(&[(1, 50)])],
        ..Default::default()
    };
    let earlier = FightRound {
        fight_step: vec![FightStep {
            act_effect: vec![bank_at(2, 10)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let (index, holders) = round_start::observed_group(&catalog, &round).unwrap();
    assert_eq!(
        round_start::observed_passes(&round, &[earlier], index, &holders, &entity, 50, 1),
        None
    );
}

#[test]
fn opening_imports_counts_without_identifying_roll_ordinals() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let fight = Fight {
        version: Some(7),
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                passive_skill: vec![103377010, 103377010],
                ex_point_max: Some(100),
                buffs: vec![sonettobuf::BuffInfo {
                    buff_id: Some(31450173),
                    uid: Some(17),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let observe = |opening_balance: Option<ActEffect>, last_credit, setup_skill| {
        let mut receipts = vec![
            nested(FightStep {
                act_id: Some(setup_skill),
                from_id: Some(1),
                ..Default::default()
            }),
            bank_at(1, 20),
            gain(1, 30),
        ];
        receipts.extend(last_credit);
        let round = FightRound {
            ex_point_info: vec![FightExPointInfo {
                ex_point: Some(100),
                current_hp: Some(500),
                ..holder(1)
            }],
            fight_step: vec![
                FightStep {
                    act_effect: opening_balance.into_iter().collect(),
                    ..Default::default()
                },
                FightStep {
                    act_effect: vec![
                        nested(FightStep {
                            act_effect: receipts,
                            ..Default::default()
                        }),
                        nested(FightStep {
                            act_effect: vec![nested(FightStep {
                                act_id: Some(725400131),
                                from_id: Some(2),
                                ..Default::default()
                            })],
                            ..Default::default()
                        }),
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        opening_outcomes(&catalog, &fight, &round)
            .into_iter()
            .map(|outcome| (outcome.passes, outcome.misses))
            .collect::<Vec<_>>()
    };
    let initial = Some(bank_at(1, 0));
    assert_eq!(
        observe(initial.clone(), Some(bank_at(1, 50)), 725400131),
        [(2, 0)]
    );
    assert_eq!(observe(initial.clone(), None, 725400131), [(1, 1)]);
    assert!(observe(initial, None, 116320022).is_empty());
    assert!(observe(None, None, 725400131).is_empty());
}
