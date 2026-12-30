use sonettobuf::{
    ActEffect, CardInfo, Fight, FightEntityInfo, FightExPointInfo, FightRound, FightStep,
    FightTeam, effect_type_enum::EffectType,
};

use super::*;

fn card(uid: i64, skill_id: i32) -> CardInfo {
    CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    }
}

fn effect(effect_type: EffectType, target_id: i64, effect_num: i32) -> ActEffect {
    ActEffect {
        effect_type: Some(effect_type as i32),
        target_id: Some(target_id),
        effect_num: Some(effect_num),
        ..Default::default()
    }
}

fn bare_step(effects: Vec<ActEffect>) -> FightStep {
    FightStep {
        act_type: Some(sonettobuf::fight_step::ActType::Effect as i32),
        act_effect: effects,
        ..Default::default()
    }
}

fn round_with_merges(
    dead_before_ai: &[i64],
    sre1_merges: &[i64],
    deck_merges: &[i64],
    next_ai: Vec<CardInfo>,
    alive: &[i64],
    is_finish: bool,
) -> FightRound {
    let mut steps = vec![bare_step(vec![effect(EffectType::Smallroundend, 0, 2)])];
    for &uid in dead_before_ai {
        steps.push(bare_step(vec![effect(
            EffectType::Removeentitycards,
            uid,
            0,
        )]));
        // Simulate a later non-cleanup CARDINVALID + cast EXPOINTCHANGE that must not be
        // misclassified as a cleanup merge.
        steps.push(bare_step(vec![effect(EffectType::Cardinvalid, 0, 1)]));
        steps.push(bare_step(vec![effect(EffectType::Expointchange, uid, 1)]));
    }
    steps.push(bare_step(vec![effect(EffectType::Smallroundend, 0, 1)]));
    for &uid in sre1_merges {
        steps.push(bare_step(vec![effect(EffectType::Expointchange, uid, 1)]));
    }
    steps.push(bare_step(vec![effect(
        EffectType::Clearuniversalcard,
        0,
        0,
    )]));
    steps.push(bare_step(vec![effect(EffectType::Carddecknum, 0, 60)]));
    for &uid in deck_merges {
        steps.push(bare_step(vec![effect(EffectType::Expointchange, uid, 1)]));
    }
    FightRound {
        fight_step: steps,
        ai_use_cards: next_ai,
        ex_point_info: alive
            .iter()
            .map(|&uid| FightExPointInfo {
                uid: Some(uid),
                current_hp: Some(100),
                ..Default::default()
            })
            .collect(),
        is_finish: Some(is_finish),
        ..Default::default()
    }
}

#[test]
fn solves_single_boss_multi_round_sre1_and_refill_merges() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                skill_group1: vec![119401122, 119401123],
                skill_group2: vec![119401124, 119401125],
                ex_skill: Some(119401126),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-1, 119401124)],
        ..Default::default()
    };
    let rounds = vec![
        round_with_merges(&[], &[-1], &[-1], vec![card(-1, 119401123)], &[-1], false),
        round_with_merges(&[], &[-1], &[], vec![card(-1, 119401126)], &[-1], false),
        round_with_merges(&[], &[], &[], vec![card(-1, 119401125)], &[-1], false),
        round_with_merges(&[], &[-1], &[], vec![card(-1, 119401125)], &[-1], false),
        round_with_merges(&[], &[], &[], vec![], &[-1], true),
    ];

    let plan = solve(&fight, &start, &rounds).expect("legal 8-card plan exists");
    assert_eq!(plan.opening_hand.len(), DEFENDER_HAND_SIZE);
    assert_eq!(plan.rounds.len(), 5);
    assert!(
        plan.opening_hand
            .iter()
            .all(|c| { c.uid == Some(-1) && matches!(c.skill_id, Some(119401122 | 119401124)) })
    );
}

#[test]
fn solves_multi_enemy_pinned_death_cleanup_merge() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    skill_group1: vec![1042, 1043],
                    skill_group2: vec![1044, 1045],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    skill_group1: vec![1052, 1053],
                    skill_group2: vec![1054, 1055],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    skill_group1: vec![1052, 1053],
                    skill_group2: vec![1054, 1055],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-4, 1052), card(-4, 1054), card(-2, 1042)],
        ..Default::default()
    };
    let rounds = vec![
        round_with_merges(
            &[],
            &[-3],
            &[-3],
            vec![card(-3, 1055), card(-3, 1054), card(-2, 1044)],
            &[-2, -3, -4],
            false,
        ),
        round_with_merges(&[-2, -3], &[-4], &[], vec![card(-4, 1055)], &[-4], false),
    ];

    let plan = solve(&fight, &start, &rounds).expect("legal multi-enemy death plan exists");
    assert_eq!(plan.opening_hand.len(), DEFENDER_HAND_SIZE);
    assert_eq!(plan.rounds.len(), 2);
}

