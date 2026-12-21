use super::*;

#[test]
fn scheduled_round_phase_cleanup_policy_defers_player_cleanup_out_of_the_death_frame() {
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(1),
        attr: Some(HeroAttribute {
            hp: Some(1),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card(100)],
            draw_pile: vec![card(200)],
            deck_num: 2,
        }))
        .unwrap();
    managers.card.add_temp_card_for(10, 300, None, 0, 1);
    managers
        .execute_card(CardCommand::SetTeamCards(
            crate::engine::manager::card::CardSetTeamCards {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestTeamCards"),
                },
                cards: vec![card(400)],
            },
        ))
        .unwrap();
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![CardInfo {
                    uid: Some(-1),
                    skill_id: Some(500),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![
            SkillEffectSlot::new(
                ParsedBehavior::from_spec(
                    BehaviorSpec::new(30005, "LostLife"),
                    vec![1, AttrId::CurrentHp as i32, 1000],
                    Vec::new(),
                ),
                TargetRequest::self_only(),
            ),
            SkillEffectSlot::new(
                ParsedBehavior::from_spec(
                    BehaviorSpec::new(30014, "OriginDamage"),
                    vec![0, AttrId::CurrentHp as i32, 0],
                    Vec::new(),
                ),
                TargetRequest::self_only(),
            ),
        ],
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 100,
    }
    .into();
    invocation.target = SkillTarget::Explicit(10);
    let make_queue = || {
        VecDeque::from([QueuedOp {
            op: RuleOp::Skill(invocation.clone()),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: None,
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        }])
    };

    // Under ScheduledRoundPhase, attacker cards stay intact in the death frame and are removed
    // later by schedule::run_entity_card_cleanup.
    let mut scheduled_managers = managers.clone();
    let mut scheduled_queue = make_queue();
    let scheduled = drain_queue(
        BattleAccess::new(
            &mut scheduled_managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut scheduled_queue,
        Vec::new(),
        DefenderCardCleanupOwner::ScheduledRoundPhase,
    )
    .unwrap();
    assert!(!scheduled_managers.card.hand().is_empty());
    assert!(!scheduled_managers.card.draw_pile().is_empty());
    assert!(!scheduled_managers.card.generated().is_empty());
    assert!(!scheduled_managers.card.team_cards().is_empty());
    let scheduled_steps = crate::engine::packet::timeline::project_test(&scheduled.frames).unwrap();
    let has_in_frame_removal = scheduled_steps[0].act_effect.iter().any(|effect| {
        effect.fight_step.as_ref().is_some_and(|nested| {
            nested.act_effect.iter().any(|inner| {
                inner.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
            })
        })
    });
    assert!(!has_in_frame_removal);

    let phase_cleanup = crate::engine::runtime::schedule::run_entity_card_cleanup(
        &mut scheduled_managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [10],
    )
    .unwrap();
    assert!(scheduled_managers.card.hand().is_empty());
    assert!(scheduled_managers.card.draw_pile().is_empty());
    assert!(scheduled_managers.card.generated().is_empty());
    assert!(scheduled_managers.card.team_cards().is_empty());
    assert_eq!(scheduled_managers.card.ai_queue()[0].uid, Some(-1));
    let phase_steps = crate::engine::packet::timeline::project_test(&phase_cleanup.frames).unwrap();
    let phase_effects = phase_steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .flat_map(|effect| {
            effect
                .fight_step
                .iter()
                .flat_map(|nested| nested.act_effect.iter())
        })
        .map(|effect| (effect.effect_type, effect.target_id, effect.team_type))
        .collect::<Vec<_>>();
    assert_eq!(
        phase_effects,
        vec![(
            Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32),
            Some(10),
            Some(1),
        )]
    );

    // Under DeathAction, attacker card removal stays inside the death frame.
    let mut queue = make_queue();
    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        Vec::new(),
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    assert!(managers.card.hand().is_empty());
    assert!(managers.card.draw_pile().is_empty());
    assert!(managers.card.generated().is_empty());
    assert!(managers.card.team_cards().is_empty());
    assert_eq!(managers.card.ai_queue()[0].uid, Some(-1));

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let effects = &steps[0].act_effect;
    let death = effects
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Dead as i32)
                && effect.target_id == Some(10)
        })
        .unwrap();
    let removal = effects[death + 1].fight_step.as_ref().unwrap();
    assert_eq!(
        effects[death + 1].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Fightstep as i32)
    );
    assert_eq!(
        removal
            .act_effect
            .iter()
            .map(|effect| (effect.effect_type, effect.target_id, effect.team_type))
            .collect::<Vec<_>>(),
        vec![(
            Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32),
            Some(10),
            Some(1),
        )]
    );
}

