use super::*;

pub(super) fn install_round_start_enemy_kill(
    runtime: &mut BattleRuntime,
    owner_uid: i64,
    skill_id: i32,
) {
    install_setup_enemy_kill(runtime, owner_uid, skill_id, 103, NoneMode::RoundStart);
}

pub(super) fn install_setup_enemy_kill(
    runtime: &mut BattleRuntime,
    owner_uid: i64,
    skill_id: i32,
    opcode: i32,
    timing: NoneMode,
) {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
        TargetRequest {
            code: 202,
            raw: Vec::new(),
        },
    );
    slot.conditions = vec![ParsedCondition {
        opcode,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(timing),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    runtime.catalog.insert(ParsedSkillEffect {
        skill_id,
        slots: vec![slot],
    });
    runtime.managers.battle_rule.extend_owned_skills([
        crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid,
            skill_id,
        },
    ]);
}

pub(super) fn install_be_attacked_enemy_kill(
    runtime: &mut BattleRuntime,
    owner_uid: i64,
    reaction_skill_id: i32,
    kill_skill_id: i32,
) {
    let mut reaction = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![kill_skill_id]),
        TargetRequest {
            code: 203,
            raw: Vec::new(),
        },
    );
    reaction.conditions = vec![ParsedCondition {
        opcode: 209,
        type_name: "None".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(209, "None", &[]).unwrap(),
        raw_args: Vec::new(),
    }];
    reaction.compiled_route = ConditionRoute::compile(&reaction.conditions, Default::default());

    runtime.catalog.insert(ParsedSkillEffect {
        skill_id: reaction_skill_id,
        slots: vec![reaction],
    });
    runtime.catalog.insert(ParsedSkillEffect {
        skill_id: kill_skill_id,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    runtime.managers.battle_rule.extend_owned_skills([
        crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid,
            skill_id: reaction_skill_id,
        },
    ]);
}

fn late_terminal_runtime(skill_id: i32) -> BattleRuntime {
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        position: Some(1),
        team_type: Some(team_type),
        current_hp: Some(100),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(Fight {
        battle_id: Some(0),
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.catalog = SkillEffectCatalog::default();
    install_round_start_enemy_kill(&mut runtime, 10, skill_id);
    runtime
}

pub(super) fn player_card(skill_id: i32) -> sonettobuf::CardInfo {
    sonettobuf::CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        temp_card: Some(false),
        energy: Some(0),
        ..Default::default()
    }
}

#[test]
fn terminal_attacker_settlement_does_not_enter_defender_card_cleanup() {
    crate::test_support::init_config();
    let entity = |uid, hp, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(hp),
        ..Default::default()
    };
    let mut runtime = runtime(Fight {
        cur_round: Some(1),
        version: Some(6),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 100, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![sonettobuf::CardInfo {
                    energy: Some(2),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 1,
            },
        ))
        .unwrap();
    runtime.managers.hp.lose(-1, 100, 10, None);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(round.is_finish, Some(true));
    assert_eq!(round.cur_round, Some(2));
    assert_eq!(runtime.managers.card.hand()[0].energy, Some(0));
    assert_eq!(
        round
            .fight_step
            .iter()
            .flat_map(|step| step.act_effect.iter())
            .filter(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Allocatecardenergy as i32)
                    && effect.effect_num1 == Some(0)
            })
            .count(),
        1
    );
    assert!(round.fight_step.iter().all(|step| {
        step.act_effect.iter().all(|effect| {
            effect.effect_type
                != Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
        })
    }));
}

