use super::*;

#[test]
fn action_queue_commit_collects_played_card_energy_as_inspiration() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(2240000),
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
                skill_id: Some(200),
                energy: Some(3),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 30,
        }))
        .unwrap();
    let features = managers.buff.active_features(&managers.hp);
    let tag = features
        .iter()
        .find(|feature| buff_act::is_kind(feature, buff_act::registry::BuffActKind::EmitterTag))
        .unwrap();
    let enabled = enable_rule_ops(
        crate::catalog::impromptu_definition(crate::test_support::game_data()),
        &managers.gauge,
        &features,
        99998,
    )
    .pop()
    .unwrap();
    let RuleOp::Command(BattleCommand::Emitter(command)) = enabled.emitter else {
        unreachable!()
    };
    managers.execute_emitter(command);
    for op in [enabled.team_energy, enabled.inspiration] {
        let RuleOp::Command(BattleCommand::Gauge(command)) = op else {
            unreachable!()
        };
        managers.execute_gauge(command).unwrap();
    }
    managers
        .execute_card(CardCommand::Play(CardPlay {
            origin: buff_act::feature_command_origin(tag).unwrap(),
            hand_index: 0,
            target_uid: None,
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }))
        .unwrap();

    let queue = crate::engine::round::command::PlayerActionQueue {
        team: 1,
        emitter_uid: 99998,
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
    };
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

    assert!(matches!(
        result.outcomes.as_slice(),
        [
            RuleOutcome::Gauge(change),
            RuleOutcome::Card(queued)
        ]
            if change.applied_delta == 3
                && queued.kind == crate::engine::manager::card::CardChangeKind::UseCardQueued
    ));
    assert!(matches!(
        result.events.as_slice(),
        [
            BattleEvent::ActionQueueSubmitted { .. },
            BattleEvent::ActionQueueCommitted {
                action_count: 1,
                ..
            },
            BattleEvent::GaugeChanged(_),
        ]
    ));
    assert_eq!(
        managers.gauge.get(inspiration_key(99998)).unwrap().current,
        3
    );
    assert_eq!(managers.card.queued_use_cards().len(), 1);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(steps.len(), 3);
    assert_eq!(steps[0].act_effect.len(), 3);
    assert_eq!(
        steps[0].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Usecards as i32)
    );
    assert_eq!(
        steps[0].act_effect[2].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Carddecknum as i32)
    );
    assert_eq!(
        steps[1].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Emitterenergychange as i32)
    );
    assert_eq!(steps[1].from_id, Some(0));
    assert_eq!(
        steps[2].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Addusecard as i32)
    );
    assert_eq!(steps[2].from_id, Some(0));
}

#[test]
fn impromptu_add_use_card_follows_action_queue_committed_expiry() {
    crate::test_support::init_config();
    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                model_id: Some(3066),
                current_hp: Some(100),
                buffs: vec![
                    sonettobuf::BuffInfo {
                        uid: Some(1001),
                        buff_id: Some(2240000),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    sonettobuf::BuffInfo {
                        uid: Some(1002),
                        buff_id: Some(306600112),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    fight.attacker.as_mut().unwrap().entitys[0].attr = Some(sonettobuf::HeroAttribute {
        hp: Some(100),
        attack: Some(100),
        ..Default::default()
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(306601111),
                    energy: Some(3),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 10,
            },
        ))
        .unwrap();
    let features = managers.buff.active_features(&managers.hp);
    let tag = features
        .iter()
        .find(|feature| feature.buff_id == 2240000)
        .unwrap();
    let enabled = enable_rule_ops(
        crate::catalog::impromptu_definition(crate::test_support::game_data()),
        &managers.gauge,
        &features,
        99998,
    )
    .pop()
    .unwrap();
    let RuleOp::Command(BattleCommand::Emitter(command)) = enabled.emitter else {
        unreachable!()
    };
    managers.execute_emitter(command);
    for op in [enabled.team_energy, enabled.inspiration] {
        let RuleOp::Command(BattleCommand::Gauge(command)) = op else {
            unreachable!()
        };
        managers.execute_gauge(command).unwrap();
    }
    managers
        .execute_card(CardCommand::Play(CardPlay {
            origin: buff_act::feature_command_origin(tag).unwrap(),
            hand_index: 0,
            target_uid: None,
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }))
        .unwrap();

    let queue = crate::engine::round::command::PlayerActionQueue {
        team: 1,
        emitter_uid: 99998,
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
    };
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
    assert_eq!(steps.len(), 4);
    assert_eq!(
        steps[1].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Emitterenergychange as i32)
    );
    assert_eq!(
        steps[2].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
    );
    assert_eq!(
        steps[3].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Addusecard as i32)
    );
}