#[test]
fn rejects_impossible_ultimate_only_sre1_merge() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                skill_group1: vec![10, 11],
                skill_group2: vec![20, 21],
                ex_skill: Some(99),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-1, 99)],
        ..Default::default()
    };
    let rounds = vec![round_with_merges(&[], &[-1], &[], vec![], &[-1], true)];

    assert!(solve(&fight, &start, &rounds).is_none());
}

#[test]
fn solves_summoned_defender_cleanup_merge() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-5),
                    skill_group1: vec![6302111, 6302112],
                    skill_group2: vec![6302121, 6302122],
                    ex_skill: Some(6302131),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    skill_group1: vec![40211111, 40211112],
                    ex_skill: Some(40211131),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-5, 6302111), card(-2, 40211111)],
        ..Default::default()
    };
    let mut r1 = round_with_merges(
        &[-2],
        &[],
        &[],
        vec![card(-9, 40211111), card(-5, 6302111)],
        &[-5, -9],
        false,
    );
    r1.fight_step.insert(
        1,
        FightStep {
            act_type: Some(sonettobuf::fight_step::ActType::Skill as i32),
            act_id: Some(6302143),
            from_id: Some(-5),
            act_effect: vec![ActEffect {
                effect_type: Some(EffectType::Summon as i32),
                entity: Some(FightEntityInfo {
                    uid: Some(-9),
                    team_type: Some(2),
                    skill_group1: vec![40211111, 40211112],
                    ex_skill: Some(40211131),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    let r2 = FightRound {
        fight_step: vec![
            bare_step(vec![effect(EffectType::Smallroundend, 0, 2)]),
            bare_step(vec![effect(EffectType::Removeentitycards, -9, 0)]),
            bare_step(vec![effect(EffectType::Expointchange, -5, 1)]),
            bare_step(vec![effect(EffectType::Smallroundend, 0, 1)]),
            bare_step(vec![effect(EffectType::Clearuniversalcard, 0, 0)]),
            bare_step(vec![effect(EffectType::Carddecknum, 0, 52)]),
            bare_step(vec![effect(EffectType::Expointchange, -5, 1)]),
        ],
        ai_use_cards: vec![card(-5, 6302111)],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(-5),
            current_hp: Some(100),
            ..Default::default()
        }],
        is_finish: Some(false),
        ..Default::default()
    };

    let plan = solve(&fight, &start, &[r1, r2]).expect("summoned defender cleanup plan exists");
    assert_eq!(plan.opening_hand.len(), DEFENDER_HAND_SIZE);
    assert_eq!(plan.rounds.len(), 2);
}

#[test]
fn solves_opening_defender_composition_merge_after_enter_fight_deal() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                skill_group1: vec![10, 11],
                skill_group2: vec![20, 21],
                ex_skill: Some(99),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        fight_step: vec![
            bare_step(vec![effect(EffectType::Enterfightdeal, 0, 0)]),
            bare_step(vec![effect(EffectType::Carddecknum, 0, 16)]),
            bare_step(vec![effect(EffectType::Expointchange, -1, 1)]),
            bare_step(vec![effect(EffectType::Carddecknum, 0, 16)]),
        ],
        ai_use_cards: vec![card(-1, 20)],
        ..Default::default()
    };
    let rounds = vec![round_with_merges(&[], &[], &[], vec![], &[-1], true)];

    let plan = solve(&fight, &start, &rounds).expect("opening composition plan exists");
    assert_eq!(plan.opening_hand.len(), DEFENDER_HAND_SIZE);
    let keys = card_keys(&plan.opening_hand);
    let spec = build_wave_spec(
        &fight
            .defender
            .as_ref()
            .unwrap()
            .entitys
            .iter()
            .collect::<Vec<_>>(),
        &[],
    );
    let (composed, merges) = compose(&keys, &spec.rank_up, &spec.initial_uids);
    assert_eq!(merges, vec![-1]);
    assert_eq!(composed.len(), DEFENDER_HAND_SIZE - 1);
    let play_idx = plan.opening_play_indices[0].expect("normal play index");
    assert_eq!(
        composed[play_idx],
        CardKey {
            uid: -1,
            skill_id: 20
        }
    );
}

#[test]
fn solves_reserve_defender_refills_without_dealing_reserves_in_opening_hand() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                skill_group1: vec![10, 11],
                skill_group2: vec![20, 21],
                ..Default::default()
            }],
            sub_entitys: vec![
                FightEntityInfo {
                    uid: Some(-4),
                    skill_group1: vec![40, 41],
                    skill_group2: vec![42, 43],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-5),
                    skill_group1: vec![50, 51],
                    skill_group2: vec![52, 53],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-1, 10)],
        ..Default::default()
    };
    let mut r1 = round_with_merges(
        &[-1],
        &[],
        &[],
        vec![card(-4, 40), card(-5, 50)],
        &[-4, -5],
        false,
    );
    r1.fight_step.insert(
        1,
        bare_step(vec![
            ActEffect {
                effect_type: Some(EffectType::Changehero as i32),
                target_id: Some(-1),
                effect_num: Some(1),
                entity: Some(FightEntityInfo {
                    uid: Some(-4),
                    team_type: Some(2),
                    ..Default::default()
                }),
                ..Default::default()
            },
            ActEffect {
                effect_type: Some(EffectType::Changehero as i32),
                target_id: Some(-1),
                effect_num: Some(1),
                entity: Some(FightEntityInfo {
                    uid: Some(-5),
                    team_type: Some(2),
                    ..Default::default()
                }),
                ..Default::default()
            },
        ]),
    );
    let rounds = vec![
        r1,
        round_with_merges(&[], &[], &[], vec![], &[-4, -5], true),
    ];

    let plan = solve(&fight, &start, &rounds).expect("reserve refill plan exists");
    assert_eq!(plan.opening_hand.len(), DEFENDER_HAND_SIZE);
    assert!(
        plan.opening_hand.iter().all(|card| card.uid == Some(-1)),
        "opening hand must only contain initial defenders"
    );
    assert_eq!(plan.rounds[0].draws.len(), DEFENDER_HAND_SIZE);
    assert!(
        plan.rounds[0]
            .draws
            .iter()
            .all(|card| matches!(card.uid, Some(-4 | -5))),
        "refill draws must come from living reserve defenders"
    );
    assert!(plan.rounds[0].next_play_indices.iter().all(Option::is_some));
}