#[test]
fn defeated_conduit_owner_waits_for_round_end_roster_refresh() {
    crate::test_support::init_config();
    let entity = |uid, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 3144), entity(11, 3156)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Hp(
            crate::engine::manager::hp::HpCommand::Kill(crate::engine::manager::hp::HpKill {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestConduitDeath"),
                },
                source_uid: -1,
                target_uid: 10,
                config_effect: 1,
            }),
        ))],
    )
    .unwrap();

    assert_eq!(managers.conduit.selected_group(10), Some(1));
    assert_eq!(managers.conduit.selected_group(11), Some(1));
    assert!(!managers.conduit.selected_skills(11).unwrap().is_empty());
    assert!(!result.outcomes.iter().any(|outcome| matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::Conduit(
            crate::engine::manager::conduit::ConduitChange::RosterRefreshed(_)
        )
    )));

    fn has_init_device(effects: &[sonettobuf::ActEffect]) -> bool {
        effects.iter().any(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Initdevice as i32)
                || effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|step| has_init_device(&step.act_effect))
        })
    }
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert!(!steps.iter().any(|step| has_init_device(&step.act_effect)));
}

#[test]
fn non_action_death_settles_after_its_reaction_and_card_cleanup() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3002),
                team_type: Some(1),
                current_hp: Some(10_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(100101),
                team_type: Some(2),
                current_hp: Some(1),
                passive_skill: vec![2345],
                ..Default::default()
            }],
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
                cards: vec![CardInfo {
                    uid: Some(-1),
                    skill_id: Some(500),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestDeathSettlement"),
    };
    let result = run(
        &mut managers,
        &pool,
        &SkillEffectCatalog::from_fight(config::configs::get(), &fight),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Hp(
            crate::engine::manager::hp::HpCommand::Kill(crate::engine::manager::hp::HpKill {
                origin,
                source_uid: 10,
                target_uid: -1,
                config_effect: 1,
            }),
        ))],
    )
    .unwrap();

    fn collect(step: &sonettobuf::FightStep, order: &mut Vec<&'static str>) {
        if step.act_id == Some(2345) {
            order.push("reaction");
        }
        for effect in &step.act_effect {
            match effect.effect_type {
                Some(value)
                    if value
                        == sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32 =>
                {
                    order.push("cleanup");
                }
                Some(value) if value == sonettobuf::effect_type_enum::EffectType::Dead as i32 => {
                    order.push("death");
                }
                _ => {}
            }
            if let Some(child) = effect.fight_step.as_ref() {
                collect(child, order);
            }
        }
    }

    let mut order = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
        collect(&step, &mut order);
    }
    assert_eq!(order, ["reaction", "cleanup", "death"]);
    assert!(!managers.card.has_uncleaned_ai_cards(-1));
}

