use super::*;

#[test]
fn drawing_ordered_spellbox_stock_does_not_roll_again() {
    use crate::engine::manager::card::CardDeckRankUpRange;

    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![30650211, 30650212, 30650213],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: Vec::new(),
            draw_pile: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(30650211),
                ..Default::default()
            }],
            deck_num: 1,
        }))
        .unwrap();
    managers
        .execute_card(CardCommand::RankUpDeckRange(CardDeckRankUpRange {
            origin: CARD_PLAY_ORIGIN,
            from: 1,
            to: 1,
            rank_delta: 1,
            draw_order: Vec::new(),
        }))
        .unwrap();
    let mut determinism = RoundDeterminism::with_seed(41);
    let mut without_draw = determinism.clone();
    run_post_action_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
        1,
        1,
    )
    .unwrap();
    assert_eq!(managers.card.hand()[0].skill_id, Some(30650212));
    assert_eq!(
        [0; 4].map(|_| determinism.card_random_index(128)),
        [0; 4].map(|_| without_draw.card_random_index(128)),
    );
}

#[test]
fn post_action_refill_preserves_replacements_and_fills_normal_capacity() {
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
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let mut free = card(200);
    free.extra_infos.push(sonettobuf::CardExtraInfo {
        key: Some(8),
        values: vec!["Free".to_owned()],
    });
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                card(100),
                free,
                card(101),
                card(102),
                card(103),
                card(104),
                card(105),
                card(106),
            ],
            draw_pile: vec![card(300), card(301)],
            deck_num: 2,
        }))
        .unwrap();
    for _ in 0..2 {
        managers
            .execute_card(CardCommand::Play(CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: 0,
                target_uid: None,
                chosen_skill_id: None,
                choice: None,
                recorded_skill: None,
            }))
            .unwrap();
    }
    managers.card.record_action_point_use(1, true);
    let refill_slots = RefillSlots::capture(&managers, &pool);
    assert_eq!(refill_slots.replacements(&managers), 1);
    let card_mechanic = crate::engine::mechanic::card::CardMechanic;
    let reduced_base = card_mechanic.refill_limit(5, &managers, &pool);
    assert_eq!(
        refill_slots
            .plan(&fight, &managers, &pool, &reduced_base)
            .hand_size,
        7
    );
    let normal = card_mechanic.refill_limit(8, &managers, &pool);
    let target = refill_slots
        .plan(&fight, &managers, &pool, &normal)
        .hand_size;
    assert_eq!(target, 8);

    run_post_action_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        target,
        1,
    )
    .unwrap();

    assert_eq!(managers.card.hand().len(), 8);
    assert_eq!(managers.card.refilled().len(), 2);
}

#[test]
fn post_action_refill_does_not_replace_temporary_action_cards() {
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
    let mut temporary = CardInfo {
        uid: Some(10),
        skill_id: Some(200),
        temp_card: Some(true),
        ..Default::default()
    };
    temporary.card_type = Some(6);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                },
                temporary,
            ],
            draw_pile: Vec::new(),
            deck_num: 0,
        }))
        .unwrap();
    for _ in 0..2 {
        managers
            .execute_card(CardCommand::Play(CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: 0,
                target_uid: None,
                chosen_skill_id: None,
                choice: None,
                recorded_skill: None,
            }))
            .unwrap();
    }
    managers.card.record_action_point_use(1, true);
    managers.card.record_action_point_use(2, true);

    let pool = TargetPool::from_fight(&fight);
    assert_eq!(
        RefillSlots::capture(&managers, &pool).replacements(&managers),
        1
    );
}