#[test]
fn unsolvable_multi_round_wave_fails_within_wave_visit_budget() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    skill_group1: vec![10, 11],
                    skill_group2: vec![12, 13],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    skill_group1: vec![20, 21],
                    skill_group2: vec![22, 23],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-1, 10), card(-2, 20)],
        ..Default::default()
    };
    // Round 2 demands an impossible 8 deck merges for -1 in one refill,
    // after 2 solvable rounds, exercising the cross-opening wave visit cap.
    let rounds = vec![
        round_with_merges(
            &[],
            &[],
            &[],
            vec![card(-1, 10), card(-2, 20)],
            &[-1, -2],
            false,
        ),
        round_with_merges(
            &[],
            &[],
            &[],
            vec![card(-1, 12), card(-2, 22)],
            &[-1, -2],
            false,
        ),
        round_with_merges(&[], &[], &[-1; 8], vec![card(-1, 10)], &[-1, -2], false),
        round_with_merges(&[], &[], &[], vec![], &[-1, -2], true),
    ];

    let plan = solve(&fight, &start, &rounds)
        .expect("solver should finish within visit budget and return solvable 2-round prefix");
    assert_eq!(plan.rounds.len(), 2);
}

#[test]
fn summoned_defender_without_wire_skill_groups_uses_model_skills() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-3),
                    model_id: Some(900026102),
                    skill_group1: vec![40110311, 40110312],
                    skill_group2: vec![40110321, 40110322],
                    ex_skill: Some(40110331),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    model_id: Some(900026102),
                    skill_group1: vec![40110311, 40110312],
                    skill_group2: vec![40110321, 40110322],
                    ex_skill: Some(40110331),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-3, 40110311), card(-4, 40110321)],
        ..Default::default()
    };
    let mut r1 = round_with_merges(
        &[-3],
        &[],
        &[],
        vec![card(-4, 40110321), card(-8, 40110321)],
        &[-4, -8],
        false,
    );
    // Summoned defender arrives on wire with model_id set and empty skill_group1/skill_group2.
    r1.fight_step.insert(
        1,
        bare_step(vec![ActEffect {
            effect_type: Some(EffectType::Summon as i32),
            entity: Some(FightEntityInfo {
                uid: Some(-8),
                model_id: Some(900026102),
                team_type: Some(2),
                ex_skill: Some(40110331),
                ..Default::default()
            }),
            ..Default::default()
        }]),
    );
    let r2 = round_with_merges(&[], &[], &[], vec![], &[-4, -8], true);

    let plan = solve(&fight, &start, &[r1, r2])
        .expect("summoned defender omitting wire skill groups should resolve via model_id");
    assert!(
        plan.rounds[0]
            .draws
            .iter()
            .any(|drawn| drawn.uid == Some(-8) && drawn.skill_id == Some(40110321))
    );
}

