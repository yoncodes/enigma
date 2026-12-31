use super::*;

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

#[test]
fn nested_immediate_death_skips_enclosing_active_skill_after_hit() {
    crate::test_support::init_config();
    let run_case = |attacker_hp: i32| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(attacker_hp),
                    ex_point: Some(0),
                    ex_point_max: Some(5),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(100),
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
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(500),
                        defense: Some(0),
                        mdefense: Some(0),
                        ..Default::default()
                    }),
                    passive_skill: vec![990_002],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut catalog = SkillEffectCatalog::from_roots(config::configs::get(), [109400111], []);
        let mut after_hit_slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest {
                code: 101,
                raw: Vec::new(),
            },
        );
        after_hit_slot.conditions = vec![ParsedCondition {
            opcode: 210,
            type_name: "None".into(),
            kind: ParsedConditionKind::None(
                crate::engine::skill::condition::none::NoneMode::SkillActionAfterHit,
            ),
            raw_args: Vec::new(),
        }];
        after_hit_slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
            &after_hit_slot.conditions,
            Default::default(),
        );
        catalog.insert(ParsedSkillEffect {
            skill_id: 109400111,
            slots: vec![after_hit_slot],
        });

        let mut counter_slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(30014, "OriginDamage"),
                vec![0, AttrId::Attack as i32, 1000],
                Vec::new(),
            ),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        );
        counter_slot.conditions = vec![ParsedCondition {
            opcode: 209,
            type_name: "None".into(),
            kind: ParsedConditionKind::None(
                crate::engine::skill::condition::none::NoneMode::Attacked,
            ),
            raw_args: Vec::new(),
        }];
        counter_slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
            &counter_slot.conditions,
            Default::default(),
        );
        catalog.insert(ParsedSkillEffect {
            skill_id: 990_002,
            slots: vec![counter_slot],
        });

        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 109400111,
        }
        .into();
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        run_action(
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
        (managers.hp.current(10), managers.ex_point.get(10))
    };

    // Control: attacker survives the nested immediate-death reaction, so AfterHit runs.
    assert_eq!(run_case(10_000), (9_500, 1));
    // Lethal: nested immediate-death reaction defeats the attacker before AfterHit.
    assert_eq!(run_case(100), (0, 0));
}
