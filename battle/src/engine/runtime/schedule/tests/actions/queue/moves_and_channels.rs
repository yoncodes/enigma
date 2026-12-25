use super::*;

#[test]
fn repeated_play_index_tracks_the_composed_mutating_hand() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![100, 101],
                skill_group2: vec![200],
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
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(200),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 3,
        }))
        .unwrap();
    let mut catalog = SkillEffectCatalog::default();
    for skill_id in [100, 101, 200] {
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: Vec::new(),
        });
        catalog.insert_logic_target(
            skill_id,
            crate::engine::skill::target::request::SOURCE_TARGET_CODE,
        );
    }

    let result = run_player_phase(
        &fight,
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [
            RoundCommand::PlayCard {
                card_index: 2,
                target_uid: None,
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: None,
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        &[],
        1,
        0,
    )
    .unwrap()
    .drain;

    let completed = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::SkillLifecycle(
                crate::engine::skill::action::SkillLifecycle::ActionCompleted(action),
            ) => Some(action.skill_id),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(completed, vec![200, 101]);
    assert!(managers.card.hand().is_empty());
}

#[test]
fn queued_move_settles_moxie_in_input_order() {
    init_config();
    let entity = |uid, skills| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        ex_point: Some(0),
        skill_group1: skills,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, vec![100]), entity(20, vec![200, 201])],
            assist_boss: Some(sonettobuf::FightEntityInfo {
                model_id: Some(1),
                ..entity(-100, vec![100])
            }),
            assist_boss_info: Some(sonettobuf::AssistBossInfo {
                skills: vec![sonettobuf::AssistBossSkillInfo {
                    skill_id: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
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
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        )],
    });

    for (move_first, assist) in [(true, false), (false, false), (true, true)] {
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: [(20, 200), (10, 101), (20, 200), (10, 100)]
                    .into_iter()
                    .map(|(uid, skill_id)| CardInfo {
                        uid: Some(uid),
                        skill_id: Some(skill_id),
                        ..Default::default()
                    })
                    .collect(),
                draw_pile: Vec::new(),
                deck_num: 30,
            }))
            .unwrap();
        let move_card = RoundCommand::MoveCard {
            from_index: 0,
            to_index: 1,
        };
        let play_card = if assist {
            RoundCommand::UseAssistBoss {
                skill_id: 100,
                target_uid: None,
            }
        } else {
            RoundCommand::PlayCard {
                card_index: if move_first { 2 } else { 3 },
                target_uid: None,
                chosen_skill_id: None,
                recorded_skill: None,
            }
        };
        let commands = if move_first {
            [move_card, play_card]
        } else {
            [play_card, move_card]
        };
        let result = run_player_phase(
            &fight,
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            commands,
            &[],
            1,
            crate::engine::manager::emitter::UID,
        )
        .unwrap()
        .drain;
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let skill = steps
            .iter()
            .position(|step| step.act_id == Some(100))
            .unwrap();
        let reward = steps
            .iter()
            .position(|step| {
                step.act_effect.iter().any(|effect| {
                    effect.effect_type
                        == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
                        && effect.target_id == Some(20)
                        && effect.effect_num == Some(2)
                })
            })
            .unwrap();
        assert_eq!(reward < skill, move_first);
        assert_eq!(managers.ex_point.get(20), 2);
        assert_eq!(managers.card.hand()[1].skill_id, Some(201));
        let assist_uses = managers.card.played_skill_counts(-100);
        assert_eq!(
            assist_uses.as_slice(),
            if assist { &[(100, 1)][..] } else { &[] }
        );
    }
}