#[test]
fn post_action_refill_keeps_the_recorded_ultimate_waiver() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3128),
                current_hp: Some(100),
                ex_point: Some(5),
                ex_skill: Some(31280131),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31280116),
                    from_uid: Some(10),
                    count: Some(1),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(31280131),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 0,
        }))
        .unwrap();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31280131], []);

    run_player_action_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [CardPlay {
            origin: CARD_PLAY_ORIGIN,
            hand_index: 0,
            target_uid: Some(-1),
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    assert!(managers.buff.snapshot(10, 20).is_none());
    assert!(!managers.card.played()[0].uses_action_point);
    assert_eq!(
        RefillSlots::capture(&managers, &pool).replacements(&managers),
        0
    );
}

#[test]
fn ai_hand_refill_awards_composition_moxie_from_real_deck_merges() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    ex_point: Some(0),
                    skill_group1: vec![100, 101],
                    skill_group2: vec![110, 111],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    current_hp: Some(100),
                    ex_point: Some(3),
                    skill_group1: vec![200, 201, 202],
                    skill_group2: vec![210, 211],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::DealAiHand(
            crate::engine::manager::card::CardDealAiHand {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "OpeningAiHand"),
                },
                cards: vec![
                    CardInfo {
                        uid: Some(-3),
                        skill_id: Some(201),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(110),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-3),
                        skill_id: Some(210),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(110),
                        ..Default::default()
                    },
                ],
            },
        ))
        .unwrap();

    let mut determinism = RoundDeterminism::default();
    // Deficit is 4 (8 - 4). Batch-draw inserts each draw at index 0 before composing once:
    // [(-2, 100), (-2, 100), (-3, 200), (-3, 200), (-3, 201), (-2, 110), (-3, 210), (-2, 110)]
    // Left-to-right compose produces:
    //   (-2, 100)+(-2, 100) => (-2, 101) (+1 Moxie to -2)
    //   (-3, 200)+(-3, 200) => (-3, 201) (+1 Moxie to -3)
    //   (-3, 201)+(-3, 201) => (-3, 202) (+1 Moxie to -3)
    // leaving 8 - 3 = 5 cards without re-drawing after composition.
    determinism.replace_ai_card_draws([
        CardInfo {
            uid: Some(-3),
            skill_id: Some(200),
            ..Default::default()
        },
        CardInfo {
            uid: Some(-3),
            skill_id: Some(200),
            ..Default::default()
        },
        CardInfo {
            uid: Some(-2),
            skill_id: Some(100),
            ..Default::default()
        },
        CardInfo {
            uid: Some(-2),
            skill_id: Some(100),
            ..Default::default()
        },
    ]);

    let result = run_ai_hand_refill(
        &fight,
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-2), 1);
    assert_eq!(managers.ex_point.get(-3), 5);
    assert_eq!(
        managers.card.ai_hand_len(),
        crate::engine::manager::card::DEFENDER_HAND_SIZE - 3
    );
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(
        steps
            .iter()
            .map(|step| step.act_effect[0].target_id)
            .collect::<Vec<_>>(),
        vec![Some(-2), Some(-3)]
    );
    assert_eq!(steps[0].act_effect.len(), 1);
    assert_eq!(steps[1].act_effect.len(), 2);
    assert!(
        steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .all(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
                    && effect.effect_num == Some(1)
            })
    );
}

#[test]
fn registered_summoned_defender_composes_in_ai_hand_refill() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(100),
                ex_point: Some(0),
                skill_group1: vec![100, 101],
                skill_group2: vec![110, 111],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let summon = FightEntityInfo {
        uid: Some(-9),
        team_type: Some(2),
        current_hp: Some(100),
        ex_point: Some(0),
        skill_group1: vec![900, 901],
        ..Default::default()
    };
    managers.register_entity(&summon);
    let pool = TargetPool::from_fight(&fight);
    managers
        .execute_card(CardCommand::DealAiHand(
            crate::engine::manager::card::CardDealAiHand {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "OpeningAiHand"),
                },
                cards: vec![
                    CardInfo {
                        uid: Some(-9),
                        skill_id: Some(900),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(110),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(100),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(110),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(100),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(110),
                        ..Default::default()
                    },
                ],
            },
        ))
        .unwrap();

    let mut determinism = RoundDeterminism::default();
    determinism.replace_ai_card_draws([
        CardInfo {
            uid: Some(-9),
            skill_id: Some(900),
            ..Default::default()
        },
        CardInfo {
            uid: Some(-2),
            skill_id: Some(100),
            ..Default::default()
        },
    ]);

    run_ai_hand_refill(
        &fight,
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-9), 1);
    assert_eq!(
        managers.card.ai_hand_len(),
        crate::engine::manager::card::DEFENDER_HAND_SIZE - 1
    );
}