#[test]
fn impromptu_inspiration_collection_follows_queue_preparation_and_precedes_commit_expiry() {
    crate::test_support::init_config();
    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                model_id: Some(3134),
                current_hp: Some(100),
                skill_group2: vec![313401214, 313401224, 313401234],
                buffs: vec![
                    sonettobuf::BuffInfo {
                        uid: Some(1001),
                        buff_id: Some(2240000),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    sonettobuf::BuffInfo {
                        uid: Some(1002),
                        buff_id: Some(306600112),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    fight.attacker.as_mut().unwrap().entitys[0].attr = Some(sonettobuf::HeroAttribute {
        hp: Some(100),
        attack: Some(100),
        ..Default::default()
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        crate::test_support::game_data(),
        [313401684, 313401214, 313401224],
        [],
    );
    managers
        .execute_card(CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![
                    CardInfo {
                        uid: Some(10),
                        skill_id: Some(313401684),
                        energy: Some(0),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(10),
                        skill_id: Some(313401214),
                        energy: Some(2),
                        ..Default::default()
                    },
                ],
                draw_pile: Vec::new(),
                deck_num: 10,
            },
        ))
        .unwrap();
    let features = managers.buff.active_features(&managers.hp);
    let enabled = enable_rule_ops(
        crate::catalog::impromptu_definition(crate::test_support::game_data()),
        &managers.gauge,
        &features,
        99998,
    )
    .pop()
    .unwrap();
    let RuleOp::Command(BattleCommand::Emitter(command)) = enabled.emitter else {
        unreachable!()
    };
    managers.execute_emitter(command);
    for op in [enabled.team_energy, enabled.inspiration] {
        let RuleOp::Command(BattleCommand::Gauge(command)) = op else {
            unreachable!()
        };
        managers.execute_gauge(command).unwrap();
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
                target_uid: Some(10),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(10),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        &[],
        1,
        99998,
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.drain.frames).unwrap();
    let commit_effects: Vec<_> = steps[1..5]
        .iter()
        .map(|step| step.act_effect[0].effect_type)
        .collect();
    assert_eq!(
        commit_effects,
        vec![
            Some(sonettobuf::effect_type_enum::EffectType::Playarounduprank as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Emitterenergychange as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Addusecard as i32),
        ]
    );
}

#[test]
fn player_actions_resolved_groups_visible_inspiration_thresholds() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(2240000),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(99998),
                    current_hp: Some(1),
                    buffs: vec![BuffInfo {
                        uid: Some(30),
                        buff_id: Some(31080151),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let features = managers.buff.active_features(&managers.hp);
    let tag = features
        .iter()
        .find(|feature| buff_act::is_kind(feature, buff_act::registry::BuffActKind::EmitterTag))
        .unwrap();
    let enabled = enable_rule_ops(
        crate::catalog::impromptu_definition(crate::test_support::game_data()),
        &managers.gauge,
        &features,
        99998,
    )
    .pop()
    .unwrap();
    let RuleOp::Command(BattleCommand::Emitter(command)) = enabled.emitter else {
        unreachable!()
    };
    managers.execute_emitter(command);
    for op in [enabled.team_energy, enabled.inspiration] {
        let RuleOp::Command(BattleCommand::Gauge(command)) = op else {
            unreachable!()
        };
        managers.execute_gauge(command).unwrap();
    }
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            buff_act::feature_command_origin(tag).unwrap(),
            inspiration_key(99998),
            crate::engine::manager::gauge::GaugeOperation::ChangeValue { delta: 6 },
        ))
        .unwrap();

    let activated = run_player_actions_resolved(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        1,
        99998,
    )
    .unwrap();

    assert_eq!(activated.outcomes.len(), 2);
    assert_eq!(
        activated
            .events
            .iter()
            .map(BattleEvent::kind)
            .collect::<Vec<_>>(),
        vec![
            EventKind::PlayerActionsResolved,
            EventKind::BuffAdded,
            EventKind::BuffAdded,
        ]
    );
    let steps = crate::engine::packet::timeline::project_test(&activated.frames).unwrap();
    assert_eq!(steps.len(), 1);
    let threshold = steps[0].act_effect[0].fight_step.as_ref().unwrap();
    assert_eq!(threshold.from_id, Some(10));
    assert_eq!(threshold.to_id, Some(99998));
    assert_eq!(threshold.act_id, Some(31080151));
    assert_eq!(threshold.act_effect.len(), 4);
    assert_eq!(
        threshold
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            sonettobuf::effect_type_enum::EffectType::Buffadd as i32,
            sonettobuf::effect_type_enum::EffectType::Emitternumchange as i32,
            sonettobuf::effect_type_enum::EffectType::Buffadd as i32,
            sonettobuf::effect_type_enum::EffectType::Emitternumchange as i32,
        ]
    );
    assert!(managers.buff.has_buff_id(99998, 31080152));
    assert!(managers.buff.has_buff_id(99998, 31080153));
    let plan = build_plan(&managers, 1, 99998).unwrap();
    let definition =
        crate::catalog::impromptu_definition(crate::test_support::game_data()).unwrap();
    assert_eq!(plan.skill_id, definition.skill_id());
    assert_eq!(plan.inspiration, 6);
    assert_eq!(plan.attack_count, 3);
    assert_eq!(plan.damage_rate, definition.damage_rate(6));

    let resolved = run_impromptu_resolved(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        ImpromptuResolution {
            team: 1,
            emitter_uid: 99998,
            critical_action_count: 0,
        },
    )
    .unwrap();

    assert_eq!(
        resolved
            .events
            .iter()
            .map(BattleEvent::kind)
            .collect::<Vec<_>>(),
        vec![EventKind::GaugeChanged, EventKind::ImpromptuResolved]
    );
    let steps = crate::engine::packet::timeline::project_test(&resolved.frames).unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(
        steps[0]
            .act_effect
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(sonettobuf::effect_type_enum::EffectType::Emitterskillend as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Emitterenergychange as i32),
        ]
    );
    assert_eq!(
        managers.gauge.get(inspiration_key(99998)).unwrap().current,
        0
    );
}