#[test]
fn cast_channel_releases_and_expires_on_a_move_only_turn() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3113),
                    team_type: Some(1),
                    current_hp: Some(100),
                    skill_group1: vec![31130111],
                    buffs: vec![BuffInfo {
                        uid: Some(30),
                        buff_id: Some(31130131),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(40),
                        buff_id: Some(832400103),
                        from_uid: Some(20),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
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
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let first = CardInfo {
        uid: Some(10),
        skill_id: Some(31130111),
        ..Default::default()
    };
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                first.clone(),
                CardInfo {
                    uid: Some(20),
                    skill_id: Some(31130121),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 0,
        }))
        .unwrap();
    managers
        .execute_card(CardCommand::RecordCastChannel(
            crate::engine::manager::card::CardRecordCastChannel {
                origin: CARD_PLAY_ORIGIN,
                buff_uid: 30,
                cards: vec![first],
            },
        ))
        .unwrap();
    let phase = run_player_phase(
        &fight,
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [RoundCommand::MoveCard {
            from_index: 0,
            to_index: 1,
        }],
        &[],
        1,
        99_998,
    )
    .unwrap();

    let [queued] = managers.card.queued_use_cards() else {
        panic!("expected one memorized card to be released");
    };
    assert_eq!(queued.card.skill_id, Some(31130111));
    let outcomes = &phase.drain.outcomes;
    let queued_at = outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Card(changes) if changes.queued_use_card.is_some()
            )
        })
        .unwrap();
    let removed_at = outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Buff(changes)
                    if changes.change.removed.iter().any(|removed| removed.buff.uid == Some(30))
            )
        })
        .unwrap();
    assert!(queued_at < removed_at);
    assert!(outcomes.iter().any(|outcome| matches!(
        outcome,
        RuleOutcome::SkillLifecycle(crate::engine::skill::action::SkillLifecycle::ActionCompleted(action))
            if action.skill_id == 31130111
    )));
    assert!(!managers.buff.has_buff_id(10, 31130131));
    assert!(managers.card.cast_channel(30).is_none());
    assert!(managers.buff.has_buff_id(20, 832400103));
}

#[test]
fn terminal_player_action_settles_the_trailing_move() {
    init_config();
    let entity = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::default();
    for skill_id in [100, 200, 31130151] {
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: Vec::new(),
        });
    }
    catalog.insert_logic_target(100, 201);
    catalog.insert_damage_rate(100, 1_000);

    for generated in [false, true] {
        let mut caster = entity(10, 1_000);
        if generated {
            caster.buffs.push(BuffInfo {
                uid: Some(30),
                buff_id: Some(31130131),
                from_uid: Some(10),
                ..Default::default()
            });
        }
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![caster, entity(20, 1_000)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, 1)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![card(10, 100), card(20, 200), card(10, 101)],
                draw_pile: Vec::new(),
                deck_num: 0,
            }))
            .unwrap();
        if generated {
            managers
                .execute_card(CardCommand::RecordCastChannel(
                    crate::engine::manager::card::CardRecordCastChannel {
                        origin: CARD_PLAY_ORIGIN,
                        buff_uid: 30,
                        cards: vec![card(20, 200)],
                    },
                ))
                .unwrap();
        }
        let result = run_player_phase(
            &fight,
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [
                RoundCommand::PlayCard {
                    card_index: 0,
                    target_uid: Some(-1),
                    chosen_skill_id: None,
                    recorded_skill: None,
                },
                RoundCommand::MoveCard {
                    from_index: 0,
                    to_index: 1,
                },
            ],
            &[],
            1,
            0,
        )
        .unwrap()
        .drain;
        assert_eq!(
            managers.card.queued_use_cards().len(),
            usize::from(generated)
        );
        assert_eq!(managers.hp.current(-1), 0);
        assert_eq!(managers.ex_point.get(20), 1);
        assert!(!result.outcomes.iter().any(|outcome| matches!(
            outcome,
            RuleOutcome::SkillLifecycle(crate::engine::skill::action::SkillLifecycle::ActionCompleted(action))
                if action.skill_id == 200
        )));
    }
}

#[test]
fn queued_move_does_not_grant_moxie_to_a_special_resource() {
    init_config();
    let entity = |uid, skills, ex_point_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        ex_point: Some(0),
        ex_point_type: Some(ex_point_type),
        skill_group1: skills,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, vec![100], 0),
                entity(
                    20,
                    vec![200, 201],
                    crate::engine::manager::ex_point::ExPointKind::Synchronization.as_wire(),
                ),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(20),
                    skill_id: Some(200),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(20),
                    skill_id: Some(200),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 30,
        }))
        .unwrap();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });

    run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [RoundCommand::MoveCard {
            from_index: 0,
            to_index: 1,
        }],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(20), 0);
    assert_eq!(managers.card.hand()[1].skill_id, Some(201));
}
