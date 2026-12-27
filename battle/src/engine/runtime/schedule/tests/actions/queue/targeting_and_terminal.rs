use super::*;

#[test]
fn dead_queued_target_retargets_the_next_living_enemy() {
    init_config();
    let card = CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(0),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(100),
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
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });
    let result = run_player_action_queue(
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
        0,
    )
    .unwrap();
    let effects = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .flat_map(|step| step.act_effect)
        .filter_map(|effect| effect.effect_type)
        .collect::<Vec<_>>();

    let target_uid = result.outcomes.iter().find_map(|outcome| {
        let RuleOutcome::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::ActionCompleted(action),
        ) = outcome
        else {
            return None;
        };
        (action.skill_id == 100).then_some(action.target_uid)
    });

    assert!(managers.card.hand().is_empty());
    assert_eq!(target_uid, Some(-2));
    assert!(!effects.contains(&(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32)));
    assert!(!effects.contains(&(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32)));
}

#[test]
fn dead_queued_target_is_preserved_for_non_explicit_logic_target() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(0),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    for skill_id in [30810226, 30570121, 313401214] {
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(skill_id),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 1,
            }))
            .unwrap();
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], []);
        let result = run_player_action_queue(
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
            0,
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let target_uid = steps
            .iter()
            .find(|step| step.act_id == Some(skill_id))
            .and_then(|step| step.to_id);
        assert_eq!(
            target_uid,
            Some(-1),
            "non-explicit logicTarget skill {skill_id} should preserve dead submitted target"
        );
    }
}

#[test]
fn cards_without_a_living_current_enemy_resolve_support_effects_or_only_grant_moxie() {
    init_config();
    let run = |is_support| {
        let fight = Fight {
            battle_id: Some(2514),
            cur_wave: Some(1),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point: Some(0),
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
            .execute_hp(crate::engine::manager::hp::HpCommand::Kill(
                crate::engine::manager::hp::HpKill {
                    origin: CARD_PLAY_ORIGIN,
                    source_uid: 10,
                    target_uid: -1,
                    config_effect: 1,
                },
            ))
            .unwrap();
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 1,
            }))
            .unwrap();
        assert!(managers.wave.has_next_wave());
        assert!(!crate::engine::round::outcome::battle_ended(
            &fight, &pool, &managers
        ));
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::from_spec(
                    BehaviorSpec::new(20002, "AddExPoint"),
                    vec![1],
                    Vec::new(),
                ),
                TargetRequest::self_only(),
            )],
        });
        if is_support {
            catalog.insert_logic_target(
                100,
                crate::engine::skill::target::request::SOURCE_TARGET_CODE,
            );
        } else {
            catalog.insert_logic_target(100, 201);
            catalog.insert_damage_rate(100, 1_000);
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
            [RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            }],
            &[],
            1,
            0,
        )
        .unwrap()
        .drain;
        (result, managers)
    };

    let (support, support_managers) = run(true);
    assert_eq!(support_managers.ex_point.get(10), 2);
    assert!(support.outcomes.iter().any(|outcome| matches!(
        outcome,
        RuleOutcome::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::ActionCompleted(action)
        ) if action.skill_id == 100
    )));

    let (attack, attack_managers) = run(false);
    assert_eq!(attack_managers.ex_point.get(10), 1);
    let steps = crate::engine::packet::timeline::project_test(&attack.frames).unwrap();
    let invalid = steps
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32)
            })
        })
        .unwrap();
    assert_eq!(invalid.from_id, Some(10));
    assert_eq!(invalid.act_effect[0].config_effect, Some(-1));
    let invalid_index = steps.iter().position(|step| step == invalid).unwrap();
    let reward_index = steps
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
            })
        })
        .unwrap();
    assert!(invalid_index < reward_index);
}

#[test]
fn terminal_player_action_stops_the_remaining_action_queue() {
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
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1_000), entity(20, 1_000)],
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
            hand: vec![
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
            deck_num: 2,
        }))
        .unwrap();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });
    catalog.insert_logic_target(100, 201);
    catalog.insert_damage_rate(100, 1_000);
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert_logic_target(
        200,
        crate::engine::skill::target::request::SOURCE_TARGET_CODE,
    );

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

    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(managers.ex_point.get(20), 0);
    assert!(!result.outcomes.iter().any(|outcome| matches!(
        outcome,
        RuleOutcome::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::ActionCompleted(action)
        ) if action.skill_id == 200
    )));
}

#[test]
fn side_owned_support_card_reports_defeated_opponents_during_wave_transition() {
    init_config();
    let fight = Fight {
        battle_id: Some(2514),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_hp(crate::engine::manager::hp::HpCommand::Kill(
            crate::engine::manager::hp::HpKill {
                origin: CARD_PLAY_ORIGIN,
                source_uid: 10,
                target_uid: -1,
                config_effect: 1,
            },
        ))
        .unwrap();
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(0),
                skill_id: Some(100),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();
    assert!(managers.wave.has_next_wave());
    assert!(!crate::engine::round::outcome::battle_ended(
        &fight, &pool, &managers
    ));
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });
    catalog.insert_logic_target(
        100,
        crate::engine::skill::target::request::SOURCE_TARGET_CODE,
    );

    let result = run_player_phase(
        &fight,
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [RoundCommand::PlayCard {
            card_index: 0,
            target_uid: Some(-1),
            chosen_skill_id: None,
            recorded_skill: None,
        }],
        &[],
        1,
        0,
    )
    .unwrap()
    .drain;
    let invalid = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32)
            })
        })
        .unwrap();
    assert_eq!(invalid.act_effect[0].config_effect, Some(-1));
}
