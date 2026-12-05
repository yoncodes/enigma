use super::*;

mod rank_by_tag;

fn queue_from_played(
    managers: &BattleManagers,
    team: i32,
    emitter_uid: i64,
) -> crate::engine::round::command::PlayerActionQueue {
    crate::engine::round::command::PlayerActionQueue {
        team,
        emitter_uid,
        actions: managers
            .card
            .played()
            .iter()
            .map(|played| {
                let mut card = played.card.clone();
                card.skill_id = Some(played.skill_id);
                crate::engine::round::command::PlayerQueuedAction::Card(Box::new(card))
            })
            .collect(),
    }
}

#[test]
fn next_player_action_index_follows_generated_casts() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3097),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![30970161],
                skill_group1: vec![30970111, 30970112, 30970113],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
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
                skill_id: Some(30970113),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let player = run_player_phase(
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
        99_998,
    )
    .unwrap();
    let [generated] = managers.card.queued_use_cards() else {
        panic!("expected one generated cast");
    };
    assert_eq!(generated.card.skill_id, Some(30970171));
    assert_eq!(generated.card_index, 2);
    assert_eq!(player.next_action_index, 3);
}

#[test]
fn action_queue_commit_selects_everecho_group_for_its_enabling_buff() {
    init_config();
    for (initial_group, buff, expected_group) in [
        (2, None, 1),
        (
            1,
            Some(BuffInfo {
                uid: Some(20),
                buff_id: Some(31450121),
                from_uid: Some(10),
                ..Default::default()
            }),
            2,
        ),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3145),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![31450141],
                    buffs: buff.into_iter().collect(),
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
                    skill_id: Some(100),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 1,
            }))
            .unwrap();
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
        managers
            .conduit
            .execute(
                crate::engine::manager::conduit::ConduitCommand::SelectGroup {
                    source_uid: 10,
                    group: initial_group,
                },
            )
            .unwrap();
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let queue = queue_from_played(&managers, 1, 99_998);

        let result = run_action_queue_committed(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            queue,
            &Default::default(),
            &[],
        )
        .unwrap();

        let changes = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::Conduit(
                    crate::engine::manager::conduit::ConduitChange::SkillGroupChanged {
                        origin,
                        source_uid,
                        group,
                        ..
                    },
                ) if origin.key.opcode == 60293 => Some((*source_uid, *group)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(changes, [(10, expected_group)]);
        assert_eq!(managers.conduit.selected_group(10), Some(expected_group));

        fn collect_group_changes<'a>(
            step: &'a sonettobuf::FightStep,
            changes: &mut Vec<&'a sonettobuf::ActEffect>,
        ) {
            for effect in &step.act_effect {
                if effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Deviceskillindex as i32)
                    && effect.config_effect == Some(60293)
                {
                    changes.push(effect);
                }
                if let Some(nested) = effect.fight_step.as_ref() {
                    collect_group_changes(nested, changes);
                }
            }
        }
        let mut projected = Vec::new();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        for step in &steps {
            collect_group_changes(step, &mut projected);
        }
        let [effect] = projected.as_slice() else {
            panic!("expected one configured conduit group change")
        };
        assert_eq!(effect.target_id, Some(10));
        assert_eq!(effect.effect_num, Some(expected_group));
        assert_eq!(effect.team_type, Some(1));
    }
}

#[test]
fn action_queue_commit_records_cards_in_an_independent_buff_act_frame() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(33),
                    buff_id: Some(31130101),
                    from_uid: Some(10),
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

    let queue = queue_from_played(&managers, 1, 99_998);
    let result = run_action_queue_committed(
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        queue,
        &Default::default(),
        &[],
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();

    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].act_effect.len(), 3);
    let marker = &steps[1].act_effect[0];
    assert_eq!(
        marker.effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Fightstep as i32)
    );
    let nested = marker.fight_step.as_ref().unwrap();
    assert_eq!(nested.act_id, Some(31130101));
    assert_eq!(nested.from_id, Some(10));
    assert_eq!(nested.to_id, Some(10));
    assert_eq!(nested.act_effect[0].buff.as_ref().unwrap().uid, Some(33));
}

