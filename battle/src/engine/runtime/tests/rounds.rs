use super::*;

#[test]
fn conduit_inherits_the_rounds_selected_enemy() {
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
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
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
    let commands = vec![
        crate::engine::round::command::RoundCommand::PlayCard {
            card_index: 0,
            target_uid: Some(-3),
            chosen_skill_id: None,
            recorded_skill: None,
        },
        crate::engine::round::command::RoundCommand::PlayCard {
            card_index: 1,
            target_uid: Some(10),
            chosen_skill_id: None,
            recorded_skill: None,
        },
        crate::engine::round::command::RoundCommand::UseAssistBoss {
            skill_id: 1,
            target_uid: Some(-1),
        },
    ];

    assert_eq!(
        crate::engine::runtime::round::selected_enemy_target(
            &commands,
            &crate::engine::skill::target::TargetPool::from_fight(&fight),
        ),
        Some(-1)
    );
}

#[test]
fn destination_begin_round_owns_the_round_transition_and_reply_buckets() {
    crate::test_support::init_config();
    let fight = Fight {
        cur_round: Some(1),
        version: Some(6),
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
    let mut runtime = runtime(fight);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(round.cur_round, Some(2));
    assert_eq!(runtime.fight.cur_round, Some(2));
    assert!(round.fight_step.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Smallroundend as i32)
        })
    }));
    assert_eq!(
        round.next_round_begin_step[0].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Dealcard1 as i32)
    );
    assert_eq!(
        round
            .next_round_begin_step
            .last()
            .unwrap()
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            sonettobuf::effect_type_enum::EffectType::Cardspush as i32,
            sonettobuf::effect_type_enum::EffectType::Carddecknum as i32,
        ]
    );
}

#[test]
fn disposable_round_candidate_matches_transactional_advance() {
    crate::test_support::init_config();
    let fight = Fight {
        cur_round: Some(1),
        version: Some(7),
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
    let request = BeginRoundRequest::default();
    let mut transactional = runtime(fight.clone());
    let mut candidate = runtime(fight);

    let expected = transactional.advance_round(request.clone()).unwrap();
    let actual = candidate.advance_round_candidate(request).unwrap();

    assert_eq!(actual, expected);
    assert_eq!(candidate.reconnect_state(), transactional.reconnect_state());
}

#[test]
fn advance_round_discards_state_after_round_processing_fails() {
    crate::test_support::init_config();
    let fight = Fight {
        battle_id: Some(77),
        cur_round: Some(1),
        version: Some(7),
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
    let mut runtime = runtime(fight);
    let before = format!("{runtime:?}");

    let request = BeginRoundRequest {
        opers: vec![BeginRoundOper {
            oper_type: Some(crate::engine::manager::card::CardOpType::PlayCard.id()),
            param1: Some(0),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut candidate = runtime.clone();
    let error = candidate
        .advance_round_candidate(request.clone())
        .unwrap_err();
    assert!(error.contains("InvalidPlayIndex"), "{error}");
    assert_eq!(candidate.current_round(), 2);

    assert_eq!(runtime.advance_round(request).unwrap_err(), error);
    assert_eq!(format!("{runtime:?}"), before);
}

#[test]
fn enabled_impromptu_gauge_without_tag_keeps_the_generic_card_clear() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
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
    let mut runtime = runtime(fight);
    let origin = crate::engine::skill::buff_act::configured_command_origin(
        875,
        crate::engine::skill::buff_act::registry::BuffActKind::EmitterTag,
    )
    .unwrap();
    runtime
        .managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            origin,
            crate::engine::mechanic::impromptu::inspiration_key(
                crate::engine::manager::emitter::UID,
            ),
            crate::engine::manager::gauge::GaugeOperation::Enable { max: None },
        ))
        .unwrap();
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![CardInfo {
                    energy: Some(2),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 1,
            },
        ))
        .unwrap();

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(runtime.managers.card.hand()[0].energy, Some(0));
    assert!(
        round
            .before_cards2
            .iter()
            .chain(&round.team_a_cards2)
            .all(|card| card.energy == Some(0))
    );
    assert_eq!(
        round
            .fight_step
            .iter()
            .flat_map(|step| &step.act_effect)
            .filter(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Allocatecardenergy as i32)
                    && effect.effect_num1 == Some(0)
            })
            .count(),
        1
    );
}