#[test]
fn version_seven_terminal_round_does_not_advance_to_an_unplayed_round() {
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let entity = |uid, hp, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(hp),
        ..Default::default()
    };
    let carrier = sonettobuf::BuffInfo {
        uid: Some(1002),
        buff_id: Some(30950113),
        from_uid: Some(10),
        duration: Some(2),
        layer: Some(4),
        r#type: Some(1),
        ..Default::default()
    };
    let linked = sonettobuf::BuffInfo {
        uid: Some(1003),
        r#type: Some(2),
        ..carrier.clone()
    };
    let mut runtime = runtime(Fight {
        cur_round: Some(3),
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    buffs: vec![carrier],
                    ..entity(10, 100, 1)
                },
                FightEntityInfo {
                    buffs: vec![linked.clone()],
                    ..entity(20, 100, 1)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 100, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![sonettobuf::CardInfo {
                    skill_id: Some(1),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 1,
            },
        ))
        .unwrap();
    runtime.managers.hp.lose(-1, 100, 10, None);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(round.is_finish, Some(true));
    assert_eq!(round.cur_round, Some(3));
    assert_eq!(runtime.fight.cur_round, Some(3));
    assert!(round.before_cards1.is_empty());
    assert!(round.team_a_cards1.is_empty());
    assert!(round.before_cards2.is_empty());
    assert!(round.team_a_cards2.is_empty());
    let [layers, hand] = round.next_round_begin_step.as_slice() else {
        panic!("expected the final layer and hand snapshots");
    };
    let [layer] = layers.act_effect.as_slice() else {
        panic!("expected only the linked halo snapshot");
    };
    assert_eq!(layer.effect_type, Some(EffectType::Layerhalosync as i32));
    assert_eq!(layer.target_id, Some(20));
    assert_eq!(layer.buff.as_ref(), Some(&linked));
    assert_eq!(
        hand.act_effect[0].effect_type,
        Some(EffectType::Cardspush as i32)
    );
}

#[test]
fn round_limit_closes_the_completed_round_without_preparing_another() {
    use crate::engine::round::outcome::BattleOutcome;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ..Default::default()
    };
    for (version, legacy) in [(6, true), (7, false)] {
        let mut runtime = runtime(Fight {
            battle_id: Some(118353100),
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![entity(10, 1)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, 2)],
                ..Default::default()
            }),
            ..Default::default()
        });
        let limit = runtime.managers.battle_rule.max_round().unwrap();
        runtime.round_state.cur_round = limit;
        runtime.fight.cur_round = Some(limit);
        install_round_start_enemy_kill(&mut runtime, 10, 9_900_091);

        let round = runtime
            .build_begin_round_from_schedule(&BeginRoundRequest::default())
            .unwrap();

        assert_eq!(runtime.outcome(), BattleOutcome::OutOfRounds);
        assert_eq!(runtime.managers.hp.current(-1), 100);
        assert_eq!(round.is_finish, Some(true));
        assert_eq!(round.cur_round, Some(limit + 1));
        let advances = round
            .fight_step
            .iter()
            .flat_map(|step| &step.act_effect)
            .filter(|effect| effect.effect_type == Some(EffectType::Changeround as i32))
            .map(|effect| effect.effect_num.unwrap_or_default())
            .collect::<Vec<_>>();
        assert_eq!(advances, [if legacy { 0 } else { limit + 1 }]);
    }
}

#[test]
fn attacker_settlement_defeat_retires_the_last_conduit() {
    crate::test_support::init_config();
    let entity = |uid, model_id, team_type, hp| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team_type),
        position: Some(1),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(hp),
            attack: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let owner = entity(10, 3144, 1, 100);
    let mut runtime = runtime(Fight {
        battle_id: Some(2514),
        cur_wave: Some(1),
        cur_round: Some(1),
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1001, 2, 100)],
            ..Default::default()
        }),
        ..Default::default()
    });

    let skill_id = 9_900_081;
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(60015, "Kill", Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "304");
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    runtime.catalog.insert(ParsedSkillEffect {
        skill_id,
        slots: vec![slot],
    });
    runtime.managers.battle_rule.extend_owned_skills([
        crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid: 10,
            skill_id,
        },
    ]);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(round.is_finish, Some(true));
    assert_eq!(
        runtime.managers.terminal_outcome(),
        Some(crate::engine::round::outcome::BattleOutcome::Defeat)
    );
    assert_eq!(runtime.managers.conduit.selected_group(10), None);
    use sonettobuf::effect_type_enum::EffectType;
    let boundary = round
        .fight_step
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter_map(|effect| {
            let kind = EffectType::try_from(effect.effect_type?).ok()?;
            matches!(
                kind,
                EffectType::Smallroundend | EffectType::Initdevice | EffectType::Clearuniversalcard
            )
            .then_some(kind)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        boundary,
        [
            EffectType::Smallroundend,
            EffectType::Initdevice,
            EffectType::Clearuniversalcard
        ]
    );
}