#[test]
fn ai_hand_refill_batch_preserves_committed_slot_for_window_a() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(100),
                ex_point: Some(0),
                skill_group1: vec![100, 101],
                skill_group2: vec![110, 111],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "OpeningAiHand"),
    };
    managers
        .execute_card(CardCommand::DealAiHand(
            crate::engine::manager::card::CardDealAiHand {
                origin,
                cards: vec![
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(100),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(110),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(100),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(110),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(100),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(110),
                        ..Default::default()
                    },
                ],
            },
        ))
        .unwrap();
    // Commit slot 0 ((-2, 100)) as planned AI action before Window A batch refill.
    managers
        .execute_card(CardCommand::RefreshAiQueue(
            crate::engine::manager::card::CardRefreshAiQueue {
                origin,
                cards: vec![CardInfo {
                    uid: Some(-2),
                    skill_id: Some(100),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();
    managers
        .execute_card(CardCommand::CommitAiQueueSlots(
            crate::engine::manager::card::CardCommitAiQueueSlots {
                origin,
                indices: vec![Some(0)],
            },
        ))
        .unwrap();

    let mut determinism = RoundDeterminism::default();
    // Window A deficit is 2: drawing (-2, 100) then (-2, 110) places (-2, 100) adjacent to
    // committed slot 0 ((-2, 100)), composing them into (-2, 101) while keeping the committed
    // instance tracked.
    determinism.replace_ai_card_draws([
        CardInfo {
            uid: Some(-2),
            skill_id: Some(100),
            ..Default::default()
        },
        CardInfo {
            uid: Some(-2),
            skill_id: Some(110),
            ..Default::default()
        },
    ]);

    run_ai_hand_refill(
        &fight,
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-2), 1);
    assert_eq!(
        managers.card.ai_hand_len(),
        crate::engine::manager::card::DEFENDER_HAND_SIZE - 1
    );
    // Consuming the committed AI action and settling at SMALLROUNDEND(1) removes the merged
    // committed card (-2, 101), bringing the two (-2, 110) cards together to compose into
    // (-2, 111) and leaving 5 cards.
    managers
        .execute_card(CardCommand::ConsumeAiQueueHead(
            crate::engine::manager::card::CardConsumeAiQueueHead {
                origin,
                owner_uid: -2,
            },
        ))
        .unwrap();
    let settled = managers
        .execute_card(CardCommand::SettleAiPlayedCards(
            crate::engine::manager::card::CardSettleAiPlayedCards {
                origin,
                defeated: std::sync::Arc::from([]),
            },
        ))
        .unwrap();
    assert_eq!(settled.composed_owners, vec![-2]);
    assert_eq!(managers.card.ai_hand_len(), 5);
}

#[test]
fn round_refill_commits_draw_compose_moxie_and_deck_count_in_order() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(0),
                skill_group1: vec![100, 101],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let candidate = CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(100),
                ..Default::default()
            }],
            draw_pile: vec![candidate.clone(), candidate.clone()],
            deck_num: 16,
        }))
        .unwrap();

    let mut result = run_round_deal(1);
    append(
        &mut result,
        run_round_refill(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            2,
            1,
        )
        .unwrap(),
    );

    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![101, 100]
    );
    assert_eq!(managers.card.deck_num(), 14);
    assert_eq!(
        managers
            .card
            .refilled()
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![100, 100]
    );
    assert_eq!(managers.ex_point.get(10), 1);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let effects = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter_map(|effect| effect.effect_type)
        .collect::<Vec<_>>();
    let ex_point = sonettobuf::effect_type_enum::EffectType::Expointchange as i32;

    let compose = sonettobuf::effect_type_enum::EffectType::Cardscompose as i32;
    let deck = sonettobuf::effect_type_enum::EffectType::Carddecknum as i32;
    assert!(
        effects.iter().position(|effect| *effect == ex_point)
            < effects.iter().position(|effect| *effect == compose)
    );
    assert_eq!(effects.last(), Some(&deck));
    assert_eq!(
        effects.iter().filter(|effect| **effect == compose).count(),
        1
    );
    assert!(steps.iter().any(|step| {
        step.act_effect
            .iter()
            .filter_map(|effect| effect.effect_type)
            .eq([ex_point, compose, deck])
    }));
}

