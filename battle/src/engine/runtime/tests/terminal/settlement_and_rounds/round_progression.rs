use super::*;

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
fn survival_round_win_condition_finishes_with_victory_change_round_and_defender_dead() {
    use crate::engine::round::outcome::BattleOutcome;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(1001),
        team_type: Some(team_type),
        position: Some(1),
        current_hp: Some(100),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(Fight {
        battle_id: Some(117374140), // winCondition = "6#2"
        cur_round: Some(1),
        version: Some(7),
        attacker: Some(FightTeam {
            power: Some(20),
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.round_state.cur_round = 2;
    runtime.fight.cur_round = Some(2);
    let power_before = runtime.managers.player.power();

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(runtime.outcome(), BattleOutcome::Victory);
    assert_eq!(round.is_finish, Some(true));
    assert_eq!(round.cur_round, Some(3));
    assert_eq!(runtime.fight.cur_round, Some(3));
    assert_eq!(runtime.managers.hp.current(-1), 0);
    assert_eq!(round.power, Some(power_before));
    assert!(round.ai_use_cards.is_empty());

    let flat = round
        .fight_step
        .iter()
        .flat_map(|step| &step.act_effect)
        .collect::<Vec<_>>();
    let change_round_pos = flat
        .iter()
        .position(|effect| {
            effect.effect_type == Some(EffectType::Changeround as i32)
                && effect.effect_num == Some(3)
        })
        .expect("survival victory emits CHANGEROUND 3");
    let dead_pos = flat
        .iter()
        .position(|effect| {
            effect.effect_type == Some(EffectType::Dead as i32) && effect.target_id == Some(-1)
        })
        .expect("survival victory emits DEAD for living defender");
    assert!(change_round_pos < dead_pos);
    assert!(
        round
            .next_round_begin_step
            .iter()
            .flat_map(|step| &step.act_effect)
            .any(|effect| effect.effect_type == Some(EffectType::Cardspush as i32))
    );
}

#[test]
fn mid_round_defender_defeat_on_survival_battle_uses_standard_victory_without_change_round() {
    use crate::engine::manager::card::{CardCommand, CardSetup};
    use crate::engine::round::outcome::BattleOutcome;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let mut runtime = runtime(Fight {
        battle_id: Some(117374140), // winCondition = "6#2"
        cur_round: Some(1),
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3023),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1000),
                    attack: Some(1000),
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
                team_type: Some(2),
                position: Some(1),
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
    });
    runtime.round_state.cur_round = 2;
    runtime.fight.cur_round = Some(2);
    let card = player_card(30230111);
    runtime
        .managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card.clone()],
            draw_pile: vec![card],
            deck_num: 1,
        }))
        .unwrap();

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest {
            opers: vec![sonettobuf::BeginRoundOper {
                oper_type: Some(crate::engine::manager::card::CardOpType::PlayCard.id()),
                param1: Some(1),
                to_id: Some(-1),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();

    assert_eq!(runtime.outcome(), BattleOutcome::Victory);
    assert_eq!(round.is_finish, Some(true));
    assert_eq!(round.cur_round, Some(2));
    assert!(
        round
            .fight_step
            .iter()
            .flat_map(|step| &step.act_effect)
            .all(|effect| effect.effect_type != Some(EffectType::Changeround as i32)),
        "mid-round kill on a survival battle must not emit survival CHANGEROUND"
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

#[test]
fn round_end_special_target_victory_clears_living_defenders_without_change_round() {
    use crate::engine::round::outcome::BattleOutcome;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let mut runtime = runtime(Fight {
        battle_id: Some(1504), // winCondition = "9#150404"
        cur_round: Some(1),
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3023),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(150401),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(500),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(500),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            sp_entitys: vec![FightEntityInfo {
                uid: Some(-4),
                model_id: Some(150404),
                team_type: Some(2),
                position: Some(2),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.managers.hp.lose(-4, 100, 0, None);

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    assert_eq!(runtime.outcome(), BattleOutcome::Victory);
    assert_eq!(round.is_finish, Some(true));
    assert_eq!(round.cur_round, Some(1));
    assert_eq!(runtime.managers.hp.current(-1), 0);
    let effects: Vec<_> = round
        .fight_step
        .iter()
        .flat_map(|step| &step.act_effect)
        .collect();
    assert!(
        effects
            .iter()
            .all(|effect| effect.effect_type != Some(EffectType::Changeround as i32)),
        "V7 round-end special target victory must not emit CHANGEROUND"
    );
    assert!(
        effects.iter().any(|effect| {
            effect.effect_type == Some(EffectType::Dead as i32) && effect.target_id == Some(-1)
        }),
        "round-end special target victory must emit DEAD for surviving main defenders"
    );
}