#[test]
fn refill_preserves_carryover_cards_when_next_round_needs_more_cards_than_draws() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-12),
                    skill_group1: vec![40110311, 40110312],
                    skill_group2: vec![40110321, 40110322],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-13),
                    skill_group1: vec![40110311, 40110312],
                    skill_group2: vec![40110321, 40110322],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-14),
                    skill_group1: vec![40110311, 40110312],
                    skill_group2: vec![40110321, 40110322],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![
            card(-12, 40110311),
            card(-13, 40110311),
            card(-14, 40110311),
            card(-12, 40110321),
        ],
        ..Default::default()
    };
    // R1 refills to 8 cards for R2, where R2 plays only 3 cards (leaving 5 in post_sre,
    // so R2 only gets 3 draws) yet R2's next_ai demands 4 cards of skill 40110321.
    let r1 = round_with_merges(
        &[],
        &[],
        &[],
        vec![
            card(-14, 40110311),
            card(-12, 40110321),
            card(-13, 40110321),
        ],
        &[-12, -13, -14],
        false,
    );
    let r2 = round_with_merges(
        &[],
        &[],
        &[],
        vec![
            card(-12, 40110321),
            card(-13, 40110321),
            card(-14, 40110321),
            card(-12, 40110321),
        ],
        &[-12, -13, -14],
        false,
    );
    let r3 = round_with_merges(&[], &[], &[], vec![], &[-12, -13, -14], true);

    assert!(
        solve(&fight, &start, &[r1, r2, r3]).is_some(),
        "R1 refill must retain at least one carryover 40110321 card so R2's 3 draws can satisfy 4 next_ai cards"
    );
}

#[test]
fn solves_post_sre1_monster_change_refill_from_transformed_skills() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(117374041),
                team_type: Some(2),
                skill_group1: vec![117373131, 117373132],
                skill_group2: vec![117373133, 117373134],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-1, 117373131)],
        ..Default::default()
    };
    let transformed = FightEntityInfo {
        uid: Some(-1),
        model_id: Some(117374042),
        team_type: Some(2),
        skill_group1: vec![117373141, 117373142],
        skill_group2: vec![117373143, 117373144],
        ex_skill: Some(117373145),
        ..Default::default()
    };
    let r1 = FightRound {
        fight_step: vec![
            bare_step(vec![effect(EffectType::Smallroundend, 0, 2)]),
            bare_step(vec![effect(EffectType::Smallroundend, 0, 1)]),
            bare_step(vec![effect(EffectType::Clearuniversalcard, 0, 0)]),
            bare_step(vec![ActEffect {
                effect_type: Some(EffectType::Monsterchange as i32),
                target_id: Some(-1),
                effect_num: Some(117374042),
                entity: Some(transformed),
                ..Default::default()
            }]),
            bare_step(vec![effect(EffectType::Carddecknum, 0, 61)]),
        ],
        ai_use_cards: vec![card(-1, 117373143)],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(-1),
            current_hp: Some(16097),
            ..Default::default()
        }],
        is_finish: Some(false),
        ..Default::default()
    };
    let r2 = round_with_merges(&[], &[], &[], vec![], &[-1], true);

    let plan = solve(&fight, &start, &[r1, r2])
        .expect("transformed defender should clear old hand and refill 8 Phase-2 cards");
    assert_eq!(plan.rounds[0].draws.len(), DEFENDER_HAND_SIZE);
    assert!(
        plan.rounds[0]
            .draws
            .iter()
            .all(|c| { c.uid == Some(-1) && matches!(c.skill_id, Some(117373141 | 117373143)) }),
        "all refill draws after MonsterChange must use Phase-2 skills"
    );
    assert!(
        plan.rounds[0]
            .draws
            .iter()
            .any(|c| c.skill_id == Some(117373143)),
        "Phase-2 refill must contain next_ai skill 117373143"
    );
}