#[test]
fn client_conduit_selection_projects_two_top_level_confirmations_before_actions() {
    crate::test_support::init_config();
    let entity = |uid, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(100_000),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 3149), entity(12, 3149)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1001)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![
                    CardInfo {
                        uid: Some(10),
                        skill_id: Some(31446011),
                        temp_card: Some(false),
                        card_type: Some(0),
                        hero_id: Some(3149),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(11),
                        energy: Some(3),
                        ..Default::default()
                    },
                ],
                draw_pile: Vec::new(),
                deck_num: 1,
            },
        ))
        .unwrap();
    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(crate::engine::manager::card::CardOpType::PlayCard as i32),
                param1: Some(1),
                ..Default::default()
            }],
            devices_opers: vec![
                sonettobuf::FightDeviceOper {
                    uid: Some(10),
                    index: Some(1),
                },
                sonettobuf::FightDeviceOper {
                    uid: Some(12),
                    index: Some(2),
                },
            ],
            ..Default::default()
        })
        .unwrap();

    let selection_effects = round
        .fight_step
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Deviceskillindex as i32)
        })
        .collect::<Vec<_>>();

    assert_eq!(selection_effects.len(), 4);
    assert_eq!(selection_effects[0], selection_effects[2]);
    assert_eq!(selection_effects[1], selection_effects[3]);
    let effect = selection_effects[0];
    assert_eq!(effect.target_id, Some(10));
    assert_eq!(effect.effect_num, Some(1));
    assert_eq!(effect.team_type, Some(1));
    assert_eq!(effect.config_effect, Some(0));
    assert_eq!(selection_effects[1].target_id, Some(12));
    assert_eq!(selection_effects[1].effect_num, Some(2));
    let use_cards = &round.fight_step[0].act_effect[0].card_info_list;
    assert_eq!(use_cards.len(), 2);
    assert_eq!(use_cards[0].uid, Some(10));
    assert_eq!(use_cards[0].skill_id, Some(31446011));
    for card in &use_cards[1..] {
        assert_eq!(card.uid, Some(0));
        assert_eq!(card.skill_id, Some(0));
        assert_eq!(card.hero_id, Some(0));
        assert_eq!(
            card.card_type,
            Some(sonettobuf::card_info::CardType::Device as i32)
        );
    }
    assert_eq!(
        round.fight_step[0]
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            sonettobuf::effect_type_enum::EffectType::Usecards as i32,
            sonettobuf::effect_type_enum::EffectType::Cardspush as i32,
            sonettobuf::effect_type_enum::EffectType::Carddecknum as i32,
        ]
    );
    for step in &round.fight_step[1..=2] {
        assert_eq!(step.act_effect.len(), 2);
        assert_eq!(&step.act_effect[0], effect);
    }
    let card_action_index = round
        .fight_step
        .iter()
        .position(|step| step.act_id == Some(31446011))
        .expect("the selected device card is played");
    assert!(card_action_index > 2);
    let conduit_stop_index = round
        .fight_step
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Devicerunning as i32)
                    && effect.effect_num == Some(0)
            })
        })
        .expect("Conduit stop is projected");
    let clear_indices = round
        .fight_step
        .iter()
        .enumerate()
        .filter(|(_, step)| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Allocatecardenergy as i32)
                    && effect.effect_num1 == Some(0)
            })
        })
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    assert_eq!(clear_indices.len(), 1);
    assert!(clear_indices[0] > conduit_stop_index);
    assert_eq!(runtime.managers.card.hand()[0].energy, Some(0));
}