#[test]
fn round_refill_keeps_device_weights_available_after_draw() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3145),
                current_hp: Some(100),
                skill_group1: vec![31450111],
                skill_group2: vec![31450121],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let device = CardInfo {
        uid: Some(10),
        hero_id: Some(3145),
        skill_id: Some(31446062),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: Vec::new(),
            draw_pile: vec![device.clone()],
            deck_num: 0,
        }))
        .unwrap();
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_card_draws(vec![device.clone()]);

    run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
        1,
        1,
    )
    .unwrap();

    assert_eq!(managers.card.hand(), std::slice::from_ref(&device));
    assert_eq!(managers.card.draw_pile(), &[device]);
    assert_eq!(managers.card.deck_num(), 0);
}

#[test]
fn overflow_bank_replenishes_only_after_actions_in_buff_owned_wire_order() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3127),
                current_hp: Some(100),
                ex_point: Some(4),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31270400),
                    from_uid: Some(10),
                    act_common_params: Some("806#1".to_owned()),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    run_round_start_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        0,
        1,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 4);
    assert_eq!(
        managers
            .buff
            .snapshot(10, 20)
            .unwrap()
            .act_common_params
            .as_deref(),
        Some("806#1")
    );

    run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        0,
        1,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 4);
    assert_eq!(
        managers
            .buff
            .snapshot(10, 20)
            .unwrap()
            .act_common_params
            .as_deref(),
        Some("806#1")
    );

    let mut result = run_post_action_refill_settlement(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();
    append(&mut result, run_round_deal(1));

    assert_eq!(managers.ex_point.get(10), 5);
    assert_eq!(
        managers
            .buff
            .snapshot(10, 20)
            .unwrap()
            .act_common_params
            .as_deref(),
        Some("806#0")
    );
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let effects = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .collect::<Vec<_>>();
    let release_index = effects
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(31270400))
        })
        .unwrap();
    let release = effects[release_index].fight_step.as_ref().unwrap();
    assert_eq!(
        release
            .act_effect
            .iter()
            .map(|effect| (effect.effect_type, effect.effect_num))
            .collect::<Vec<_>>(),
        vec![
            (
                Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32),
                Some(1)
            ),
            (
                Some(sonettobuf::effect_type_enum::EffectType::Expointoverflowbank as i32),
                Some(-1)
            )
        ]
    );
    let marker = &release.act_effect[1];
    let snapshot = marker.buff.as_ref().expect("bank marker carries state");
    assert_eq!(snapshot.buff_id, Some(31270400));
    assert_eq!(snapshot.act_common_params.as_deref(), Some("806#0"));
    let deal_index = effects
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Dealcard2 as i32)
        })
        .unwrap();
    assert!(release_index < deal_index);
}

#[test]
fn full_hand_still_persists_a_temporary_device_card() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: std::iter::once(CardInfo {
                uid: Some(10),
                skill_id: Some(31490211),
                temp_card: Some(true),
                ..Default::default()
            })
            .chain((100..104).map(|skill_id| CardInfo {
                uid: Some(10),
                skill_id: Some(skill_id),
                ..Default::default()
            }))
            .collect(),
            draw_pile: Vec::new(),
            deck_num: 0,
        }))
        .unwrap();

    run_device_card_persistence(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(managers.card.hand().len(), 5);
    assert_eq!(managers.card.hand()[0].temp_card, Some(false));
}