#[test]
fn excludes_unentered_reserve_sub_entities_from_refill_until_change_hero() {
    let reserve = FightEntityInfo {
        uid: Some(-4),
        model_id: Some(116400022),
        team_type: Some(2),
        skill_group1: vec![116400141, 116400142],
        skill_group2: vec![116400143, 116400144],
        ex_skill: Some(116400145),
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    model_id: Some(116400022),
                    team_type: Some(2),
                    skill_group1: vec![116400141, 116400142],
                    skill_group2: vec![116400143, 116400144],
                    ex_skill: Some(116400145),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    model_id: Some(116400021),
                    team_type: Some(2),
                    skill_group1: vec![116400131, 116400132],
                    skill_group2: vec![116400133, 116400134],
                    ex_skill: Some(116400135),
                    ..Default::default()
                },
            ],
            sub_entitys: vec![reserve.clone()],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-1, 116400141), card(-3, 116400131)],
        ..Default::default()
    };
    // R1: reserve -4 is still benched, even though ex_point_info reports current_hp > 0.
    let r1 = round_with_merges(
        &[],
        &[],
        &[],
        vec![card(-1, 116400143), card(-3, 116400133)],
        &[-1, -3, -4],
        false,
    );
    // R2: -1 dies after sre1 and reserve -4 enters via Changehero.
    let r2 = FightRound {
        fight_step: vec![
            bare_step(vec![effect(EffectType::Smallroundend, 0, 2)]),
            bare_step(vec![effect(EffectType::Smallroundend, 0, 1)]),
            bare_step(vec![effect(EffectType::Clearuniversalcard, 0, 0)]),
            bare_step(vec![effect(EffectType::Removeentitycards, -1, 0)]),
            bare_step(vec![ActEffect {
                effect_type: Some(EffectType::Changehero as i32),
                target_id: Some(-1),
                effect_num: Some(1),
                entity: Some(reserve),
                ..Default::default()
            }]),
            bare_step(vec![effect(EffectType::Carddecknum, 0, 55)]),
        ],
        ai_use_cards: vec![card(-4, 116400141), card(-3, 116400131)],
        ex_point_info: vec![
            FightExPointInfo {
                uid: Some(-1),
                current_hp: Some(0),
                ..Default::default()
            },
            FightExPointInfo {
                uid: Some(-3),
                current_hp: Some(1000),
                ..Default::default()
            },
            FightExPointInfo {
                uid: Some(-4),
                current_hp: Some(1000),
                ..Default::default()
            },
        ],
        is_finish: Some(false),
        ..Default::default()
    };
    let r3 = round_with_merges(&[], &[], &[], vec![], &[-3, -4], true);

    let plan = solve(&fight, &start, &[r1, r2, r3]).expect(
        "solver should exclude unentered reserve -4 in R1 and include it after Changehero in R2",
    );
    assert!(
        plan.rounds[0].draws.iter().all(|c| c.uid != Some(-4)),
        "R1 refill must not draw cards for unentered reserve defender -4: {:?}",
        plan.rounds[0].draws
    );
    assert!(
        plan.rounds[1]
            .draws
            .iter()
            .any(|c| c.uid == Some(-4) && c.skill_id == Some(116400141)),
        "R2 refill after Changehero must be able to draw cards for promoted reserve -4: {:?}",
        plan.rounds[1].draws
    );
}

#[test]
fn solve_falls_back_to_longest_solvable_prefix_when_later_round_fails() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(900026102),
                    team_type: Some(2),
                    skill_group1: vec![40110311, 40110312],
                    skill_group2: vec![40110321, 40110322],
                    ex_skill: Some(40110331),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    model_id: Some(900026102),
                    team_type: Some(2),
                    skill_group1: vec![40110311, 40110312],
                    skill_group2: vec![40110321, 40110322],
                    ex_skill: Some(40110331),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-2, 40110311), card(-2, 40110321)],
        ..Default::default()
    };
    let r1 = round_with_merges(
        &[],
        &[],
        &[-4],
        vec![card(-4, 40110312), card(-2, 40110321)],
        &[-2, -4],
        false,
    );
    // R2 requires an impossible 8 sre1 merges for -2 in one round.
    let r2 = round_with_merges(&[], &[-2; 8], &[], vec![], &[-2, -4], true);

    let plan = solve(&fight, &start, &[r1, r2])
        .expect("solver should fall back to solvable R1 prefix when R2 is unsatisfiable");
    assert_eq!(plan.rounds.len(), 1);
    assert!(
        plan.rounds[0].draws.iter().any(|c| c.uid == Some(-4)),
        "R1 prefix plan must still solve the -4 deck merge: {:?}",
        plan.rounds[0].draws
    );
}

