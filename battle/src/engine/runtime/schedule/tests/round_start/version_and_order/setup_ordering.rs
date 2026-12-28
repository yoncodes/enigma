use super::*;
use crate::test_support::frame_contains_skill;

#[test]
fn version_seven_round_start_reads_readiness_before_its_duration_tick() {
    init_config();
    let readiness = |uid, duration, layer| BuffInfo {
        uid: Some(uid),
        buff_id: Some(31210125),
        from_uid: Some(10),
        duration: Some(duration),
        layer: Some(layer),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![312101452, 40],
                    buffs: vec![readiness(20, 1, 10), readiness(21, 2, 20)],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3149),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut expiry = SkillEffectSlot::new(
        ParsedBehavior::new(60291, "AddDevicePower", vec![1, 3]),
        TargetRequest::self_only(),
    );
    expiry.conditions = vec![ParsedCondition {
        opcode: 515005,
        type_name: "BuffIdExpireOnly".into(),
        kind: ParsedConditionKind::BuffExpired(vec![31210125]),
        raw_args: vec!["31210125".into()],
    }];
    expiry.compiled_route = ConditionRoute::compile(&expiry.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![expiry],
    });
    let mut managers = BattleManagers::seeded(&fight);

    settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 3,
            ..Default::default()
        },
        &[],
    )
    .unwrap();

    assert!(managers.buff.has_buff_id(10, 312101452));
    assert!(managers.buff.snapshot(10, 20).is_none());
    let remaining = managers.buff.snapshot(10, 21).unwrap();
    assert_eq!(remaining.layer, Some(20));
    assert_eq!(remaining.duration, Some(1));
    assert_eq!(managers.conduit.power(1, 1), 3);
}

#[test]
fn version_seven_round_start_event_schedule_runs_each_owners_buff_gate() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![40],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    position: Some(2),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![50],
                    buffs: vec![BuffInfo {
                        uid: Some(1000),
                        buff_id: Some(999),
                        from_uid: Some(20),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(30),
                    position: Some(3),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![60],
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
    let mut managers = BattleManagers::seeded(&fight);
    let slot = |condition| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![condition];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    let round_start = || ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    };
    let buff_gate = ParsedCondition {
        opcode: 19103,
        type_name: "HasBuffId".to_owned(),
        kind: ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![999],
        },
        raw_args: vec!["999".to_owned()],
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot(round_start())],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 50,
        slots: vec![slot(buff_gate)],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 60,
        slots: vec![slot(round_start())],
    });

    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        0,
    )
    .unwrap();

    let targets = round
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::ExPoint(crate::engine::manager::ex_point::ExPointChanges::Value {
                change,
                ..
            }) => Some(change.target_uid),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(targets, [10, 20, 30]);
    assert_eq!(managers.ex_point.get(10), 1);
    assert_eq!(managers.ex_point.get(20), 1);
    assert_eq!(managers.ex_point.get(30), 1);
}

#[test]
fn version_seven_sync_interleaves_buff_sync_and_late_setup_by_owner() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![40],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    position: Some(2),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![50],
                    buffs: vec![BuffInfo {
                        uid: Some(30),
                        buff_id: Some(31270413),
                        from_uid: Some(20),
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
    let slot = |condition| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![condition];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot(ParsedCondition {
            opcode: 104,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::RoundStart),
            raw_args: Vec::new(),
        })],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 50,
        slots: vec![slot(ParsedCondition {
            opcode: 19104,
            type_name: "HasBuffId".to_owned(),
            kind: ParsedConditionKind::BuffId {
                mode: BuffConditionMode::Present,
                buff_ids: vec![31270413],
            },
            raw_args: vec!["31270413".to_owned()],
        })],
    });

    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        0,
    )
    .unwrap();
    let targets = round
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::ExPoint(crate::engine::manager::ex_point::ExPointChanges::Value {
                change,
                ..
            }) => Some(change.target_uid),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(targets, [10, 20]);
}

