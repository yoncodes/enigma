use super::*;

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
fn terminal_during_next_round_preparation_preserves_round_start_dealt_cards_when_phase_two_ran() {
    crate::test_support::init_config();
    let mut runtime = late_terminal_runtime(9_900_070);
    let ultimate_skill = 31200133;
    {
        let attacker = &mut runtime.fight.attacker.as_mut().unwrap().entitys[0];
        attacker.ex_skill = Some(ultimate_skill);
        attacker.ex_point = Some(4);
        attacker.ex_point_max = Some(5);
        attacker.buffs.push(sonettobuf::BuffInfo {
            buff_id: Some(31390190),
            uid: Some(1),
            from_uid: Some(10),
            ..Default::default()
        });
    }
    runtime.managers = crate::engine::manager::BattleManagers::seeded(&runtime.fight);
    install_round_start_enemy_kill(&mut runtime, 10, 9_900_070);
    let mut gain_moxie = SkillEffectSlot::new(
        ParsedBehavior::new(20002, "AddExPoint", vec![1]),
        TargetRequest {
            code: 101,
            raw: Vec::new(),
        },
    );
    gain_moxie.conditions = vec![ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    gain_moxie.compiled_route = ConditionRoute::compile(&gain_moxie.conditions, Default::default());
    runtime.catalog.insert(ParsedSkillEffect {
        skill_id: 9_900_071,
        slots: vec![gain_moxie],
    });
    runtime.managers.battle_rule.extend_owned_skills([
        crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid: 10,
            skill_id: 9_900_071,
        },
    ]);
    let remaining = player_card(30230111);
    let dealt_phase_two = vec![
        player_card(30230121),
        player_card(30230111),
        player_card(30230121),
    ];
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![remaining.clone()],
                draw_pile: dealt_phase_two.clone(),
                deck_num: dealt_phase_two.len() as i32,
            },
        ))
        .unwrap();
    runtime
        .determinism
        .enqueue_card_draws(dealt_phase_two.clone());

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();
    let skills = |cards: &[sonettobuf::CardInfo]| {
        cards
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>()
    };

    assert_eq!(round.is_finish, Some(true));
    assert_eq!(skills(&round.before_cards2), skills(&[remaining]));
    assert_eq!(skills(&round.team_a_cards2), skills(&dealt_phase_two));
    assert!(
        !skills(&round.before_cards1).contains(&ultimate_skill),
        "DEALCARD1 ultimate must not be folded into before_cards1 on non-deferred terminal round: {:?}",
        skills(&round.before_cards1)
    );
    assert_eq!(skills(&round.team_a_cards1), vec![ultimate_skill]);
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

#[test]
fn temporary_card_expiration_runs_after_attacker_settlement_including_terminal_rounds() {
    use crate::engine::manager::card::{
        CardAddTemporary, CardCommand, CardSetup, TemporaryCardKind,
    };
    use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();

    for (defender_hp, expect_finish) in [(1_000_000, false), (1, true)] {
        let fight = Fight {
            version: Some(7),
            cur_round: Some(1),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    model_id: Some(3023),
                    current_hp: Some(1000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1000),
                        attack: Some(1000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(4062),
                        duration: Some(2),
                        uid: Some(500),
                        from_uid: Some(-1),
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
                    model_id: Some(1001),
                    current_hp: Some(defender_hp),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(defender_hp),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };

        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut runtime = BattleRuntime::new(catalog, fight, Default::default()).unwrap();
        let kept = player_card(30230111);
        runtime
            .managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![kept.clone(), kept.clone()],
                draw_pile: vec![kept.clone(), kept.clone(), kept.clone(), kept.clone()],
                deck_num: 4,
            }))
            .unwrap();
        runtime
            .managers
            .execute_card(CardCommand::AddTemporary(CardAddTemporary {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60300, "AddSpTempCard2"),
                },
                target_uid: 0,
                skill_id: 31446062,
                hero_id: None,
                source_skill_id: Some(30010702),
                reserve_id: 0,
                team_type: 1,
                kind: TemporaryCardKind::PrecastSkill,
            }))
            .unwrap();
        runtime.determinism.enqueue_card_draws(vec![
            kept.clone(),
            kept.clone(),
            kept.clone(),
            kept,
        ]);

        let request = BeginRoundRequest {
            opers: vec![sonettobuf::BeginRoundOper {
                oper_type: Some(crate::engine::manager::card::CardOpType::PlayCard.id()),
                param1: Some(1),
                to_id: Some(-1),
                ..Default::default()
            }],
            ..Default::default()
        };
        let round = runtime.build_begin_round_from_schedule(&request).unwrap();
        assert_eq!(round.is_finish, Some(expect_finish));

        let step_kinds = round
            .fight_step
            .iter()
            .flat_map(|step| &step.act_effect)
            .collect::<Vec<_>>();
        let buff_update_pos = step_kinds
            .iter()
            .position(|effect| {
                effect.effect_type == Some(EffectType::Buffupdate as i32)
                    && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(4062)
            })
            .expect("attacker SmallRoundEnd ticks Silence buff duration");
        let card_remove_pos = step_kinds
            .iter()
            .position(|effect| {
                effect.effect_type == Some(EffectType::Cardremove as i32)
                    && effect.reserve_str.as_deref() == Some("2")
            })
            .expect("temporary card expires via CARDREMOVE");
        assert!(
            buff_update_pos < card_remove_pos,
            "temporary card expiration must run after attacker settlement"
        );
        if !expect_finish {
            let round_end_pos = step_kinds
                .iter()
                .position(|effect| effect.effect_type == Some(EffectType::Roundend as i32))
                .expect("non-terminal round emits ROUNDEND");
            assert!(card_remove_pos < round_end_pos);
        } else {
            let next_cards = round
                .next_round_begin_step
                .iter()
                .flat_map(|step| &step.act_effect)
                .find(|effect| effect.effect_type == Some(EffectType::Cardspush as i32))
                .expect("terminal round emits CARDSPUSH");
            assert!(
                next_cards
                    .card_info_list
                    .iter()
                    .all(|card| card.skill_id != Some(31446062)),
                "expired temporary card must be absent from terminal CARDSPUSH"
            );
        }
    }
}