#[test]
fn observe_round_does_not_classify_pre_cast_ex_point_as_cleanup_merge() {
    let def_uids: HashSet<i64> = [-1, -2, -3].into_iter().collect();
    let skill_step = |from_uid, act_id, nested| FightStep {
        act_type: Some(sonettobuf::fight_step::ActType::Skill as i32),
        from_id: Some(from_uid),
        to_id: Some(10),
        act_id: Some(act_id),
        act_effect: nested,
        ..Default::default()
    };
    let steps = vec![
        // Defender -2 casts and dies to riposte (removing its cards).
        skill_step(
            -2,
            104331921,
            vec![effect(EffectType::Removeentitycards, -2, 0)],
        ),
        // Defender -1's pre-cast Moxie gain immediately before its skill.
        bare_step(vec![effect(EffectType::Expointchange, -1, 1)]),
        // Defender -1 casts and dies to riposte.
        skill_step(
            -1,
            104331921,
            vec![effect(EffectType::Removeentitycards, -1, 0)],
        ),
        // Defender -3's pre-cast Moxie gain immediately before its skill.
        bare_step(vec![effect(EffectType::Expointchange, -3, 1)]),
        skill_step(-3, 104331921, Vec::new()),
        bare_step(vec![effect(EffectType::Smallroundend, 0, 1)]),
        bare_step(vec![effect(EffectType::Expointchange, -3, 1)]),
        bare_step(vec![effect(EffectType::Clearuniversalcard, 0, 0)]),
    ];

    let obs = observe_round(&steps, &def_uids);
    assert_eq!(obs.dead_before_ai, vec![-2, -1]);
    assert!(
        obs.cleanup_merges.is_empty(),
        "pre-cast ExPointChange before defender SKILL must not be recorded as a cleanup merge: {:?}",
        obs.cleanup_merges
    );
    assert_eq!(obs.sre1_merges, vec![-3]);
}

#[test]
fn observes_and_solves_window_a_pre_ai_refill_merge() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    skill_group1: vec![100, 101],
                    skill_group2: vec![110, 111],
                    ex_skill: Some(199),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    team_type: Some(2),
                    skill_group1: vec![200, 201],
                    skill_group2: vec![210, 211],
                    ex_skill: Some(299),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-2, 199)],
        ..Default::default()
    };
    let dpc2 = ActEffect {
        effect_type: Some(EffectType::Devicepowerclear as i32),
        target_id: Some(0),
        team_type: Some(2),
        ..Default::default()
    };
    let r1 = FightRound {
        fight_step: vec![
            bare_step(vec![effect(EffectType::Smallroundend, 0, 2)]),
            // Defender -3 dies during attacker actions, opening a deficit before Window A.
            bare_step(vec![effect(EffectType::Removeentitycards, -3, 0)]),
            bare_step(vec![dpc2]),
            // Window A batch refill merges a pair for -2 right before -2 casts its ultimate.
            bare_step(vec![effect(EffectType::Expointchange, -2, 1)]),
            FightStep {
                act_type: Some(sonettobuf::fight_step::ActType::Skill as i32),
                from_id: Some(-2),
                to_id: Some(10),
                act_id: Some(199),
                ..Default::default()
            },
            bare_step(vec![effect(EffectType::Smallroundend, 0, 1)]),
            bare_step(vec![effect(EffectType::Clearuniversalcard, 0, 0)]),
            bare_step(vec![effect(EffectType::Carddecknum, 0, 60)]),
        ],
        ai_use_cards: vec![card(-2, 101)],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(-2),
            current_hp: Some(100),
            ..Default::default()
        }],
        is_finish: Some(false),
        ..Default::default()
    };

    let def_uids: HashSet<i64> = [-2, -3].into_iter().collect();
    let ultimates: HashSet<CardKey> = [CardKey {
        uid: -2,
        skill_id: 199,
    }]
    .into_iter()
    .collect();
    let obs = observe_round_with_ultimates(&r1.fight_step, &def_uids, &ultimates);
    assert!(obs.seen_dpc2);
    assert_eq!(obs.dead_before_ai, vec![-3]);
    assert_eq!(obs.pre_ai_refill_merges, vec![-2]);

    let plan = solve(&fight, &start, &[r1]).expect("Window A pre-AI refill merge should solve");
    assert_eq!(plan.opening_hand.len(), DEFENDER_HAND_SIZE);
    assert_eq!(plan.rounds.len(), 1);
    assert!(
        !plan.rounds[0].draws.is_empty(),
        "Window A + Window C draws should be populated"
    );
}