#[test]
fn round_refill_recycles_an_exhausted_draw_pile_and_finishes_the_hand() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(1000),
                current_hp: Some(100),
                ex_point: Some(5),
                ex_skill: Some(900),
                skill_group1: vec![100],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let precast = crate::engine::manager::card::precast_card(10, 800);
    let normal = card(100);
    let device = card(31490201);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![precast],
            draw_pile: vec![normal.clone(), device.clone()],
            deck_num: 1,
        }))
        .unwrap();
    let ultimate = card(900);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_card_draws(vec![normal, device, ultimate, card(100)]);

    let result = run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
        4,
        1,
    )
    .unwrap();

    assert_eq!(managers.card.normal_hand_len(), 4);
    assert_eq!(managers.card.hand().len(), 5);
    assert_eq!(managers.card.deck_num(), 0);
    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter(|card| card.temp_card.unwrap_or_default())
            .count(),
        1
    );
    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter(|card| card.skill_id == Some(900))
            .count(),
        1
    );
    let deck = sonettobuf::effect_type_enum::EffectType::Carddecknum as i32;
    assert_eq!(
        crate::engine::packet::timeline::project_test(&result.frames)
            .unwrap()
            .iter()
            .flat_map(|step| &step.act_effect)
            .filter(|effect| effect.effect_type == Some(deck))
            .filter_map(|effect| effect.effect_num)
            .collect::<Vec<_>>(),
        vec![1, 0]
    );
}

#[test]
fn temporary_device_card_occupies_a_refill_slot() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                current_hp: Some(100),
                skill_group1: vec![100],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let device = CardInfo {
        temp_card: Some(true),
        ..card(31490211)
    };
    let first = card(100);
    let second = card(200);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![device.clone()],
            draw_pile: vec![first.clone(), second.clone()],
            deck_num: 2,
        }))
        .unwrap();
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_card_draws(vec![first.clone(), second]);

    run_device_card_persistence(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
        2,
        1,
    )
    .unwrap();

    assert_eq!(
        managers.card.hand(),
        &[
            CardInfo {
                temp_card: Some(false),
                ..device
            },
            first,
        ]
    );
}

#[test]
fn round_refill_does_not_grant_composition_moxie_to_a_special_resource() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(0),
                ex_point_type: Some(
                    crate::engine::manager::ex_point::ExPointKind::Adrenaline.as_wire(),
                ),
                skill_group1: vec![100, 101],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card.clone()],
            draw_pile: vec![card.clone(), card],
            deck_num: 16,
        }))
        .unwrap();

    let result = run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        2,
        1,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 0);
    let compose = sonettobuf::effect_type_enum::EffectType::Cardscompose as i32;
    assert!(
        crate::engine::packet::timeline::project_test(&result.frames)
            .unwrap()
            .iter()
            .flat_map(|step| &step.act_effect)
            .any(|effect| effect.effect_type == Some(compose))
    );
}

#[test]
fn round_refill_owns_the_final_deck_count_without_a_draw() {
    init_config();
    let fight = Fight::default();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.card.set_deck_num(30);

    let result = run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        0,
        1,
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(
        steps[0].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Carddecknum as i32)
    );
    assert_eq!(steps[0].act_effect[0].effect_num, Some(30));
}

#[test]
fn round_refill_uses_one_normal_slot_for_a_unique_ultimate() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(1000),
                current_hp: Some(100),
                ex_point: Some(5),
                ex_skill: Some(900),
                skill_group1: vec![100],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let candidate = CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        ..Default::default()
    };
    let precast = crate::engine::manager::card::precast_card(10, 800);

    let mut managers = BattleManagers::seeded(&fight);
    managers.card = crate::engine::manager::card::CardManager::with_draw_pile(
        vec![candidate.clone(), precast.clone()],
        vec![candidate.clone()],
    );
    managers.card.set_deck_num(16);
    run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        2,
        1,
    )
    .unwrap();

    assert_eq!(
        crate::engine::mechanic::card::CardMechanic.refill_hand_len(&managers, &pool),
        2
    );
    assert_eq!(managers.card.hand().len(), 3);
    assert_eq!(managers.card.deck_num(), 16);
    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter(|card| card.skill_id == Some(900))
            .count(),
        1
    );

    let ultimate = CardInfo {
        uid: Some(10),
        skill_id: Some(900),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.card = crate::engine::manager::card::CardManager::with_draw_pile(
        vec![ultimate, precast.clone()],
        vec![candidate.clone(), candidate.clone()],
    );
    run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        2,
        1,
    )
    .unwrap();

    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter(|card| card.skill_id == Some(900))
            .count(),
        1
    );
    assert_eq!(
        crate::engine::mechanic::card::CardMechanic.refill_hand_len(&managers, &pool),
        2
    );

    let ultimate = CardInfo {
        uid: Some(10),
        skill_id: Some(900),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.card = crate::engine::manager::card::CardManager::with_draw_pile(
        vec![ultimate.clone(), precast],
        vec![candidate.clone(), candidate.clone()],
    );
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_card_draws(vec![ultimate, candidate]);
    run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
        2,
        1,
    )
    .unwrap();

    assert_eq!(
        crate::engine::mechanic::card::CardMechanic.refill_hand_len(&managers, &pool),
        2
    );
    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter(|card| card.skill_id == Some(900))
            .count(),
        1
    );
}

