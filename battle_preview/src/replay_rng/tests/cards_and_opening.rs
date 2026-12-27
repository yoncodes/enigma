use super::*;
use sonettobuf::{BuffInfo, FightEntityInfo, FightTeam};

#[test]
fn opening_ultimate_reports_the_rejected_fight_task_parameter() {
    crate::init_test_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ex_skill: Some(20),
                ..Default::default()
            }],
            ..Default::default()
        }),
        fight_task_box: Some(sonettobuf::FightTaskBox {
            tasks: vec![sonettobuf::FightTask {
                task_id: Some(290011),
                ..Default::default()
            }],
        }),
        ..Default::default()
    };
    let round = FightRound {
        team_a_cards1: vec![card(10, 20, false)],
        ..Default::default()
    };

    let error = opening_determinism(config::configs::get(), &fight, &round).unwrap_err();
    assert_eq!(
        error,
        "prepare opening hand for replay setup: unsupported fight task 290011: \
         taskParam1=\"MyPlayerBuff#9290309\": unsupported fight task kind 'MyPlayerBuff'"
    );
}

#[test]
fn card_level_add_choice_reads_the_captured_hand_position() {
    use sonettobuf::effect_type_enum::EffectType;
    let add = |buff_act_id| sonettobuf::ActEffect {
        effect_type: Some(EffectType::Cardleveladd as i32),
        buff_act_id,
        ..Default::default()
    };
    let change = |target_id| sonettobuf::ActEffect {
        effect_type: Some(EffectType::Cardlevelchange as i32),
        target_id: Some(target_id),
        entity: Some(FightEntityInfo {
            uid: Some(10),
            ..Default::default()
        }),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_effect: vec![
                add(None),
                change(4),
                add(Some(701)),
                change(7),
                add(Some(701)),
                change(1),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    let choice = |hand_index| HandRankChoice {
        opcode: 701,
        owner_uid: 10,
        hand_index,
    };

    assert_eq!(card_level_add_choices(&round), vec![choice(6), choice(0)]);
}

#[test]
fn card_rank_choices_include_the_next_round_and_require_a_random_rule() {
    use sonettobuf::{ActEffect, effect_type_enum::EffectType};

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370002010, 811215], []);
    let change = |skill, owner, position, opcode| FightStep {
        act_id: Some(skill),
        act_effect: vec![ActEffect {
            config_effect: Some(opcode),
            effect_type: Some(EffectType::Cardlevelchange as i32),
            target_id: Some(position),
            entity: Some(FightEntityInfo {
                uid: Some(owner),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut transition = change(370002010, 11, 7, 50011);
    transition.act_effect.insert(
        0,
        ActEffect {
            fight_step: Some(change(370002010, 10, 3, 50011)),
            ..Default::default()
        },
    );
    let round = FightRound {
        fight_step: vec![
            change(370002010, 10, 4, 50011),
            FightStep {
                act_id: None,
                ..change(370002010, 12, 2, 50011)
            },
        ],
        next_round_begin_step: vec![
            transition,
            change(811215, 11, 5, 50011),
            change(370002010, 11, 6, 701),
            change(370002010, 12, 8, 50011),
        ],
        ..Default::default()
    };
    let choices = card_level_changes(
        &catalog,
        round.fight_step.iter().chain(&round.next_round_begin_step),
    )
    .into_iter()
    .filter_map(CardLevelChange::choice)
    .collect::<Vec<_>>();
    let choice = |owner_uid, hand_index| HandRankChoice {
        opcode: 50011,
        owner_uid,
        hand_index,
    };
    assert_eq!(
        choices,
        [choice(10, 3), choice(10, 2), choice(11, 6), choice(12, 7)]
    );
    assert_eq!(round_card_level_choices(&catalog, &round), [choice(11, 6)]);
}

#[test]
fn opening_rng_import_reserves_counted_slots_and_keeps_later_refills_queued() {
    crate::init_test_config();
    use std::io::Write;

    use base64::{Engine, engine::general_purpose::STANDARD};
    use flate2::{Compression, write::GzEncoder};
    use prost::Message;
    use sonettobuf::{ActEffect, effect_type_enum::EffectType};
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_skill: Some(103),
                skill_group1: vec![101],
                skill_group2: vec![102],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                skill_group1: vec![201],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let normal = vec![
        card(10, 101, false),
        card(10, 102, false),
        card(10, 101, false),
        card(10, 102, false),
    ];
    let ai = vec![card(-1, 201, false)];
    let waiver = ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(10),
        buff: Some(BuffInfo {
            uid: Some(100),
            buff_id: Some(31570005),
            ..Default::default()
        }),
        ..Default::default()
    };
    let deal = ActEffect {
        effect_type: Some(EffectType::Enterfightdeal as i32),
        ..Default::default()
    };
    let nested_waiver = ActEffect {
        effect_type: Some(EffectType::Fightstep as i32),
        fight_step: Some(FightStep {
            act_effect: vec![waiver.clone()],
            ..Default::default()
        }),
        ..Default::default()
    };
    let removal = ActEffect {
        effect_type: Some(EffectType::Buffdel as i32),
        ..waiver.clone()
    };
    for (effects, reserved) in [
        (vec![nested_waiver, deal.clone(), removal], 0),
        (vec![deal, waiver], 1),
    ] {
        let mut captured = normal.clone();
        captured.insert(0, card(10, 103, false));
        captured.insert(2, card(10, 999, true));
        let step = FightStep {
            act_effect: effects,
            ..Default::default()
        }
        .encode_to_vec();
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&1_u32.to_be_bytes()).unwrap();
        encoder
            .write_all(&(step.len() as u32).to_be_bytes())
            .unwrap();
        encoder.write_all(&step).unwrap();
        let mut compressed_round = serde_json::json!({
            "teamACards1": captured,
            "aiUseCards": ai,
            "fightStepBytes": STANDARD.encode(encoder.finish().unwrap()),
        });
        crate::expand_compressed_fight_steps(&mut compressed_round).unwrap();
        let round: FightRound = serde_json::from_value(compressed_round).unwrap();
        let mut determinism = opening_determinism(config::configs::get(), &fight, &round).unwrap();

        assert_eq!(
            determinism.take_start_decks(),
            Some((
                ai.clone(),
                normal[..normal.len() - reserved].to_vec(),
                normal.clone(),
                reserved,
            ))
        );
    }
}

#[test]
fn round_rng_import_excludes_only_existing_temporary_cards() {
    let after_actions = card(10, 101, false);
    let temporary = card(10, 999, true);
    let normalized_temporary = card(10, 999, false);
    let round_start = card(10, 102, false);

    assert_eq!(
        captured_round_draws(&FightRound {
            fight_step: vec![FightStep {
                act_effect: vec![sonettobuf::ActEffect {
                    effect_type: Some(sonettobuf::effect_type_enum::EffectType::Cardspush as i32,),
                    card_info_list: vec![temporary],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            team_a_cards2: vec![
                normalized_temporary.clone(),
                normalized_temporary.clone(),
                after_actions.clone(),
            ],
            team_a_cards1: vec![round_start.clone()],
            ..Default::default()
        }),
        vec![normalized_temporary, after_actions, round_start]
    );
}

#[test]
fn round_rng_import_requeues_a_removed_temporary_card() {
    let temporary = card(10, 999, true);
    let persisted = card(10, 999, false);

    assert_eq!(
        captured_round_draws(&FightRound {
            fight_step: vec![FightStep {
                act_effect: vec![
                    sonettobuf::ActEffect {
                        effect_type: Some(
                            sonettobuf::effect_type_enum::EffectType::Cardspush as i32,
                        ),
                        card_info_list: vec![temporary],
                        ..Default::default()
                    },
                    sonettobuf::ActEffect {
                        effect_type: Some(
                            sonettobuf::effect_type_enum::EffectType::Cardremove as i32,
                        ),
                        reserve_str: Some("1".to_owned()),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            team_a_cards2: vec![persisted.clone()],
            ..Default::default()
        }),
        vec![persisted]
    );
}

#[test]
fn action_rng_import_does_not_queue_the_cloth_replys_ai_snapshot() {
    crate::init_test_config();
    let fight = Fight {
        version: Some(7),
        battle_id: Some(109380001),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100_000),
                skill_group1: vec![31050111],
                skill_group2: vec![31050121],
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
                current_hp: Some(100_000),
                skill_group1: vec![40340111],
                skill_group2: vec![40340121],
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = ReplayBattle::new(
        battle::catalog::BattleCatalog::new(config::configs::get()),
        fight,
        Default::default(),
    )
    .unwrap();
    runtime.start_round(None).unwrap();
    let stale = card(-1, 40340111, false);
    let expected = card(-1, 40340121, false);

    seed_action_determinism(
        &mut runtime,
        &SkillEffectCatalog::default(),
        &FightRound {
            ai_use_cards: vec![stale],
            ..Default::default()
        },
    );
    seed_round_determinism(
        &mut runtime,
        &SkillEffectCatalog::default(),
        &FightRound {
            ai_use_cards: vec![expected.clone()],
            ..Default::default()
        },
        &[],
    );

    let round = runtime.advance_round(Default::default()).unwrap();

    assert_eq!(
        round
            .ai_use_cards
            .iter()
            .map(|card| (card.uid, card.skill_id))
            .collect::<Vec<_>>(),
        vec![(expected.uid, expected.skill_id)]
    );
}