#[test]
fn max_moxie_silent_pre_ai_merge_still_solves_rank_two_card() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(100),
                    current_hp: Some(100),
                    ex_point: Some(5),
                    ex_point_max: Some(5),
                    skill_group1: vec![100, 101],
                    skill_group2: vec![110, 111],
                    ex_skill: Some(199),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    model_id: Some(200),
                    current_hp: Some(100),
                    ex_point: Some(0),
                    ex_point_max: Some(5),
                    skill_group1: vec![200, 201],
                    skill_group2: vec![210, 211],
                    ex_skill: Some(299),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-2, 199)],
        ex_point_info: vec![
            FightExPointInfo {
                uid: Some(-2),
                current_hp: Some(100),
                ex_point: Some(5),
                ..Default::default()
            },
            FightExPointInfo {
                uid: Some(-3),
                current_hp: Some(100),
                ex_point: Some(0),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let dpc2 = ActEffect {
        effect_type: Some(EffectType::Devicepowerclear as i32),
        target_id: Some(0),
        team_type: Some(2),
        ..Default::default()
    };
    let r1 = FightRound {
        fight_step: vec![
            bare_step(vec![effect(EffectType::Smallroundend, 0, 2)]),
            // Defender -3 dies while -2 is at max Moxie (5), so -2's Window A merge emits no EXPOINTCHANGE.
            bare_step(vec![effect(EffectType::Removeentitycards, -3, 0)]),
            bare_step(vec![dpc2]),
            FightStep {
                act_type: Some(sonettobuf::fight_step::ActType::Skill as i32),
                from_id: Some(-2),
                to_id: Some(10),
                act_id: Some(199),
                act_effect: vec![effect(EffectType::Expointchange, -2, -5)],
                ..Default::default()
            },
            bare_step(vec![effect(EffectType::Smallroundend, 0, 1)]),
            bare_step(vec![effect(EffectType::Clearuniversalcard, 0, 0)]),
            bare_step(vec![effect(EffectType::Carddecknum, 0, 60)]),
        ],
        // -2 needs rank-2 card 101 next round, formed silently while capped before casting 199.
        ai_use_cards: vec![card(-2, 101)],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(-2),
            current_hp: Some(100),
            ex_point: Some(0),
            ..Default::default()
        }],
        is_finish: Some(false),
        ..Default::default()
    };

    let plan = solve(&fight, &start, &[r1])
        .expect("silent max-Moxie Window A merge should solve for rank-2 next_ai card");
    assert_eq!(plan.opening_hand.len(), DEFENDER_HAND_SIZE);
    assert_eq!(plan.rounds.len(), 1);
    assert!(!plan.rounds[0].draws.is_empty());
}