#[test]
fn round_start_refill_waits_for_a_deficit_before_adding_a_newly_ready_ultimate() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(1000),
                current_hp: Some(100),
                ex_point: Some(4),
                ex_skill: Some(900),
                skill_group1: vec![100],
                passive_skill: vec![40],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.card = crate::engine::manager::card::CardManager::new(vec![CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        ..Default::default()
    }]);
    let mut catalog = SkillEffectCatalog::default();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot],
    });
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_card_draws(vec![CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        ..Default::default()
    }]);

    let (_, next_round, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[],
        1,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 5);
    assert!(determinism.has_queued_card_draw());
    let cards = next_round
        .frames
        .iter()
        .flat_map(|frame| &frame.items)
        .find_map(|item| match item {
            FrameItem::Cue(RoundCue::NextRoundCards { cards, .. }) => Some(cards),
            FrameItem::Change(_) | FrameItem::Child(_) | FrameItem::Cue(_) => None,
        })
        .expect("round start emits the next hand");
    assert_eq!(
        cards
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![100]
    );
}

#[test]
fn round_start_deals_ready_exempt_ultimate_before_ordinary_draw() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3140),
                current_hp: Some(100),
                ex_point: Some(4),
                ex_skill: Some(31402141),
                expoint_max_add: Some(-1),
                buffs: [31400000, 31400010]
                    .into_iter()
                    .enumerate()
                    .map(|(index, buff_id)| sonettobuf::BuffInfo {
                        uid: Some(index as i64 + 20),
                        buff_id: Some(buff_id),
                        from_uid: Some(10),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: Vec::new(),
            draw_pile: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(31402111),
                ..Default::default()
            }],
            deck_num: 1,
        }))
        .unwrap();
    run_round_start_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        1,
        1,
    )
    .unwrap();

    let skills = |cards: &[CardInfo]| {
        cards
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>()
    };
    assert_eq!(skills(managers.card.hand()), vec![31402141, 31402111]);
    assert_eq!(skills(managers.card.refilled()), vec![31402141, 31402111]);
    assert_eq!(managers.card.deck_num(), 0);
}

#[test]
fn chained_refill_composition_emits_one_compose_cue_and_grants_moxie_per_merge() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(0),
                skill_group1: vec![100, 101, 102],
                skill_group2: vec![200, 201, 202],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card(101), card(100)],
            draw_pile: vec![card(100), card(200), card(201)],
            deck_num: 10,
        }))
        .unwrap();
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_card_draws(vec![card(100), card(200), card(201)]);

    let result = run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
        3,
        1,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 2);
    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![102, 200, 201]
    );
    let compose = sonettobuf::effect_type_enum::EffectType::Cardscompose as i32;
    let compose_count = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter(|effect| effect.effect_type == Some(compose))
        .count();
    assert_eq!(compose_count, 1);
}