#[test]
fn defender_enter_battle_cast_settles_after_power_clear_before_ai() {
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let mut runtime = runtime(Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100_000),
                skill_group1: vec![30430111],
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                model_id: Some(3043),
                current_hp: Some(100_000),
                passive_skill: vec![30430141],
                skill_group1: vec![30430111],
                skill_group2: vec![30430121],
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100_000),
                    attack: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        ..Default::default()
    });
    fn find_cast(step: &sonettobuf::FightStep, skill: i32) -> Option<&sonettobuf::FightStep> {
        if step.act_id == Some(skill) {
            return Some(step);
        }
        step.act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find_map(|child| find_cast(child, skill))
    }
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    determinism.enqueue_start_decks(
        vec![sonettobuf::CardInfo {
            uid: Some(-1),
            skill_id: Some(30430111),
            target_uid: Some(10),
            ..Default::default()
        }],
        vec![
            sonettobuf::CardInfo {
                uid: Some(10),
                skill_id: Some(30430111),
                ..Default::default()
            };
            4
        ],
    );
    let opening = runtime.start_round(Some(determinism)).unwrap();
    assert!(
        opening
            .fight_step
            .iter()
            .all(|step| find_cast(step, 30430141).is_none())
    );
    let ai_skill = opening.ai_use_cards[0].skill_id.unwrap();
    assert_eq!(ai_skill, 30430111);
    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();
    let steps = &round.fight_step;
    let cleared = steps
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type == Some(EffectType::Devicepowerclear as i32)
                    && effect.team_type == Some(2)
            })
        })
        .expect("defender power clear");
    let (entered, cast) = steps
        .iter()
        .enumerate()
        .find_map(|(index, step)| find_cast(step, 30430141).map(|cast| (index, cast)))
        .expect("defender entry cast");
    assert!(cleared < entered);
    assert!(find_cast(cast, 30430121).is_some());
    assert!(cast.act_effect.iter().any(|effect| {
        effect.effect_type == Some(EffectType::Buffadd as i32) && effect.effect_num == Some(722501)
    }));
    assert!(
        steps[entered + 1..]
            .iter()
            .any(|step| find_cast(step, ai_skill).is_some())
    );
}

#[test]
fn opening_round_uses_action_point_buffs_applied_during_setup() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                current_hp: Some(100),
                passive_skill: vec![31490161],
                skill_group1: vec![31490111],
                skill_group2: vec![31490121],
                ex_point_type: Some(4),
                ex_point_max: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);

    let round = runtime.start_round(None).unwrap();

    assert_eq!(round.act_point, Some(2));
    let reset = round
        .fight_step
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Devicepowerclear as i32)
            })
        })
        .unwrap();
    assert!(matches!(
        reset.act_effect.as_slice(),
        [.., clear, restart]
            if clear.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Devicepowerclear as i32)
                && clear.target_id == Some(0)
                && restart.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Devicestop as i32)
                && restart.target_id == Some(10)
                && restart.effect_num == Some(0)
    ));
}

#[test]
fn twins_full_harmonization_switches_to_the_special_conduit_group() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                current_hp: Some(100),
                passive_skill: vec![31490161],
                skill_group1: vec![31490111, 31490112, 31490113],
                skill_group2: vec![31490121, 31490122, 31490123],
                ex_skill: Some(31490151),
                ex_point_type: Some(4),
                ex_point_max: Some(100),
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
    let mut runtime = runtime(fight);
    runtime.managers.ex_point.set(10, 10, 100, 0);

    let round = runtime.start_round(None).unwrap();

    assert_eq!(runtime.managers.conduit.selected_group(10), Some(3));
    fn has_switch(step: &sonettobuf::FightStep) -> bool {
        step.act_effect.iter().any(|effect| {
            (effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Deviceskillindex as i32)
                && effect.target_id == Some(10)
                && effect.effect_num == Some(3))
                || effect.fight_step.as_ref().is_some_and(has_switch)
        })
    }
    assert!(
        round.fight_step.iter().any(has_switch)
            || round.next_round_begin_step.iter().any(has_switch)
    );
}