#[test]
fn terminal_round_keeps_the_unplayed_enemy_ai_queue() {
    check_terminal_enemy_ai_queue(false);
}

#[test]
fn terminal_round_end_reaction_keeps_the_unplayed_enemy_ai_queue() {
    check_terminal_enemy_ai_queue(true);
}

fn check_terminal_enemy_ai_queue(kill_at_round_end: bool) {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        position: Some(1),
        team_type: Some(team_type),
        current_hp: Some(100),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(Fight {
        version: Some(7),
        cur_round: Some(3),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let skill_id = 9_900_080;
    if kill_at_round_end {
        install_setup_enemy_kill(&mut runtime, 10, skill_id, 302, NoneMode::RoundEnd);
    } else {
        runtime.catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
                TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            )],
        });
    }
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![sonettobuf::CardInfo {
                    uid: Some(10),
                    skill_id: Some(skill_id),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 0,
            },
        ))
        .unwrap();
    let ai_card = sonettobuf::CardInfo {
        uid: Some(-1),
        skill_id: Some(100),
        target_uid: Some(10),
        ..Default::default()
    };
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                    key: crate::engine::skill::rule::DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![ai_card.clone()],
            },
        ))
        .unwrap();
    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest {
            opers: if kill_at_round_end {
                Vec::new()
            } else {
                vec![BeginRoundOper {
                    oper_type: Some(crate::engine::manager::card::CardOpType::PlayCard.id()),
                    param1: Some(1),
                    to_id: Some(-1),
                    ..Default::default()
                }]
            },
            ..Default::default()
        })
        .unwrap();

    assert_eq!(round.is_finish, Some(true));
    assert_eq!(runtime.managers.hp.current(-1), 0);
    assert_eq!(
        runtime.managers.card.ai_queue(),
        std::slice::from_ref(&ai_card)
    );
    assert_eq!(round.ai_use_cards, vec![ai_card]);
}

#[test]
fn terminal_during_next_round_preparation_preserves_phase_two_card_snapshots() {
    crate::test_support::init_config();
    let skill_id = 9_900_070;
    let mut runtime = late_terminal_runtime(skill_id);
    let remaining = player_card(30230111);
    let dealt = vec![
        player_card(30230121),
        player_card(30230111),
        player_card(30230121),
    ];
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![remaining.clone()],
                draw_pile: dealt.clone(),
                deck_num: dealt.len() as i32,
            },
        ))
        .unwrap();
    runtime.determinism.enqueue_card_draws(dealt.clone());

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();
    let skills = |cards: &[sonettobuf::CardInfo]| {
        cards
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>()
    };

    assert_eq!(runtime.managers.hp.current(-1), 0);
    assert_eq!(round.is_finish, Some(true));
    assert_eq!(round.cur_round, Some(2));
    assert_eq!(runtime.fight.cur_round, Some(2));
    assert_eq!(skills(&round.before_cards2), skills(&[remaining]));
    assert_eq!(skills(&round.team_a_cards2), skills(&dealt));
    assert_eq!(
        skills(&round.before_cards1),
        skills(runtime.managers.card.hand())
    );
    assert!(!round.before_cards1.is_empty());
    assert_eq!(
        skills(&round.team_a_cards1),
        skills(runtime.managers.card.team_cards())
    );
    assert!(round.team_a_cards1.is_empty());
    assert!(round.next_round_begin_step.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Cardspush as i32)
        })
    }));
}

#[test]
fn terminal_during_next_round_preparation_does_not_invent_phase_two_refill() {
    crate::test_support::init_config();
    let mut runtime = late_terminal_runtime(9_900_070);
    let hand = (1..=8).map(player_card).collect::<Vec<_>>();
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: hand.clone(),
                draw_pile: Vec::new(),
                deck_num: 0,
            },
        ))
        .unwrap();

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(round.is_finish, Some(true));
    assert_eq!(round.cur_round, Some(2));
    assert_eq!(round.before_cards1, hand);
    assert!(round.team_a_cards1.is_empty());
    assert!(round.before_cards2.is_empty());
    assert!(round.team_a_cards2.is_empty());
}