#[test]
fn subscriber_group_finishes_before_death_settlement() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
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
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    model_id: Some(3144),
                    current_hp: Some(1),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(3156),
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
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![CardInfo {
                    uid: Some(-1),
                    skill_id: Some(500),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();
    let trigger = SkillOpTrigger::Event(BattleEvent::Kind(
        crate::engine::event::kind::EventKind::RoundEndEntitySettlement,
    ));
    let mut frames = Vec::new();
    let root = push_root(&mut frames, FrameOwner::EventRule, frame_trigger(&trigger));
    let queued = |op| QueuedOp {
        op,
        trigger: trigger.clone(),
        skill_execution: None,
        frame_path: Some(root.clone()),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: Some(SubscriberContext::new(-1)),
        caster_frame: None,
    };
    let mut reactions = ReactionBatch {
        after_publish: vec![
            queued(RuleOp::BuffFeatureMarker(
                crate::engine::manager::buff::BuffMarkerResult::new(-1, 137, 1, 701),
            )),
            queued(RuleOp::Command(BattleCommand::Hp(
                crate::engine::manager::hp::HpCommand::Kill(crate::engine::manager::hp::HpKill {
                    origin: CommandOrigin {
                        domain: RuleDomain::BuffAct,
                        key: DefinitionKey::new(701, "TestDamage"),
                    },
                    source_uid: 10,
                    target_uid: -1,
                    config_effect: 1,
                }),
            ))),
            queued(RuleOp::Command(BattleCommand::Hp(
                crate::engine::manager::hp::HpCommand::Heal(crate::engine::manager::hp::HpHeal {
                    origin: CommandOrigin {
                        domain: RuleDomain::BuffAct,
                        key: DefinitionKey::new(702, "TestRevive"),
                    },
                    source_uid: 10,
                    target_uid: -1,
                    amount: 1,
                    config_effect: 1,
                    kind: crate::engine::manager::hp::HpHealKind::Revive,
                }),
            ))),
            queued(RuleOp::Command(BattleCommand::Hp(
                crate::engine::manager::hp::HpCommand::Kill(crate::engine::manager::hp::HpKill {
                    origin: CommandOrigin {
                        domain: RuleDomain::BuffAct,
                        key: DefinitionKey::new(703, "TestDamageAgain"),
                    },
                    source_uid: 11,
                    target_uid: -1,
                    config_effect: 1,
                }),
            ))),
        ],
        after_settlement: vec![queued(RuleOp::BuffFeatureMarker(
            crate::engine::manager::buff::BuffMarkerResult::new(-1, 357, 2, 702),
        ))],
        ..Default::default()
    };
    reactions.assign_subscriber_death_groups(None);
    let mut queue = reactions.into_ordered().into();
    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    fn collect(step: &sonettobuf::FightStep, order: &mut Vec<&'static str>) {
        for effect in &step.act_effect {
            match (effect.buff_act_id, effect.effect_type) {
                (Some(701), _) => order.push("first"),
                (Some(702), _) => order.push("second"),
                (_, Some(value))
                    if value
                        == sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32 =>
                {
                    order.push("cleanup");
                }
                (_, Some(value))
                    if value == sonettobuf::effect_type_enum::EffectType::Dead as i32 =>
                {
                    order.push("death");
                }
                _ => {}
            }
            if let Some(child) = effect.fight_step.as_ref() {
                collect(child, order);
            }
        }
    }

    let mut order = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
        collect(&step, &mut order);
    }
    assert_eq!(order, ["first", "cleanup", "second", "death"]);
    assert_eq!(
        result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                crate::engine::runtime::executor::RuleOutcome::DeathSettlement(death) => {
                    Some(death.transition())
                }
                _ => None,
            })
            .collect::<Vec<_>>(),
        [crate::engine::manager::hp::DeathTransition {
            source_uid: 11,
            target_uid: -1,
        }]
    );
    assert_eq!(managers.conduit.selected_group(-1), Some(1));
    assert_eq!(managers.conduit.selected_group(-2), Some(1));
    assert!(!result.outcomes.iter().any(|outcome| matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::Conduit(
            crate::engine::manager::conduit::ConduitChange::RosterRefreshed(_)
        )
    )));
}