#[test]
fn after_ai_round_end_with_ai_refill_emits_reserve_merges_between_sre1_and_clear() {
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(0),
                    ex_point: Some(0),
                    skill_group1: vec![100, 101],
                    skill_group2: vec![110, 111],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-5),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(100),
                    ex_point: Some(0),
                    ex_point_max: Some(5),
                    skill_group1: vec![500, 501],
                    skill_group2: vec![510, 511],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    managers
        .execute_card(CardCommand::DealAiHand(
            crate::engine::manager::card::CardDealAiHand {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiDeal"),
                },
                cards: vec![card(-2, 100)],
            },
        ))
        .unwrap();
    managers
        .execute_card(CardCommand::SetAiQueue(CardSetAiQueue {
            origin: CommandOrigin {
                domain: RuleDomain::Lifecycle,
                key: DefinitionKey::new(0, "TestAiQueue"),
            },
            cards: vec![card(-2, 100)],
        }))
        .unwrap();
    let mut determinism = RoundDeterminism::default();
    determinism.replace_ai_card_draws([
        card(-5, 500),
        card(-5, 500),
        card(-5, 510),
        card(-5, 500),
        card(-5, 500),
        card(-5, 510),
        card(-5, 500),
        card(-5, 510),
    ]);

    let result = run_after_ai_round_end_with_ai_refill(
        &fight,
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-5), 2);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let sre1_idx = steps
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Smallroundend as i32)
                    && effect.effect_num == Some(1)
            })
        })
        .expect("SMALLROUNDEND(1) step");
    let merge_idx = steps
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
                    && effect.target_id == Some(-5)
            })
        })
        .expect("deferred reserve refill EXPOINTCHANGE step");
    let clear_idx = steps
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Clearuniversalcard as i32)
            })
        })
        .expect("CLEARUNIVERSALCARD step");
    assert!(sre1_idx < merge_idx && merge_idx < clear_idx);
    assert_eq!(steps[merge_idx].act_effect.len(), 2);
}

#[test]
fn ai_played_card_settlement_groups_distinct_owner_merge_moxie_in_one_step() {
    init_config();
    let defender = |uid: i64| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(100),
        ex_point: Some(0),
        ex_point_max: Some(5),
        skill_group1: vec![100, 101],
        skill_group2: vec![110, 111],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![defender(-2), defender(-3), defender(-4)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = |uid: i64, skill_id: i32| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestAiSettlement"),
    };
    // Sandwiches: (-4, 110), (-3, 100)*, (-4, 110), (-2, 110), (-3, 110)*, (-2, 110)
    managers
        .execute_card(CardCommand::DealAiHand(
            crate::engine::manager::card::CardDealAiHand {
                origin,
                cards: vec![
                    card(-4, 110),
                    card(-3, 100),
                    card(-4, 110),
                    card(-2, 110),
                    card(-3, 110),
                    card(-2, 110),
                ],
            },
        ))
        .unwrap();
    managers
        .execute_card(CardCommand::RefreshAiQueue(
            crate::engine::manager::card::CardRefreshAiQueue {
                origin,
                cards: vec![card(-3, 100), card(-3, 110)],
            },
        ))
        .unwrap();
    managers
        .execute_card(CardCommand::CommitAiQueueSlots(
            crate::engine::manager::card::CardCommitAiQueueSlots {
                origin,
                indices: vec![Some(1), Some(4)],
            },
        ))
        .unwrap();
    for _ in 0..2 {
        managers
            .execute_card(CardCommand::ConsumeAiQueueHead(
                crate::engine::manager::card::CardConsumeAiQueueHead {
                    origin,
                    owner_uid: -3,
                },
            ))
            .unwrap();
    }

    let mut determinism = RoundDeterminism::default();
    let result = crate::engine::runtime::schedule::run_after_ai_round_end(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(
        (managers.ex_point.get(-4), managers.ex_point.get(-2)),
        (1, 1)
    );
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let merge_steps: Vec<_> = steps
        .iter()
        .filter(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
            })
        })
        .collect();
    assert_eq!(merge_steps.len(), 1);
    let targets: Vec<_> = merge_steps[0]
        .act_effect
        .iter()
        .map(|effect| (effect.target_id, effect.effect_num))
        .collect();
    assert_eq!(targets, vec![(Some(-4), Some(1)), (Some(-2), Some(1))]);
}