#[test]
fn action_queue_prepares_card_ranks_before_expiring_the_committed_teams_buffs() {
    use crate::engine::manager::eureka::EUREKA_RESOURCE_ID;

    init_config();
    let entity = |uid, team_type, buff_uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        buffs: vec![BuffInfo {
            uid: Some(buff_uid),
            buff_id: Some(31390190),
            from_uid: Some(uid),
            duration: Some(1),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    skill_group2: vec![31340121, 31340122, 31340123],
                    ..entity(10, 1, 31)
                },
                FightEntityInfo {
                    model_id: Some(3039),
                    passive_skill: vec![303901441],
                    skill_group1: vec![303901111, 303901121, 303901131],
                    power_infos: vec![PowerInfo {
                        power_id: Some(EUREKA_RESOURCE_ID),
                        num: Some(1),
                        max: Some(10),
                    }],
                    ..entity(20, 1, 32)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                current_hp: Some(100_000),
                ..entity(-1, 2, 33)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: [(10, 31340168), (20, 303901121), (10, 31340121)]
                .into_iter()
                .map(|(uid, skill_id)| CardInfo {
                    uid: Some(uid),
                    skill_id: Some(skill_id),
                    ..Default::default()
                })
                .collect(),
            draw_pile: Vec::new(),
            deck_num: 3,
        }))
        .unwrap();

    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31340168, 31340122, 303901131, 303901441],
        [],
    );
    let result = run_player_action_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        (0..3).map(|_| CardPlay {
            origin: CARD_PLAY_ORIGIN,
            hand_index: 0,
            target_uid: Some(-1),
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }),
        1,
        99_998,
    )
    .unwrap();

    assert!(managers.buff.snapshot(10, 31).is_none());
    assert!(managers.buff.snapshot(20, 32).is_none());
    assert!(managers.buff.snapshot(-1, 33).is_some());
    let rank_changes = result
        .outcomes
        .iter()
        .enumerate()
        .filter_map(|(index, outcome)| match outcome {
            RuleOutcome::Card(cards) if !cards.rank_results.is_empty() => {
                Some((index, cards.origin.unwrap().key.opcode))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let (expired, removed) = result
        .outcomes
        .iter()
        .enumerate()
        .find_map(|(index, outcome)| match outcome {
            RuleOutcome::Buff(changes) if changes.origin.key.opcode == 107 => Some((
                index,
                changes
                    .change
                    .removed
                    .iter()
                    .map(|removed| (removed.target_uid, removed.buff.uid))
                    .collect::<Vec<_>>(),
            )),
            _ => None,
        })
        .unwrap();
    assert_eq!(removed, vec![(10, Some(31)), (20, Some(32))]);
    assert_eq!(managers.eureka.get(20, EUREKA_RESOURCE_ID).current, 0);
    assert_eq!(managers.card.played()[1].skill_id, 303901131);
    assert_eq!(managers.card.played()[2].skill_id, 31340122);
    assert!(
        matches!(rank_changes.as_slice(), [(eureka, 60265), (prepared, 60247)] if eureka < prepared && *prepared < expired)
    );
}

#[test]
fn active_precast_card_publishes_moxie_after_its_card_indexed_skill() {
    init_config();
    let fight = Fight {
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
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(100),
                temp_card: Some(true),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 30,
        }))
        .unwrap();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        )],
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
            origin: crate::engine::manager::card::CARD_PLAY_ORIGIN,
            hand_index: 0,
            target_uid: None,
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }],
        1,
        0,
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();

    assert_eq!(steps.len(), 3);
    assert_eq!(steps[0].act_effect.len(), 3);
    assert_eq!(steps[1].act_id, Some(100));
    assert_eq!(steps[1].card_index, Some(1));
    assert_eq!(steps[2].act_id, Some(0));
    assert_eq!(steps[2].act_effect[0].target_id, Some(10));
    assert_eq!(
        steps[2].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
    );
    assert_eq!(managers.ex_point.get(10), 2);
}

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