#[test]
fn terminal_during_wave_preparation_promotes_deferred_card_snapshots() {
    crate::test_support::init_config();
    let skill_id = 9_900_070;
    let (entitys, sub_entitys) =
        crate::engine::fight::defender::Defender::build_wave_entities(100201, 3, 2, 0).unwrap();
    let mut runtime = runtime(Fight {
        battle_id: Some(1002),
        version: Some(7),
        cur_round: Some(1),
        cur_wave: Some(1),
        max_round: Some(20),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys,
            sub_entitys,
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.catalog = SkillEffectCatalog::default();
    install_round_start_enemy_kill(&mut runtime, 10, skill_id);
    let remaining = player_card(30230111);
    let dealt = vec![
        player_card(30230121),
        player_card(30230111),
        player_card(30230121),
    ];
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![remaining.clone()],
                draw_pile: dealt.clone(),
                deck_num: dealt.len() as i32,
            },
        ))
        .unwrap();
    runtime.determinism.enqueue_card_draws(dealt.clone());
    runtime.managers.hp.lose(-1, i32::MAX, 10, None);
    runtime.managers.hp.lose(-2, i32::MAX, 10, None);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();
    let skills = |cards: &[sonettobuf::CardInfo]| {
        cards
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>()
    };

    assert_eq!(runtime.fight.cur_wave, Some(2));
    assert_eq!(runtime.managers.hp.current(-3), 0);
    assert_eq!(round.is_finish, Some(true));
    assert_eq!(round.cur_round, Some(2));
    assert_eq!(skills(&round.before_cards2), skills(&[remaining]));
    assert_eq!(skills(&round.team_a_cards2), skills(&dealt));
    assert_eq!(
        skills(&round.before_cards1),
        skills(runtime.managers.card.hand())
    );
}

#[test]
fn next_ai_snapshot_is_published_after_current_ai_settlement() {
    crate::test_support::init_config();
    let entity = |uid, team_type, skill_group1| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        skill_group1,
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(Fight {
        cur_round: Some(1),
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, vec![40340111])],
            ..Default::default()
        }),
        ..Default::default()
    });
    let next = sonettobuf::CardInfo {
        uid: Some(-1),
        skill_id: Some(40340111),
        ..Default::default()
    };
    runtime.determinism.enqueue_next_ai_card_snapshot(vec![
        sonettobuf::CardInfo {
            uid: Some(-1),
            skill_id: Some(999),
            ..Default::default()
        },
        next.clone(),
    ]);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(runtime.managers.ex_point.get(-1), 0);
    assert_eq!(round.ai_use_cards.len(), 1);
    assert_eq!(round.ai_use_cards[0].uid, next.uid);
    assert_eq!(round.ai_use_cards[0].skill_id, next.skill_id);
}

#[test]
fn configured_wave_advances_before_the_next_round_cue() {
    crate::test_support::init_config();
    let (entitys, sub_entitys) =
        crate::engine::fight::defender::Defender::build_wave_entities(251401, 2, 2, 0).unwrap();
    let mut runtime = runtime(Fight {
        battle_id: Some(2514),
        episode_id: Some(20514),
        version: Some(6),
        cur_round: Some(1),
        cur_wave: Some(1),
        max_round: Some(20),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys,
            sub_entitys,
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.catalog = SkillEffectCatalog::default();
    runtime.managers.card.set_deck_num(44);
    runtime.managers.player.set_power(31);
    runtime.managers.hp.lose(-1, i32::MAX, 10, None);
    runtime.managers.hp.lose(-2, i32::MAX, 10, None);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(runtime.fight.cur_wave, Some(2));
    assert_eq!(runtime.fight.cur_round, Some(2));
    assert!(!runtime.round_state.is_finish);
    assert_eq!(
        runtime
            .fight
            .defender
            .as_ref()
            .unwrap()
            .entitys
            .iter()
            .map(|entity| entity.ex_point_max)
            .collect::<Vec<_>>(),
        vec![Some(5), Some(5)]
    );
    assert_eq!(
        runtime
            .fight
            .defender
            .as_ref()
            .unwrap()
            .entitys
            .iter()
            .filter_map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        vec![-3, -4]
    );
    assert!(
        runtime
            .managers
            .card
            .ai_queue()
            .iter()
            .filter_map(|card| card.skill_id)
            .all(|skill_id| runtime.catalog.get(skill_id).is_some())
    );
    let effect_types = round
        .fight_step
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter_map(|effect| effect.effect_type)
        .collect::<Vec<_>>();
    let wave_snapshot = round
        .fight_step
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .find(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Newchangewave as i32)
        })
        .and_then(|effect| effect.fight.as_ref())
        .and_then(|fight| fight.attacker.as_ref())
        .unwrap();
    assert_eq!(wave_snapshot.card_deck_size, Some(44));
    assert_eq!(wave_snapshot.power, Some(31));
    let wave = effect_types
        .iter()
        .position(|effect| {
            *effect == sonettobuf::effect_type_enum::EffectType::Newchangewave as i32
        })
        .unwrap();
    let round = effect_types
        .iter()
        .position(|effect| *effect == sonettobuf::effect_type_enum::EffectType::Changeround as i32)
        .unwrap();
    assert!(wave < round);
}