#[test]
fn version_seven_runs_late_setup_before_priority_three_setup() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3149),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point: Some(0),
                    passive_skill: vec![40, 50, 60, 70],
                    buffs: vec![
                        BuffInfo {
                            uid: Some(20),
                            buff_id: Some(2112021),
                            from_uid: Some(10),
                            duration: Some(1),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(21),
                            buff_id: Some(31270413),
                            from_uid: Some(10),
                            duration: Some(3),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3134),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point: Some(0),
                    passive_skill: vec![80],
                    buffs: vec![
                        BuffInfo {
                            uid: Some(30),
                            buff_id: Some(31340003),
                            from_uid: Some(11),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(31),
                            buff_id: Some(31340008),
                            from_uid: Some(11),
                            ..Default::default()
                        },
                    ],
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
    let mut catalog = crate::engine::skill::effect::catalog::global().clone();
    let slot = |opcode, amount, resource| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(resource, vec![amount], Vec::new()),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![ParsedCondition {
            opcode,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::RoundStart),
            raw_args: Vec::new(),
        }];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    let harmonization = BehaviorSpec::new(60292, "AddDeviceExPoint");
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot(104, 1, harmonization.clone())],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 50,
        slots: vec![slot(10411, 2, harmonization.clone())],
    });
    let mut priority_one = slot(103, 1, harmonization.clone());
    priority_one.conditions.push(ParsedCondition {
        opcode: 57100,
        type_name: "NoBuffId".to_owned(),
        kind: ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![2112021],
        },
        raw_args: vec!["2112021".to_owned()],
    });
    priority_one.compiled_route =
        ConditionRoute::compile(&priority_one.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 60,
        slots: vec![priority_one],
    });
    let mut sync = slot(19104, 1, harmonization);
    sync.conditions[0] = ParsedCondition {
        opcode: 19104,
        type_name: "HasBuffId".to_owned(),
        kind: ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![31270413],
        },
        raw_args: vec!["31270413".to_owned()],
    };
    sync.compiled_route = ConditionRoute::compile(&sync.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 70,
        slots: vec![sync],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 80,
        slots: vec![slot(103, 3, BehaviorSpec::new(20002, "AddExPoint"))],
    });
    let mut managers = BattleManagers::seeded(&fight);
    let gauge_origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestLingeringGlow"),
    };
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            gauge_origin,
            crate::engine::mechanic::lingering_glow::key(1),
            crate::engine::manager::gauge::GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            gauge_origin,
            crate::engine::mechanic::lingering_glow::key(1),
            crate::engine::manager::gauge::GaugeOperation::ChangeValue { delta: 45 },
        ))
        .unwrap();
    managers
        .execute_hp(crate::engine::manager::hp::HpCommand::Kill(
            crate::engine::manager::hp::HpKill {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestDefeat"),
                },
                source_uid: 10,
                target_uid: -1,
                config_effect: 1,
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
                    skill_id: Some(100),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();

    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        0,
    )
    .unwrap();
    let deltas = round
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::ExPoint(crate::engine::manager::ex_point::ExPointChanges::Value {
                change,
                ..
            }) => Some(change.applied_delta),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(deltas, [1, 3, 1, 1, 2]);
    assert_eq!(managers.ex_point.get(10), 5);
    assert_eq!(managers.ex_point.get(11), 3);
    assert!(!managers.buff.has_buff_id(10, 2112021));
    let root_for_skill = |skill_id| {
        round
            .frames
            .iter()
            .position(|frame| frame_contains_skill(frame, skill_id))
            .expect("round-start skill has a semantic owner")
    };
    let settlement = round
        .frames
        .iter()
        .position(|frame| {
            matches!(
                frame.owner,
                FrameOwner::RoundPhase(RoundPhase::RoundStartSettlement)
            )
        })
        .expect("version seven has a round-start settlement owner");
    let sync = root_for_skill(70);
    let late = root_for_skill(40);
    let priority_three = root_for_skill(50);
    let card_cleanup = round
        .frames
        .iter()
        .position(|frame| {
            matches!(
                frame.owner,
                FrameOwner::RoundPhase(RoundPhase::EntityCardCleanup)
            )
        })
        .expect("version seven has an entity-card-cleanup owner");
    assert_eq!(sync, late);
    assert!(settlement < sync && sync < priority_three);
    assert!(matches!(
        round.frames[sync].owner,
        FrameOwner::RoundPhase(RoundPhase::RoundStartSync)
    ));
    let late_side = round.frames[sync]
        .items
        .iter()
        .find_map(|item| match item {
            FrameItem::Child(child)
                if matches!(child.owner, FrameOwner::SetupSide(_))
                    && frame_contains_skill(child, 40) =>
            {
                Some(child)
            }
            FrameItem::Change(_) | FrameItem::Cue(_) | FrameItem::Child(_) => None,
        })
        .expect("late setup has a side owner inside round-start sync");
    assert!(late_side.items.iter().any(|item| matches!(
        item,
        FrameItem::Child(child)
            if matches!(child.owner, FrameOwner::Skill { skill_id: 40, .. })
    )));
    assert!(matches!(
        round.frames[priority_three].owner,
        FrameOwner::SetupSide(_)
    ));
    let event_children = round.frames[settlement]
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(child)
                if frame_contains_skill(child, 60) || frame_contains_skill(child, 80) =>
            {
                Some(child)
            }
            FrameItem::Change(_) | FrameItem::Cue(_) | FrameItem::Child(_) => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(event_children.len(), 2);
    assert!(
        event_children
            .iter()
            .all(|child| frame_contains_skill(child, 60) != frame_contains_skill(child, 80))
    );
    fn contains_change(
        frame: &SemanticFrame,
        predicate: impl Copy + Fn(&BattleChange) -> bool,
    ) -> bool {
        frame.items.iter().any(|item| match item {
            FrameItem::Child(child) => contains_change(child, predicate),
            FrameItem::Change(change) => predicate(change),
            FrameItem::Cue(_) => false,
        })
    }
    assert!(contains_change(
        &round.frames[card_cleanup],
        |change| matches!(change, BattleChange::Card(_))
    ));
    assert!(matches!(
        round.frames[settlement].items.iter().find_map(|item| match item {
            FrameItem::Child(mechanic)
                if matches!(
                    mechanic.trigger,
                    FrameTrigger::Setup {
                        stage: SetupStage::RoundTransitionStart,
                        priority: 3,
                    }
                ) && matches!(mechanic.owner, FrameOwner::SetupMechanic) => Some(mechanic),
            FrameItem::Change(_) | FrameItem::Cue(_) | FrameItem::Child(_) => None,
        }),
        Some(frame)
            if contains_change(frame, |change| matches!(
                change,
                BattleChange::Buff(result)
                    if result.change.added.iter().any(|added| added.buff.buff_id == Some(31340007))
            ))
    ));
    assert_eq!(
        round
            .outcomes
            .iter()
            .filter(|outcome| matches!(
                outcome,
                RuleOutcome::Buff(result)
                    if result.change.added.iter().any(|added| {
                        added.buff.buff_id == Some(31340007)
                            && added.buff.act_info.first().is_some_and(|info| info.param == [22])
                    })
            ))
            .count(),
        2
    );
    assert!(
        round
            .frames
            .iter()
            .all(|frame| !matches!(frame.owner, FrameOwner::SetupMechanic))
    );
    assert!(contains_change(
        &round.frames[settlement],
        |change| matches!(
            change,
            BattleChange::Conduit(
                crate::engine::manager::conduit::ConduitChange::DeviceRestarted { .. }
            )
        )
    ));
    assert!(
        round
            .frames
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != card_cleanup)
            .all(|(_, frame)| {
                !contains_change(frame, |change| matches!(change, BattleChange::Card(_)))
            })
    );
    assert!(
        round
            .frames
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != settlement)
            .all(|(_, frame)| {
                !contains_change(frame, |change| {
                    matches!(
                        change,
                        BattleChange::Conduit(
                            crate::engine::manager::conduit::ConduitChange::DeviceRestarted { .. }
                        )
                    )
                })
            })
    );
}