#[test]
fn impromptu_resolved_emits_energy_reset_before_condition_931_passives() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3117),
                current_hp: Some(100),
                team_type: Some(1),
                passive_skill: vec![31170141],
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(1),
                    num: Some(0),
                    max: Some(5),
                }],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(2240000),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            sp_entitys: vec![FightEntityInfo {
                uid: Some(99998),
                team_type: Some(1),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = crate::engine::skill::effect::catalog::global();
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(875, "EmitterTag"),
            },
            inspiration_key(99998),
            crate::engine::manager::gauge::GaugeOperation::Enable { max: None },
        ))
        .unwrap();
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(875, "EmitterTag"),
            },
            inspiration_key(99998),
            crate::engine::manager::gauge::GaugeOperation::ChangeValue { delta: 6 },
        ))
        .unwrap();

    let resolved = run_impromptu_resolved(
        &mut managers,
        &pool,
        catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        ImpromptuResolution {
            team: 1,
            emitter_uid: 99998,
            critical_action_count: 2,
        },
    )
    .unwrap();

    assert_eq!(
        managers.gauge.get(inspiration_key(99998)).unwrap().current,
        0
    );
    let steps = crate::engine::packet::timeline::project_test(&resolved.frames).unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(
        steps[0]
            .act_effect
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(sonettobuf::effect_type_enum::EffectType::Emitterskillend as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Emitterenergychange as i32),
        ]
    );
    assert_eq!(
        steps[1]
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .map(|step| step.act_id)
            .collect::<Vec<_>>(),
        vec![Some(31170141)]
    );
}