#[test]
fn death_triggered_summon_cleans_up_same_team_pending_death_cards_before_summon_entry() {
    crate::test_support::init_config();
    let entity = |uid, team_type, model_id, hp, passives: Vec<i32>| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        model_id: Some(model_id),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(100),
            ..Default::default()
        }),
        passive_skill: passives,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 3041, 1000, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-2, 2, 900022101, 1, Vec::new()),
                entity(-4, 2, 900022102, 1000, vec![523004501]),
            ],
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
                cards: vec![CardInfo {
                    uid: Some(-2),
                    skill_id: Some(500),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(30005, "LostLife"),
                vec![1, AttrId::CurrentHp as i32, 1000],
                Vec::new(),
            ),
            TargetRequest::self_only(),
        )],
    });
    let mut summon_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(60008, "Summon"),
            vec![900022103],
            Vec::new(),
        ),
        TargetRequest {
            code: 103,
            raw: Vec::new(),
        },
    );
    summon_slot.conditions = vec![ParsedCondition {
        opcode: 17,
        type_name: "TeammateDead".into(),
        kind: ParsedConditionKind::TeammateDead,
        raw_args: Vec::new(),
    }];
    summon_slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &summon_slot.conditions,
        Default::default(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 523004501,
        slots: vec![summon_slot],
    });
    let mut entry_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest {
            code: 103,
            raw: Vec::new(),
        },
    );
    entry_slot.conditions = vec![ParsedCondition {
        opcode: 5,
        type_name: "EnterFight".into(),
        kind: ParsedConditionKind::Lifecycle(
            crate::engine::skill::condition::lifecycle::LifecycleMode::EnterFight,
        ),
        raw_args: Vec::new(),
    }];
    entry_slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &entry_slot.conditions,
        Default::default(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 3120010,
        slots: vec![entry_slot],
    });
    for skill_id in [3120009, 4120030] {
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: Vec::new(),
        });
    }

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-2);
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Skill(invocation),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: None,
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);
    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        Vec::new(),
        DefenderCardCleanupOwner::ScheduledRoundPhase,
    )
    .unwrap();

    let steps =
        crate::engine::packet::timeline::project_test(&result.frames).expect("projects timeline");
    let mut order = Vec::new();
    fn collect_effects(step: &sonettobuf::FightStep, out: &mut Vec<(i32, i64)>) {
        for effect in &step.act_effect {
            if let Some(kind) = effect.effect_type
                && (kind == sonettobuf::effect_type_enum::EffectType::Summon as i32
                    || kind == sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32
                    || kind == sonettobuf::effect_type_enum::EffectType::Expointchange as i32
                    || kind == sonettobuf::effect_type_enum::EffectType::Dead as i32)
            {
                out.push((kind, effect.target_id.unwrap_or_default()));
            }
            if let Some(child) = effect.fight_step.as_ref() {
                collect_effects(child, out);
            }
        }
    }
    for step in &steps {
        collect_effects(step, &mut order);
    }

    let summon_pos = order
        .iter()
        .position(|(kind, _)| *kind == sonettobuf::effect_type_enum::EffectType::Summon as i32)
        .expect("emits SUMMON");
    let cleanup_positions: Vec<usize> = order
        .iter()
        .enumerate()
        .filter(|(_, (kind, uid))| {
            *kind == sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32
                && *uid == -2
        })
        .map(|(index, _)| index)
        .collect();
    let entry_pos = order
        .iter()
        .position(|(kind, _)| {
            *kind == sonettobuf::effect_type_enum::EffectType::Expointchange as i32
        })
        .expect("emits summoned entity EnterFight passive");
    let dead_pos = order
        .iter()
        .position(|(kind, uid)| {
            *kind == sonettobuf::effect_type_enum::EffectType::Dead as i32 && *uid == -2
        })
        .expect("emits DEAD @-2");

    assert_eq!(cleanup_positions.len(), 1, "no duplicate REMOVEENTITYCARDS");
    assert!(summon_pos < cleanup_positions[0]);
    assert!(cleanup_positions[0] < entry_pos);
    assert!(entry_pos < dead_pos);
}

#[test]
fn subscriber_group_does_not_settle_a_revived_target() {
    crate::test_support::init_config();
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
                    model_id: Some(3144),
                    current_hp: Some(1),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(3156),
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
    let trigger = SkillOpTrigger::Event(BattleEvent::Kind(
        crate::engine::event::kind::EventKind::RoundEndEntitySettlement,
    ));
    let queued = |op| QueuedOp {
        op,
        trigger: trigger.clone(),
        skill_execution: None,
        frame_path: None,
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: Some(SubscriberContext::new(-1)),
        caster_frame: None,
    };
    let origin = |opcode, name| CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(opcode, name),
    };
    let mut reactions = ReactionBatch {
        after_publish: vec![
            queued(RuleOp::Command(BattleCommand::Hp(
                crate::engine::manager::hp::HpCommand::Kill(crate::engine::manager::hp::HpKill {
                    origin: origin(701, "TestDamage"),
                    source_uid: 10,
                    target_uid: -1,
                    config_effect: 1,
                }),
            ))),
            queued(RuleOp::Command(BattleCommand::Hp(
                crate::engine::manager::hp::HpCommand::Heal(crate::engine::manager::hp::HpHeal {
                    origin: origin(702, "TestRevive"),
                    source_uid: 10,
                    target_uid: -1,
                    amount: 1,
                    config_effect: 1,
                    kind: crate::engine::manager::hp::HpHealKind::Revive,
                }),
            ))),
        ],
        ..Default::default()
    };
    reactions.assign_subscriber_death_groups(None);
    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut reactions.into_ordered().into(),
        Vec::new(),
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 1);
    assert!(!result.outcomes.iter().any(|outcome| matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::DeathSettlement(_)
    )));
    assert_eq!(managers.conduit.selected_group(-1), Some(1));
    assert_eq!(managers.conduit.selected_group(-2), Some(1));
    assert!(!result.outcomes.iter().any(|outcome| matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::Conduit(
            crate::engine::manager::conduit::ConduitChange::RosterRefreshed(_)
        )
    )));
}