#[test]
fn recurring_round_start_orders_card_level_add_before_stage_102_condition_in_one_frame() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3087),
                    team_type: Some(1),
                    current_hp: Some(100),
                    skill_group1: vec![30870311, 30870312, 30870313],
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(30870331),
                        from_uid: Some(10),
                        duration: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3039),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![30390158],
                    buffs: vec![BuffInfo {
                        uid: Some(21),
                        buff_id: Some(30399),
                        from_uid: Some(11),
                        duration: Some(2),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![sonettobuf::CardInfo {
                    uid: Some(10),
                    skill_id: Some(30870311),
                    hero_id: Some(3087),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 1,
            },
        ))
        .unwrap();

    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 3,
            ..Default::default()
        },
        &[],
    )
    .unwrap();

    assert_eq!(managers.card.hand()[0].skill_id, Some(30870312));
    assert!(!managers.buff.has_buff_id(11, 30399));

    let stage_102 = started
        .steps
        .frames
        .iter()
        .find(|frame| {
            matches!(frame.owner, FrameOwner::Command)
                && frame.items.iter().any(|item| {
                    matches!(
                        item,
                        FrameItem::Child(child)
                            if matches!(
                                child.owner,
                                FrameOwner::BuffAct {
                                    buff_id: 30870331,
                                    ..
                                }
                            )
                    )
                })
        })
        .expect("stage-102 Command frame should host 701 CardLevelAdd");

    let card_level_add_pos = stage_102
        .items
        .iter()
        .position(|item| {
            matches!(
                item,
                FrameItem::Child(child)
                    if matches!(
                        child.owner,
                        FrameOwner::BuffAct {
                            buff_id: 30870331,
                            ..
                        }
                    )
            )
        })
        .expect("701 CardLevelAdd child frame");
    let stage_102_condition_pos = stage_102
        .items
        .iter()
        .position(|item| {
            matches!(
                item,
                FrameItem::Child(child)
                    if matches!(child.owner, FrameOwner::SetupEntity { .. })
                        && frame_contains_skill(child, 30390158)
            )
        })
        .expect("19102 condition SetupEntity child frame without extra SetupSide wrapper");
    assert!(card_level_add_pos < stage_102_condition_pos);
}