#[test]
fn solves_defender_reserve_entry_deferred_sre1_refill_merges() {
    let reserve_4 = FightEntityInfo {
        uid: Some(-4),
        team_type: Some(2),
        current_hp: Some(100),
        ex_point: Some(0),
        ex_point_max: Some(5),
        skill_group1: vec![400, 401],
        skill_group2: vec![410, 411],
        ..Default::default()
    };
    let reserve_5 = FightEntityInfo {
        uid: Some(-5),
        team_type: Some(2),
        current_hp: Some(100),
        ex_point: Some(0),
        ex_point_max: Some(5),
        skill_group1: vec![500, 501],
        skill_group2: vec![510, 511],
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(100),
                    skill_group1: vec![100, 101],
                    skill_group2: vec![110, 111],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(100),
                    skill_group1: vec![200, 201],
                    skill_group2: vec![210, 211],
                    ..Default::default()
                },
            ],
            sub_entitys: vec![reserve_4.clone(), reserve_5.clone()],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![card(-2, 200), card(-2, 210)],
        ..Default::default()
    };
    let dpc2 = ActEffect {
        effect_type: Some(EffectType::Devicepowerclear as i32),
        target_id: Some(0),
        team_type: Some(2),
        ..Default::default()
    };
    let change_hero = |target_id, entity| ActEffect {
        effect_type: Some(EffectType::Changehero as i32),
        target_id: Some(target_id),
        entity: Some(entity),
        ..Default::default()
    };
    let r1 = FightRound {
        fight_step: vec![
            bare_step(vec![effect(EffectType::Smallroundend, 0, 2)]),
            bare_step(vec![effect(EffectType::Removeentitycards, -1, 0)]),
            bare_step(vec![effect(EffectType::Removeentitycards, -2, 0)]),
            bare_step(vec![change_hero(-1, reserve_4), change_hero(-2, reserve_5)]),
            bare_step(vec![dpc2]),
            bare_step(vec![effect(EffectType::Cardinvalid, 0, 1)]),
            bare_step(vec![effect(EffectType::Cardinvalid, 0, 2)]),
            bare_step(vec![effect(EffectType::Smallroundend, 0, 1)]),
            bare_step(vec![
                effect(EffectType::Expointchange, -5, 1),
                effect(EffectType::Expointchange, -5, 1),
            ]),
            bare_step(vec![effect(EffectType::Clearuniversalcard, 0, 0)]),
            bare_step(vec![effect(EffectType::Carddecknum, 0, 60)]),
        ],
        ai_use_cards: vec![card(-5, 511), card(-5, 511)],
        ex_point_info: vec![
            FightExPointInfo {
                uid: Some(-4),
                current_hp: Some(100),
                ex_point: Some(0),
                ..Default::default()
            },
            FightExPointInfo {
                uid: Some(-5),
                current_hp: Some(100),
                ex_point: Some(2),
                ..Default::default()
            },
        ],
        is_finish: Some(false),
        ..Default::default()
    };

    let plan = solve(&fight, &start, &[r1])
        .expect("CHANGEHERO reserve entry should solve deferred post-SMALLROUNDEND(1) merges");
    assert_eq!(plan.opening_hand.len(), DEFENDER_HAND_SIZE);
    assert_eq!(plan.rounds.len(), 1);
    assert!(plan.rounds[0].draws.len() >= DEFENDER_HAND_SIZE);
}

#[test]
fn solves_two_distinct_sre1_merges_with_multi_sandwich_opening() {
    let entity = |uid: i64| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        skill_group1: vec![901400211, 901400212],
        skill_group2: vec![901400221, 901400222],
        ex_skill: Some(901400231),
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-2), entity(-3), entity(-4), entity(-5)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = FightRound {
        ai_use_cards: vec![
            card(-3, 901400221),
            card(-4, 901400211),
            card(-5, 901400211),
            card(-3, 901400211),
        ],
        ..Default::default()
    };
    let r1 = FightRound {
        fight_step: vec![
            bare_step(vec![effect(EffectType::Smallroundend, 0, 2)]),
            bare_step(vec![effect(EffectType::Smallroundend, 0, 1)]),
            bare_step(vec![
                effect(EffectType::Expointchange, -4, 1),
                effect(EffectType::Expointchange, -2, 1),
            ]),
            bare_step(vec![effect(EffectType::Clearuniversalcard, 0, 0)]),
            bare_step(vec![effect(EffectType::Carddecknum, 0, 57)]),
        ],
        ai_use_cards: vec![
            card(-4, 901400222),
            card(-2, 901400222),
            card(-2, 901400211),
            card(-2, 901400221),
        ],
        ex_point_info: vec![
            FightExPointInfo {
                uid: Some(-2),
                current_hp: Some(100),
                ex_point: Some(1),
                ..Default::default()
            },
            FightExPointInfo {
                uid: Some(-3),
                current_hp: Some(100),
                ex_point: Some(2),
                ..Default::default()
            },
            FightExPointInfo {
                uid: Some(-4),
                current_hp: Some(100),
                ex_point: Some(2),
                ..Default::default()
            },
            FightExPointInfo {
                uid: Some(-5),
                current_hp: Some(100),
                ex_point: Some(1),
                ..Default::default()
            },
        ],
        is_finish: Some(false),
        ..Default::default()
    };

    let plan = solve(&fight, &start, &[r1])
        .expect("two distinct R1 sre1 merges should be solved via multi-sandwich opening");
    assert_eq!(plan.opening_hand.len(), DEFENDER_HAND_SIZE);
    assert_eq!(plan.rounds.len(), 1);
}