#[test]
fn opening_round_collects_static_ap_rules_without_runtime_dispatch() {
    crate::test_support::init_config();
    let fight = Fight {
        battle_id: Some(1108),
        version: Some(7),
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
    let mut runtime = runtime(fight);

    let round = runtime.start_round(None).unwrap();

    assert_eq!(round.act_point, Some(2));
}

#[test]
fn round_modifier_with_output_keeps_its_setup_command() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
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
    let mut runtime = runtime(fight);
    runtime.extend_battle_rule_skills([crate::engine::fight::rules::OwnedBattleSkill {
        owner_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
        skill_id: 1_182_004,
    }]);

    runtime
        .build_start_steps(CardSetup {
            hand: (1..=5)
                .map(|uid| CardInfo {
                    uid: Some(uid),
                    temp_card: Some(false),
                    ..Default::default()
                })
                .collect(),
            draw_pile: Vec::new(),
            deck_num: 0,
        })
        .unwrap();

    assert_eq!(runtime.managers.card.hand().len(), 5);
    assert_eq!(runtime.managers.card.hand_limit_bonus(), 0);
}

#[test]
fn begin_round_refills_any_normal_hand_deficit() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(6),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(1001),
                    current_hp: Some(100),
                    skill_group1: vec![101, 102, 103],
                    skill_group2: vec![201, 202, 203],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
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
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        temp_card: Some(false),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![card(101), card(201), card(101), card(201), card(101)],
                draw_pile: vec![card(201), card(101)],
                deck_num: 2,
            },
        ))
        .unwrap();
    runtime.determinism.enqueue_card_draws(vec![card(201)]);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(
                    crate::engine::manager::card::CardOpType::SimulateDissolveCard as i32,
                ),
                param1: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();

    assert_eq!(runtime.managers.card.normal_hand_len(), 5);
    assert!(!round.before_cards2.is_empty());
    assert!(!round.team_a_cards2.is_empty());
}

#[cfg(feature = "private-fixtures")]
#[test]
fn round_start_keeps_precast_above_normal_hand_capacity() {
    crate::test_support::init_config();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../battle_preview/fixtures/battles/battle6/StartDungeonReply.json");
    let mut value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture).unwrap()).unwrap();
    sonettobuf::normalize::normalize_live_json(&mut value);
    let fight: Fight = serde_json::from_value(value["fight"].clone()).unwrap();
    let mut runtime = runtime(fight);

    runtime.start_round(None).unwrap();
    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                from_id: Some(248_988_163),
                to_id: Some(110),
                r#type: Some(ClothSkillType::SelectCrystal as i32),
                ..Default::default()
            })
            .is_some()
    );
    let mut request_value: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../battle_preview/fixtures/battles/battle6/BeginRoundRequest_1.json"),
        )
        .unwrap(),
    )
    .unwrap();
    sonettobuf::normalize::normalize_live_json(&mut request_value);
    let request: BeginRoundRequest = serde_json::from_value(request_value).unwrap();
    let round = runtime.build_begin_round_from_schedule(&request).unwrap();
    let normal = runtime.managers.card.normal_hand_len();
    let precast = runtime
        .managers
        .card
        .hand()
        .iter()
        .filter(|card| card.temp_card.unwrap_or_default())
        .count();

    assert_eq!(normal, 8);
    assert_eq!(precast, 1);
    assert_eq!(runtime.managers.card.hand().len(), 9);
    assert_eq!(
        round
            .before_cards1
            .iter()
            .filter(|card| card.temp_card.unwrap_or_default())
            .count(),
        1
    );
    assert!(round.next_round_begin_step.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.card_info_list.len() == 9
                && effect
                    .card_info_list
                    .iter()
                    .filter(|card| card.temp_card.unwrap_or_default())
                    .count()
                    == 1
        })
    }));
}