#[test]
fn each_settled_origin_damage_does_not_skip_next_target_when_earlier_target_dies() {
    let entity = |uid, team_type, hp, attack| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 1, 50, 100),
                entity(11, 1, 50, 100),
                entity(12, 1, 200, 100),
                entity(13, 1, 200, 100),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 100, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 5230173,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(30014, "OriginDamage"),
                vec![0, AttrId::Attack as i32, 1000],
                Vec::new(),
            ),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    let invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 5230173,
    }
    .into();
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Skill(invocation),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: None,
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);
    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        Vec::new(),
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    let hit_targets: Vec<i64> = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            crate::engine::runtime::executor::RuleOutcome::Hp(execution) => {
                Some(execution.changes.target_uid)
            }
            _ => None,
        })
        .collect();
    assert_eq!(hit_targets, vec![10, 11, 12, 13]);
    assert_eq!(managers.hp.current(10), 0);
    assert_eq!(managers.hp.current(11), 0);
    assert_eq!(managers.hp.current(12), 100);
    assert_eq!(managers.hp.current(13), 100);
}

#[test]
fn post_hit_observer_real_damage_kill_emits_marker_before_entity_died_and_wrapped_dead() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(500),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(2_200),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        defense: Some(0),
                        mdefense: Some(0),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(500),
                        buff_id: Some(31280111),
                        from_uid: Some(10),
                        layer: Some(1),
                        duration: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![990_001],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [109380001], [31280111]);
    let mut death_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest {
            code: 103,
            raw: Vec::new(),
        },
    );
    death_slot.conditions = vec![ParsedCondition {
        opcode: 17,
        type_name: "TeammateDead".into(),
        kind: ParsedConditionKind::TeammateDead,
        raw_args: Vec::new(),
    }];
    death_slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &death_slot.conditions,
        Default::default(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 990_001,
        slots: vec![death_slot],
    });

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 11,
        skill_id: 109380001,
    }
    .into();
    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 0);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let skill_step = steps
        .iter()
        .find(|step| step.act_id == Some(109380001))
        .expect("active skill step");
    let mut sequence = Vec::new();
    for effect in &skill_step.act_effect {
        if effect.effect_type
            == Some(sonettobuf::effect_type_enum::EffectType::Realdamagekill as i32)
        {
            assert_eq!(effect.target_id, Some(-1));
            assert_eq!(effect.effect_num, Some(99_999));
            sequence.push("real_damage_kill");
        } else if effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Dead as i32)
        {
            sequence.push("bare_dead");
        } else if let Some(child) = effect.fight_step.as_ref() {
            if child.act_id == Some(31280111) {
                assert_eq!(child.from_id, Some(10));
                assert_eq!(child.to_id, Some(-1));
                let origin = child.act_effect.first().expect("origin damage");
                assert_eq!(origin.effect_num, Some(99_999));
                assert_eq!(
                    origin.hurt_info.as_ref().and_then(|hurt| hurt.damage),
                    Some(99_999)
                );
                assert!(
                    origin
                        .hurt_info
                        .as_ref()
                        .and_then(|hurt| hurt.reduce_hp)
                        .is_some_and(|delta| (-2_000..0).contains(&delta))
                );
                sequence.push("origin_damage");
            } else if child.act_id == Some(990_001) {
                sequence.push("entity_died");
            } else if child.act_id == Some(0)
                && child.act_effect.iter().any(|nested| {
                    nested.effect_type
                        == Some(sonettobuf::effect_type_enum::EffectType::Dead as i32)
                        && nested.target_id == Some(-1)
                })
            {
                sequence.push("wrapped_dead");
            }
        }
    }
    assert_eq!(
        sequence,
        vec![
            "origin_damage",
            "real_damage_kill",
            "entity_died",
            "wrapped_dead"
        ]
    );
}