#[test]
fn idle_impromptu_finalizes_card_and_emitter_energy_once() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                team_type: Some(1),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(2_240_000),
                    from_uid: Some(10),
                    ..Default::default()
                }],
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
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let features = managers.buff.active_features(&managers.hp);
    let enabled = enable_rule_ops(
        crate::catalog::impromptu_definition(crate::test_support::game_data()),
        &managers.gauge,
        &features,
        99_998,
    )
    .pop()
    .unwrap();
    let RuleOp::Command(BattleCommand::Emitter(command)) = enabled.emitter else {
        unreachable!()
    };
    managers.execute_emitter(command);
    for op in [enabled.team_energy, enabled.inspiration] {
        let RuleOp::Command(BattleCommand::Gauge(command)) = op else {
            unreachable!()
        };
        managers.execute_gauge(command).unwrap();
    }

    let result = run_impromptu(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        1,
        99_998,
    )
    .unwrap();

    assert!(result.card_energy_finalized);
    let steps = crate::engine::packet::timeline::project_test(&result.drain.frames).unwrap();
    assert!(matches!(
        steps.as_slice(),
        [finalization]
            if finalization.act_effect.len() == 2
                && finalization.act_effect[0].effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Allocatecardenergy as i32)
                && finalization.act_effect[0].effect_num1 == Some(0)
                && finalization.act_effect[1].effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Emitterenergychange as i32)
                && finalization.act_effect[1].effect_num1 == Some(0)
    ));
}

#[test]
fn impromptu_owns_its_clear_after_owner_death_across_conduit() {
    init_config();
    let fighter = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1000),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut owner = fighter(10, 10_000);
    owner.buffs.push(BuffInfo {
        uid: Some(20),
        buff_id: Some(2240000),
        from_uid: Some(10),
        ..Default::default()
    });
    let mut emitter = fighter(99998, 10_000);
    emitter.buffs.push(BuffInfo {
        uid: Some(30),
        buff_id: Some(31080151),
        from_uid: Some(99998),
        ..Default::default()
    });
    emitter.buffs.push(BuffInfo {
        uid: Some(31),
        buff_id: Some(30480241),
        from_uid: Some(99998),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![owner, emitter],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![fighter(-1, 100_000), fighter(-2, 100_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let features = managers.buff.active_features(&managers.hp);
    let tag = features
        .iter()
        .find(|feature| buff_act::is_kind(feature, buff_act::registry::BuffActKind::EmitterTag))
        .unwrap();
    let enabled = enable_rule_ops(
        crate::catalog::impromptu_definition(crate::test_support::game_data()),
        &managers.gauge,
        &features,
        99998,
    )
    .pop()
    .unwrap();
    let RuleOp::Command(BattleCommand::Emitter(command)) = enabled.emitter else {
        unreachable!()
    };
    managers.execute_emitter(command);
    for op in [enabled.team_energy, enabled.inspiration] {
        let RuleOp::Command(BattleCommand::Gauge(command)) = op else {
            unreachable!()
        };
        managers.execute_gauge(command).unwrap();
    }
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            buff_act::feature_command_origin(tag).unwrap(),
            inspiration_key(99998),
            crate::engine::manager::gauge::GaugeOperation::ChangeValue { delta: 6 },
        ))
        .unwrap();
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let definition =
        crate::catalog::impromptu_definition(crate::test_support::game_data()).unwrap();
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_hidden_crits(definition.skill_id(), 99998, [true; 6]);

    let result = run_impromptu(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        1,
        99998,
    )
    .unwrap();

    assert!(result.card_energy_finalized);
    let card_energy_finalized = result.card_energy_finalized;
    let result = result.drain;

    assert!(managers.hp.current(-1) < 100_000);
    assert!(managers.hp.current(-2) < 100_000);
    assert_eq!(
        managers.gauge.get(inspiration_key(99998)).unwrap().current,
        0
    );
    assert!(
        result
            .events
            .iter()
            .any(|event| event.kind() == EventKind::ImpromptuResolved)
    );
    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::ImpromptuResolved {
            critical_action_count: 3,
            ..
        }
    )));
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(
        steps.first().unwrap().act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Allocatecardenergy as i32)
    );
    assert_eq!(steps.first().unwrap().act_effect.len(), 1);
    assert_eq!(
        steps.last().unwrap().act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Allocatecardenergy as i32)
    );
    assert_eq!(
        steps.last().unwrap().act_effect[1].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Emitterenergychange as i32)
    );

    let tag_owner_uid = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| buff_act::is_kind(feature, buff_act::registry::BuffActKind::EmitterTag))
        .unwrap()
        .owner_uid;
    let tag_owner_hp = managers.hp.current(tag_owner_uid);
    managers.hp.lose(tag_owner_uid, tag_owner_hp, 0, None);
    assert_eq!(managers.hp.current(tag_owner_uid), 0);
    assert!(
        managers
            .buff
            .active_features(&managers.hp)
            .iter()
            .filter(|feature| {
                buff_act::is_kind(feature, buff_act::registry::BuffActKind::EmitterTag)
            })
            .all(|feature| !feature.owner_alive)
    );
    let battle_catalog = managers.catalog();
    let conduit = run_conduit_phase(
        battle_catalog,
        crate::engine::runtime::schedule::ConduitPhase {
            fight: &fight,
            operations: &[],
        },
        &mut managers,
        &pool,
        &mut catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    assert!(conduit.frames.is_empty());
    let pending = run_pending_card_energy_clear(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        card_energy_finalized,
    )
    .unwrap();
    assert!(pending.frames.is_empty());
    assert!(steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Emitterfightnotify as i32)
        })
    }));
}