#[cfg(feature = "private-fixtures")]
#[test]
fn rank_three_emanation_updates_lingering_glow() {
    crate::test_support::init_config();
    let battle = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../battle_preview/fixtures/battles/battle6");
    let mut value: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(battle.join("StartDungeonReply.json")).unwrap(),
    )
    .unwrap();
    sonettobuf::normalize::normalize_live_json(&mut value);
    let fight: Fight = serde_json::from_value(value["fight"].clone()).unwrap();
    let mut runtime = runtime(fight);
    runtime.start_round(None).unwrap();
    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                from_id: Some(248_988_163),
                to_id: Some(110),
                r#type: Some(ClothSkillType::SelectCrystal as i32),
                ..Default::default()
            })
            .is_some()
    );

    let request = |round| {
        let mut value: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(battle.join(format!("BeginRoundRequest_{round}.json")))
                .unwrap(),
        )
        .unwrap();
        sonettobuf::normalize::normalize_live_json(&mut value);
        serde_json::from_value::<BeginRoundRequest>(value).unwrap()
    };
    runtime
        .build_begin_round_from_schedule(&request(1))
        .unwrap();
    let key = crate::engine::mechanic::lingering_glow::key(1);
    let gained_before = runtime
        .managers
        .gauge
        .accumulated_raw_value(key, i64::MAX, i32::MAX)
        .unwrap();
    let mut emanation = request(2);
    emanation.opers.truncate(1);
    let round = runtime.build_begin_round_from_schedule(&emanation).unwrap();
    let gained_after = runtime
        .managers
        .gauge
        .accumulated_raw_value(key, i64::MAX, i32::MAX)
        .unwrap();
    let json = serde_json::to_string(&round).unwrap();

    assert!(gained_after - gained_before >= 75_000);
    assert!(json.contains("\"actId\":31340163"));
    assert!(json.contains("\"actId\":1050"));
}

#[test]
fn begin_round_projects_the_canonical_hand_after_the_deal_composes() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(6),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    skill_group1: vec![100, 101, 102],
                    skill_group2: vec![200, 201, 202],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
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
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        temp_card: Some(false),
        ..Default::default()
    };
    let original = vec![card(200), card(300), card(400), card(500), card(100)];
    let mut runtime = runtime(fight);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: original.clone(),
                draw_pile: vec![card(100), card(200)],
                deck_num: 2,
            },
        ))
        .unwrap();
    runtime
        .determinism
        .enqueue_card_draws(vec![card(100), card(200)]);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(
                    crate::engine::manager::card::CardOpType::SimulateDissolveCard as i32,
                ),
                param1: Some(4),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();
    let skills = |cards: &[CardInfo]| {
        cards
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        skills(&round.before_cards1),
        skills(runtime.managers.card.hand())
    );
    assert_eq!(
        skills(&round.team_a_cards1),
        skills(runtime.managers.card.team_cards())
    );
    assert_eq!(skills(&round.before_cards2), vec![200, 300, 400, 100]);
    assert_eq!(skills(&round.team_a_cards2), vec![100, 200]);
    assert_eq!(
        skills(runtime.managers.card.hand()),
        vec![200, 300, 400, 101, 200]
    );
    assert!(
        round
            .fight_step
            .iter()
            .any(|step| step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Cardscompose as i32)
            }))
    );
}