#[test]
fn attacker_round_end_buff_act_defeat_defers_defender_card_cleanup_until_after_deal() {
    assert_deferred_round_end_defender_card_cleanup(false);
}

#[test]
fn attacker_round_end_entity_settlement_defeat_defers_defender_card_cleanup_until_after_deal() {
    assert_deferred_round_end_defender_card_cleanup(true);
}

fn assert_deferred_round_end_defender_card_cleanup(entity_settlement_passive: bool) {
    crate::test_support::init_config();

    let entity = |uid, team_type, position, current_hp, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(current_hp),
        buffs,
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let attacker_buffs = if entity_settlement_passive {
        Vec::new()
    } else {
        vec![sonettobuf::BuffInfo {
            uid: Some(100),
            buff_id: Some(31280115),
            layer: Some(1),
            duration: Some(2),
            from_uid: Some(10),
            ..Default::default()
        }]
    };
    let mut runtime = runtime(Fight {
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 100, attacker_buffs)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, 1, 10, Vec::new()),
                entity(-2, 2, 2, 100, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let kill_slot = |conditions: Vec<ParsedCondition>| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
            TargetRequest {
                code: 210,
                raw: Vec::new(),
            },
        );
        slot.conditions = conditions;
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    let skill_id = if entity_settlement_passive {
        let skill_id = 9_900_082;
        runtime.catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![kill_slot(vec![ParsedCondition {
                opcode: 303,
                type_name: "None".to_owned(),
                kind: ParsedConditionKind::None(NoneMode::RoundEndEntitySettlement),
                raw_args: Vec::new(),
            }])],
        });
        runtime.managers.battle_rule.extend_owned_skills([
            crate::engine::fight::rules::OwnedBattleSkill {
                owner_uid: 10,
                skill_id,
            },
        ]);
        skill_id
    } else {
        let skill_id = 31280151;
        runtime.catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![kill_slot(Vec::new())],
        });
        skill_id
    };
    runtime.catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: Vec::new(),
                draw_pile: vec![sonettobuf::CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                }],
                deck_num: 1,
            },
        ))
        .unwrap();
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                    key: crate::engine::skill::rule::DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: [-1, -2]
                    .into_iter()
                    .map(|uid| sonettobuf::CardInfo {
                        uid: Some(uid),
                        skill_id: Some(100),
                        target_uid: Some(10),
                        ..Default::default()
                    })
                    .collect(),
            },
        ))
        .unwrap();

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    fn collect_effects(step: &sonettobuf::FightStep, out: &mut Vec<(Option<i32>, Option<i64>)>) {
        for effect in &step.act_effect {
            out.push((effect.effect_type, effect.target_id));
            if let Some(nested) = effect.fight_step.as_ref() {
                collect_effects(nested, out);
            }
        }
    }

    fn step_has_effect(
        step: &sonettobuf::FightStep,
        kind: sonettobuf::effect_type_enum::EffectType,
        target_uid: i64,
    ) -> bool {
        step.act_effect.iter().any(|effect| {
            (effect.effect_type == Some(kind as i32) && effect.target_id == Some(target_uid))
                || effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|nested| step_has_effect(nested, kind, target_uid))
        })
    }

    fn find_skill_step(
        step: &sonettobuf::FightStep,
        skill_id: i32,
    ) -> Option<&sonettobuf::FightStep> {
        if step.act_type == Some(1) && step.act_id == Some(skill_id) {
            return Some(step);
        }
        step.act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find_map(|nested| find_skill_step(nested, skill_id))
    }

    let kill_step = round
        .fight_step
        .iter()
        .find_map(|step| find_skill_step(step, skill_id))
        .expect("round-end kill skill executes");
    assert!(step_has_effect(
        kill_step,
        sonettobuf::effect_type_enum::EffectType::Dead,
        -1
    ));
    assert!(!step_has_effect(
        kill_step,
        sonettobuf::effect_type_enum::EffectType::Removeentitycards,
        -1
    ));

    let mut effects = Vec::new();
    for step in &round.fight_step {
        collect_effects(step, &mut effects);
    }
    let deal = effects
        .iter()
        .position(|&(kind, _)| {
            kind == Some(sonettobuf::effect_type_enum::EffectType::Dealcard2 as i32)
        })
        .expect("round emits DEALCARD2 before EntityCardCleanup");
    let remove_cards = effects
        .iter()
        .position(|&(kind, target)| {
            kind == Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
                && target == Some(-1)
        })
        .expect("round emits deferred REMOVEENTITYCARDS for defeated defender");
    assert!(deal < remove_cards);
    assert_eq!(runtime.managers.hp.current(-1), 0);
    assert!(runtime.managers.hp.current(-2) > 0);
    assert!(!effects.iter().any(|&(kind, target)| {
        kind == Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
            && target == Some(-2)
    }));
}