#[test]
fn impromptu_kill_defers_defender_card_cleanup_out_of_emitter_action() {
    init_config();
    let fighter = |uid, team_type, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1_000),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut owner = fighter(10, 1, 10_000);
    owner.buffs.push(BuffInfo {
        uid: Some(20),
        buff_id: Some(2240000),
        from_uid: Some(10),
        ..Default::default()
    });
    let mut emitter = fighter(99998, 1, 10_000);
    emitter.buffs.push(BuffInfo {
        uid: Some(30),
        buff_id: Some(31080151),
        from_uid: Some(99998),
        ..Default::default()
    });
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner, emitter],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![fighter(-1, 2, 1), fighter(-2, 2, 100_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![
                    CardInfo {
                        uid: Some(-1),
                        skill_id: Some(500),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(501),
                        ..Default::default()
                    },
                ],
            },
        ))
        .unwrap();
    let features = managers.buff.active_features(&managers.hp);
    let tag = features
        .iter()
        .find(|feature| buff_act::is_kind(feature, buff_act::registry::BuffActKind::EmitterTag))
        .unwrap();
    let enabled = enable_rule_ops(
        crate::catalog::impromptu_definition(crate::test_support::game_data()),
        &managers.gauge,
        &features,
        99998,
    )
    .pop()
    .unwrap();
    let RuleOp::Command(BattleCommand::Emitter(command)) = enabled.emitter else {
        unreachable!()
    };
    managers.execute_emitter(command);
    for op in [enabled.team_energy, enabled.inspiration] {
        let RuleOp::Command(BattleCommand::Gauge(command)) = op else {
            unreachable!()
        };
        managers.execute_gauge(command).unwrap();
    }
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            buff_act::feature_command_origin(tag).unwrap(),
            inspiration_key(99998),
            crate::engine::manager::gauge::GaugeOperation::ChangeValue { delta: 6 },
        ))
        .unwrap();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut determinism = RoundDeterminism::default();

    let result = run_impromptu(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        1,
        99998,
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 0);
    assert!(
        managers
            .card
            .ai_queue()
            .iter()
            .any(|card| card.uid == Some(-1)),
        "defeated defender card must remain in ai_queue until scheduled EntityCardCleanup"
    );
    fn has_remove_entity_cards(step: &sonettobuf::FightStep) -> bool {
        step.act_effect.iter().any(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
                || effect
                    .fight_step
                    .as_ref()
                    .is_some_and(has_remove_entity_cards)
        })
    }
    let steps = crate::engine::packet::timeline::project_test(&result.drain.frames).unwrap();
    assert!(
        !steps.iter().any(has_remove_entity_cards),
        "run_impromptu must defer REMOVEENTITYCARDS to scheduled EntityCardCleanup"
    );
}