#[test]
fn hedone_absorbs_energy_cards_after_the_round_end_deal() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3156),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31560185),
                    from_uid: Some(10),
                    act_info: vec![sonettobuf::BuffActInfo {
                        act_id: Some(1159),
                        param: vec![0, 10, 0],
                        str_param: Some(String::new()),
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        temp_card: Some(false),
        ..Default::default()
    };
    let hand = vec![
        card(31560111),
        card(31446012),
        card(31446022),
        card(31446062),
        CardInfo {
            hero_id: Some(3156),
            extra_infos: [5, 8]
                .into_iter()
                .map(|key| sonettobuf::CardExtraInfo {
                    key: Some(key),
                    values: vec!["HedoneCard".to_owned()],
                })
                .collect(),
            ..card(31560181)
        },
    ];
    let mut runtime = runtime(fight);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: hand.clone(),
                draw_pile: vec![card(31446012), card(31446022), card(31446062)],
                deck_num: 3,
            },
        ))
        .unwrap();

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(crate::engine::manager::card::CardOpType::PlayCard as i32),
                param1: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();

    assert_eq!(
        round
            .before_cards2
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        hand[1..]
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>()
    );

    fn contains(
        step: &sonettobuf::FightStep,
        effect_type: sonettobuf::effect_type_enum::EffectType,
    ) -> bool {
        step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(effect_type as i32)
                || effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|nested| contains(nested, effect_type))
        })
    }
    let position = |effect_type| {
        round
            .fight_step
            .iter()
            .position(|step| contains(step, effect_type))
            .expect("round emits the effect")
    };
    let absorb = position(sonettobuf::effect_type_enum::EffectType::Cardremove);
    assert!(position(sonettobuf::effect_type_enum::EffectType::Dealcard2) < absorb);
    assert!(position(sonettobuf::effect_type_enum::EffectType::Carddecknum) < absorb);
    assert!(absorb < position(sonettobuf::effect_type_enum::EffectType::Devicepowerclear));
}

#[test]
fn opening_random_pool_never_contains_an_ultimate() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(4),
                ex_skill: Some(900),
                skill_group1: vec![100],
                skill_group2: vec![200],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime.managers.ex_point.add(10, 10, 1, 0);

    assert_eq!(
        super::start::available_player_cards(runtime.managers.catalog(), &runtime.fight)
            .into_iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![100, 200]
    );
}

#[test]
fn finished_round_does_not_promote_reserves_and_still_projects_the_next_round() {
    crate::test_support::init_config();
    let entity = |uid, hp, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(if uid > 0 { 1 } else { 2 }),
        current_hp: Some(hp),
        position: Some(position),
        ..Default::default()
    };
    let mut runtime = runtime(Fight {
        cur_round: Some(1),
        version: Some(6),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100, 1)],
            sub_entitys: vec![entity(11, 100, -1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 100, 1)],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.managers.hp.lose(10, 100, -1, None);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(round.is_finish, Some(true));
    assert!(!round.next_round_begin_step.is_empty());
    assert_eq!(
        runtime.fight.attacker.as_ref().unwrap().entitys[0].uid,
        Some(10)
    );
    assert_eq!(
        runtime.fight.attacker.as_ref().unwrap().sub_entitys[0].uid,
        Some(11)
    );
    assert!(round.fight_step.iter().all(|step| {
        step.act_effect.iter().all(|effect| {
            effect.effect_type != Some(sonettobuf::effect_type_enum::EffectType::Changehero as i32)
        })
    }));
}