#[test]
fn after_ai_round_end_kill_promotes_waiting_defender_reserve() {
    crate::test_support::init_config();
    let entity = |uid, team_type, position, hp| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(team_type),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(Fight {
        version: Some(7),
        cur_round: Some(1),
        cur_wave: Some(1),
        max_round: Some(20),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 50), entity(-2, 2, 2, 200)],
            sub_entitys: vec![entity(-3, 2, 0, 120)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let skill_id = 9_900_083;
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
        TargetRequest {
            code: 210,
            raw: Vec::new(),
        },
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 307,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundEndFinalSettlement),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    runtime.catalog.insert(ParsedSkillEffect {
        skill_id,
        slots: vec![slot],
    });
    runtime.managers.battle_rule.extend_owned_skills([
        crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid: 10,
            skill_id,
        },
    ]);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    fn collect_effects(
        step: &sonettobuf::FightStep,
        out: &mut Vec<(Option<i32>, Option<i64>, Option<i64>)>,
    ) {
        for effect in &step.act_effect {
            out.push((
                effect.effect_type,
                effect.target_id,
                effect.entity.as_ref().and_then(|entity| entity.uid),
            ));
            if let Some(nested) = effect.fight_step.as_ref() {
                collect_effects(nested, out);
            }
        }
    }

    let mut effects = Vec::new();
    for step in &round.fight_step {
        collect_effects(step, &mut effects);
    }
    let change_hero = effects
        .iter()
        .position(|&(kind, _, entity_uid)| {
            kind == Some(sonettobuf::effect_type_enum::EffectType::Changehero as i32)
                && entity_uid == Some(-3)
        })
        .expect("reserve promotion emits CHANGEHERO for entering defender");
    let change_round = effects
        .iter()
        .position(|&(kind, _, _)| {
            kind == Some(sonettobuf::effect_type_enum::EffectType::Changeround as i32)
        })
        .expect("round emits CHANGEROUND");
    assert!(change_hero < change_round);
    let defenders = runtime.fight.defender.as_ref().unwrap();
    assert!(defenders.entitys.iter().any(|unit| unit.uid == Some(-3)));
    assert!(
        defenders
            .sub_entitys
            .iter()
            .all(|unit| unit.uid != Some(-3))
    );
    assert_eq!(runtime.managers.hp.current(-1), 0);
    assert_eq!(runtime.managers.hp.current(-3), 120);
    assert_eq!(round.is_finish, Some(false));
    assert_eq!(round.cur_round, Some(2));
}