#[test]
fn conduit_plays_resolve_before_a_ready_impromptu_incantation() {
    crate::test_support::init_config();
    let entity = |uid, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(100_000),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut owner = entity(10, 3108);
    owner.buffs.push(sonettobuf::BuffInfo {
        uid: Some(20),
        buff_id: Some(2240000),
        from_uid: Some(10),
        ..Default::default()
    });
    let emitter_uid = crate::engine::manager::emitter::UID;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner, entity(12, 3149), entity(emitter_uid, 0)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1001)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    let features = runtime.managers.buff.active_features(&runtime.managers.hp);
    let tag = features
        .iter()
        .find(|feature| {
            crate::engine::skill::buff_act::is_kind(
                feature,
                crate::engine::skill::buff_act::registry::BuffActKind::EmitterTag,
            )
        })
        .expect("the owner carries the Impromptu tag")
        .clone();
    {
        let enabled = crate::engine::mechanic::impromptu::enable_rule_ops(
            crate::catalog::impromptu_definition(crate::test_support::game_data()),
            &runtime.managers.gauge,
            &features,
            emitter_uid,
        )
        .pop()
        .expect("the tag enables the emitter");
        let crate::engine::skill::rule::output::RuleOp::Command(
            crate::engine::skill::rule::output::BattleCommand::Emitter(command),
        ) = enabled.emitter
        else {
            unreachable!()
        };
        runtime.managers.execute_emitter(command);
        for op in [enabled.team_energy, enabled.inspiration] {
            let crate::engine::skill::rule::output::RuleOp::Command(
                crate::engine::skill::rule::output::BattleCommand::Gauge(command),
            ) = op
            else {
                unreachable!()
            };
            runtime.managers.execute_gauge(command).unwrap();
        }
    }
    runtime
        .managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            crate::engine::skill::buff_act::feature_command_origin(&tag).unwrap(),
            crate::engine::mechanic::impromptu::inspiration_key(emitter_uid),
            crate::engine::manager::gauge::GaugeOperation::ChangeValue { delta: 6 },
        ))
        .unwrap();
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![CardInfo {
                    uid: Some(12),
                    skill_id: Some(31446011),
                    temp_card: Some(false),
                    card_type: Some(0),
                    hero_id: Some(3149),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 1,
            },
        ))
        .unwrap();

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(crate::engine::manager::card::CardOpType::PlayCard as i32),
                param1: Some(1),
                ..Default::default()
            }],
            devices_opers: vec![sonettobuf::FightDeviceOper {
                uid: Some(12),
                index: Some(1),
            }],
            ..Default::default()
        })
        .unwrap();

    let first = |kind: sonettobuf::effect_type_enum::EffectType| {
        round
            .fight_step
            .iter()
            .position(|step| {
                step.act_effect
                    .iter()
                    .any(|effect| effect.effect_type == Some(kind as i32))
            })
            .unwrap_or_else(|| panic!("{kind:?} is projected"))
    };
    let conduit = first(sonettobuf::effect_type_enum::EffectType::Devicerunning);
    let impromptu = first(sonettobuf::effect_type_enum::EffectType::Emitterfightnotify);
    assert!(conduit < impromptu);
}

#[test]
fn finish_round_preserves_unspent_action_points() {
    crate::test_support::init_config();
    let run_finish = |initial_ap: i32, card_type: i32| {
        let fight = Fight {
            cur_round: Some(1),
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3003),
                    current_hp: Some(1000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1000),
                        attack: Some(5000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    model_id: Some(1001),
                    current_hp: Some(1),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut runtime = runtime(fight);
        runtime.round_state.act_point = initial_ap;
        runtime
            .managers
            .execute_card(crate::engine::manager::card::CardCommand::Setup(
                CardSetup {
                    hand: vec![CardInfo {
                        uid: Some(10),
                        skill_id: Some(30030111),
                        temp_card: Some(false),
                        card_type: Some(card_type),
                        hero_id: Some(3003),
                        ..Default::default()
                    }],
                    draw_pile: Vec::new(),
                    deck_num: 1,
                },
            ))
            .unwrap();
        runtime
            .build_begin_round_from_schedule(&BeginRoundRequest {
                opers: vec![BeginRoundOper {
                    oper_type: Some(crate::engine::manager::card::CardOpType::PlayCard.id()),
                    param1: Some(1),
                    param2: Some(-1),
                    ..Default::default()
                }],
                ..Default::default()
            })
            .unwrap()
    };

    let normal = sonettobuf::card_info::CardType::None as i32;
    let skill3 = sonettobuf::card_info::CardType::Skill3 as i32;

    let partial = run_finish(2, normal);
    assert_eq!(partial.is_finish, Some(true));
    assert_eq!(partial.act_point, Some(1));

    let full = run_finish(1, normal);
    assert_eq!(full.is_finish, Some(true));
    assert_eq!(full.act_point, Some(0));

    let free_card = run_finish(1, skill3);
    assert_eq!(free_card.is_finish, Some(true));
    assert_eq!(free_card.act_point, Some(1));

    let clamped = run_finish(0, normal);
    assert_eq!(clamped.is_finish, Some(true));
    assert_eq!(clamped.act_point, Some(0));
}
