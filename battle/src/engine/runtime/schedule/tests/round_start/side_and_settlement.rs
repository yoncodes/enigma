use super::*;

#[test]
fn round_start_executes_each_team_at_its_own_turn_boundary() {
    init_config();
    let entity = |uid, team_type, skill_id| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ex_point: Some(0),
        passive_skill: vec![skill_id],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 40)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 50)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    for skill_id in [40, 50] {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![ParsedCondition {
            opcode: 103,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::RoundStart),
            raw_args: Vec::new(),
        }];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![slot],
        });
    }
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

    run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        1,
        &[],
        None,
    )
    .unwrap();
    assert_eq!(managers.ex_point.get(10), 0);
    assert_eq!(managers.ex_point.get(-1), 1);

    let (attacker_round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        &[],
        3,
    )
    .unwrap();
    assert_eq!(managers.ex_point.get(10), 1);
    assert_eq!(managers.ex_point.get(-1), 1);

    let settlement = attacker_round
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::RoundPhase(RoundPhase::RoundStartSettlement)
            )
        })
        .expect("attacker round start has a settlement phase");
    let setup_side = settlement
        .items
        .iter()
        .find_map(|item| match item {
            FrameItem::Child(frame)
                if matches!(frame.owner, FrameOwner::SetupSide(SetupSide::Attacker)) =>
            {
                Some(frame.as_ref())
            }
            _ => None,
        })
        .expect("round-start setup is owned by the attacker side");
    assert!(matches!(
        setup_side.items.as_slice(),
        [FrameItem::Child(skill)]
            if matches!(skill.owner, FrameOwner::Skill {
                source_uid: 10,
                skill_id: 40,
                ..
            })
    ));
}

#[test]
fn version_seven_round_start_buff_acts_precede_the_settlement_step() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(90031),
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
    let (attacker_round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        3,
    )
    .unwrap();

    fn holds_regen(frame: &crate::engine::runtime::record::SemanticFrame) -> bool {
        matches!(frame.owner, FrameOwner::BuffAct { buff_id: 90031, .. })
            || frame
                .items
                .iter()
                .any(|item| matches!(item, FrameItem::Child(child) if holds_regen(child)))
    }
    let settlement = |frame: &crate::engine::runtime::record::SemanticFrame| {
        matches!(
            frame.owner,
            FrameOwner::RoundPhase(RoundPhase::RoundStartSettlement)
        )
    };
    let regen = attacker_round
        .frames
        .iter()
        .position(holds_regen)
        .expect("the round-start buff act fires");
    let settlement = attacker_round
        .frames
        .iter()
        .position(settlement)
        .expect("attacker round start has a settlement phase");
    assert!(regen < settlement);
    assert!(!holds_regen(&attacker_round.frames[settlement]));
}

#[test]
fn version_seven_defers_defender_round_start_until_after_ai() {
    let entity = |skill_ids| FightEntityInfo {
        uid: Some(-1),
        team_type: Some(2),
        current_hp: Some(100),
        ex_point: Some(0),
        passive_skill: skill_ids,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![entity(vec![50, 60])],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut round_start = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![10], Vec::new()),
        TargetRequest::self_only(),
    );
    round_start.conditions = vec![ParsedCondition {
        opcode: 100,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    round_start.compiled_route =
        ConditionRoute::compile(&round_start.conditions, Default::default());
    let mut conditional = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    conditional.conditions = vec![ParsedCondition {
        opcode: 750101,
        type_name: "PlayerHasBuff".to_owned(),
        kind: ParsedConditionKind::PlayerBuffPresence {
            present: false,
            buff_id: 109320002,
        },
        raw_args: vec!["2".to_owned(), "0".to_owned(), "109320002".to_owned()],
    }];
    conditional.compiled_route =
        ConditionRoute::compile(&conditional.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 50,
        slots: vec![round_start],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 60,
        slots: vec![conditional],
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        2,
        &[],
        None,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-1), 1);

    run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        3,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-1), 5);
}

#[test]
fn full_legacy_progress_activates_passion_at_round_start() {
    use crate::engine::fight::rules::{ATTACKER_SIDE_UID, OwnedBattleSkill};

    init_config();
    let entity = |uid, team_type, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(100),
        ..Default::default()
    };
    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1), entity(-2, 2, 2)],
            ..Default::default()
        }),
        progress_max: Some(60),
        progress_list: vec![sonettobuf::FightProgressInfo {
            id: Some(8),
            max: Some(100),
            value: Some(100),
            show_id: Some(1),
            skill_id: Some(1),
        }],
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [9260005], []);
    for (progress, expected) in [(59, false), (60, true)] {
        fight.progress = Some(progress);
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers.battle_rule.extend_owned_skills([OwnedBattleSkill {
            owner_uid: ATTACKER_SIDE_UID,
            skill_id: 9260005,
        }]);

        let setup_round = |managers: &mut BattleManagers, current_round| {
            settle_round_start(
                managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext {
                    current_round,
                    ..Default::default()
                },
                &[],
            )
            .unwrap()
        };
        setup_round(&mut managers, 3);

        assert_eq!(
            managers.buff.has_buff_id(ATTACKER_SIDE_UID, 9260101),
            expected
        );
        for uid in [-1, -2] {
            assert_eq!(managers.buff.has_buff_id(uid, 9260104), expected);
        }
        assert!(!managers.buff.has_buff_id(10, 9260104));

        if expected {
            let carrier = |managers: &BattleManagers| {
                managers
                    .buff
                    .active_for(ATTACKER_SIDE_UID)
                    .find(|buff| buff.buff_id == Some(9260101))
                    .map(|buff| (buff.uid, buff.duration))
            };
            let (uid, duration) = carrier(&managers).unwrap();
            assert_eq!(duration, Some(2));
            setup_round(&mut managers, 4);
            assert_eq!(carrier(&managers), Some((uid, Some(1))));
            assert!(managers.buff.has_buff_id(10, 9260102));
            for target in [-1, -2] {
                assert!(managers.buff.has_buff_id(target, 9260103));
            }
            setup_round(&mut managers, 5);
            assert_eq!(carrier(&managers), None);
            for target in [-1, -2, 10] {
                assert!(!managers.buff.has_buff_id(target, 9260102));
                assert!(!managers.buff.has_buff_id(target, 9260103));
            }
            let mut settled = fight.clone();
            managers.fight_progress.sync_fight(&mut settled);
            assert_eq!(settled.progress, Some(0));
            assert_eq!(settled.progress_max, Some(60));
            setup_round(&mut managers, 6);
            assert_eq!(carrier(&managers), None);
        }
    }
}

#[test]
fn defender_action_phase_runs_progress_reactions_before_ai() {
    let entity = |uid, team_type, skill_id| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ex_point: Some(0),
        passive_skill: vec![skill_id],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 40)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 50)],
            ..Default::default()
        }),
        progress_list: vec![sonettobuf::FightProgressInfo {
            id: Some(8),
            max: Some(100),
            value: Some(100),
            show_id: Some(1),
            skill_id: Some(1),
        }],
        ..Default::default()
    };
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 1010301,
        type_name: "ProgressValue".to_owned(),
        kind: ParsedConditionKind::FightProgressValue {
            progress_id: 8,
            compare_code: 3,
            threshold: 100,
        },
        raw_args: vec!["8".to_owned(), "3".to_owned(), "100".to_owned()],
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    for skill_id in [40, 50] {
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![slot.clone()],
        });
    }
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let result = run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        2,
        &[],
        None,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 0);
    assert_eq!(managers.ex_point.get(-1), 1);
    assert!(
        result
            .events
            .iter()
            .any(|event| { event.kind() == EventKind::DefenderActionPhaseStart })
    );
}

#[test]
fn defender_round_start_ticks_the_configured_actor_duration() {
    init_config();
    let marker_id = 9260104;
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(100),
        buffs: vec![BuffInfo {
            uid: Some(100 + uid),
            buff_id: Some(marker_id),
            duration: Some(3),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-7, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        1,
        &[],
        Some(2),
    )
    .unwrap();

    for (owner, duration) in [(10, 3), (-7, 2)] {
        let buff = managers
            .buff
            .active_for(owner)
            .find(|buff| buff.buff_id == Some(marker_id))
            .unwrap();
        assert_eq!(buff.duration, Some(duration));
    }
}

#[test]
fn defender_round_start_late_applies_configured_buffs_before_ai_and_filters_owners() {
    init_config();
    let entity = |uid, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(current_hp),
        ex_point: Some(5),
        passive_skill: vec![1163855066],
        attr: Some(HeroAttribute {
            hp: Some(100),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    ex_skill: Some(999),
                    ..entity(-1, 100)
                },
                entity(-2, 50),
                entity(-3, 0),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: 999,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(999, 1_000);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

    run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
        ),
        1,
        &[],
        None,
    )
    .unwrap();

    for buff_id in [5081, 23501] {
        assert!(managers.buff.has_buff_id(-1, buff_id));
        assert!(!managers.buff.has_buff_id(-2, buff_id));
        assert!(!managers.buff.has_buff_id(-3, buff_id));
    }

    run_ai_actions(
        &fight,
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
        ),
        [AiSkillChoice {
            source_uid: -1,
            skill_id: 999,
            target_uid: 10,
        }],
        &[],
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-1), 0);
    assert_eq!(managers.hp.current(10), 8_800);
}

#[test]
fn round_start_zero_reads_timed_stacks_before_duration_advances() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![40],
                    buffs: vec![
                        BuffInfo {
                            uid: Some(1),
                            buff_id: Some(31050111),
                            duration: Some(1),
                            layer: Some(27),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(2),
                            buff_id: Some(31050111),
                            duration: Some(2),
                            layer: Some(6),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(60124, "AddBuffByBuffLayerRange"),
            Vec::new(),
            vec![
                "31050111".into(),
                "31050141,31050142,31050143".into(),
                "5,15,25,100".into(),
            ],
        ),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 102,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot],
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31050142, 0);
    let old_lower_field_uid = managers.buff.buff_id_uid(10, 31050142).unwrap();
    let old_lower_halo_uid = managers.buff.buff_id_uid(11, 31050145).unwrap();
    managers.buff.add(&managers.hp, 10, 10, 31050143, 0);
    let old_field_uid = managers.buff.buff_id_uid(10, 31050143).unwrap();
    let old_halo_uid = managers.buff.buff_id_uid(11, 31050146).unwrap();

    run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        1,
    )
    .unwrap();

    assert!(managers.buff.has_buff_id(10, 31050143));
    assert!(!managers.buff.has_buff_id(10, 31050141));
    assert!(!managers.buff.has_buff_id(10, 31050142));
    assert!(!managers.buff.has_buff_id(11, 31050145));
    assert_eq!(managers.buff.snapshot(10, old_lower_field_uid), None);
    assert_eq!(managers.buff.snapshot(11, old_lower_halo_uid), None);
    assert_ne!(managers.buff.buff_id_uid(10, 31050143), Some(old_field_uid));
    assert_ne!(managers.buff.buff_id_uid(11, 31050146), Some(old_halo_uid));
}

#[test]
fn defender_round_start_groups_event_subscribers_with_round_start_setup() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100),
                ex_point: Some(0),
                passive_skill: vec![50, 60],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut event_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    event_slot.conditions = vec![ParsedCondition {
        opcode: 57104,
        type_name: "NoBuffId".to_owned(),
        kind: ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![99],
        },
        raw_args: vec!["99".to_owned()],
    }];
    event_slot.compiled_route = ConditionRoute::compile(&event_slot.conditions, Default::default());
    let mut setup_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    setup_slot.conditions = vec![ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    setup_slot.compiled_route = ConditionRoute::compile(&setup_slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 50,
        slots: vec![event_slot],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 60,
        slots: vec![setup_slot],
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let result = run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        1,
        &[],
        None,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-1), 2);
    assert_eq!(result.frames.len(), 1);
    let SemanticFrame {
        owner: FrameOwner::RoundPhase(RoundPhase::RoundStartEvent),
        items,
        ..
    } = &result.frames[0]
    else {
        panic!("round start must own the grouped event")
    };
    let [FrameItem::Child(event)] = items.as_slice() else {
        panic!("round start must contain one event frame")
    };
    assert!(matches!(
        event.as_ref(),
        SemanticFrame {
            owner: FrameOwner::EventRule,
            trigger: FrameTrigger::Event(BattleEvent::RoundStart),
            ..
        }
    ));
    let skill_ids = event
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(frame) => match frame.owner {
                FrameOwner::Skill { skill_id, .. } => Some(skill_id),
                _ => None,
            },
            FrameItem::Change(_) | FrameItem::Cue(_) => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(skill_ids, vec![50, 60]);
}

#[test]
fn round_start_runs_buff_sync_rules_again_for_the_new_round() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(0),
                passive_skill: vec![40],
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(99),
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
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 19104,
        type_name: "HasBuffId".to_owned(),
        kind: ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![99],
        },
        raw_args: vec!["99".to_owned()],
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot],
    });
    let mut managers = BattleManagers::seeded(&fight);

    run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        1,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 1);
}

#[test]
fn version_seven_next_round_start_runs_attacker_passives_before_defender_passives() {
    init_config();
    let entity = |uid, team_type, skill_id| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ex_point: Some(0),
        passive_skill: vec![skill_id],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 40)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 50)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    for skill_id in [40, 50] {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![ParsedCondition {
            opcode: 100,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::RoundStart),
            raw_args: Vec::new(),
        }];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![slot],
        });
    }
    let mut managers = BattleManagers::seeded(&fight);

    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        3,
    )
    .unwrap();

    fn skill_ids(steps: &[sonettobuf::FightStep], out: &mut Vec<i32>) {
        for step in steps {
            if let Some(id @ (40 | 50)) = step.act_id {
                out.push(id);
            }
            let children = step
                .act_effect
                .iter()
                .filter_map(|effect| effect.fight_step.clone())
                .collect::<Vec<_>>();
            skill_ids(&children, out);
        }
    }
    let mut order = Vec::new();
    skill_ids(
        &crate::engine::packet::timeline::project_test(&round.frames).unwrap(),
        &mut order,
    );
    assert_eq!(order, [40, 50]);
}

#[test]
fn defender_damage_heal_settles_before_defender_action_phase_power_clear() {
    init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-4)],
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
    let mut managers = BattleManagers::seeded(&fight);
    for uid in [10, -4] {
        managers.attribute.override_sp(
            uid,
            &sonettobuf::HeroSpAttribute {
                revive: Some(100),
                ..Default::default()
            },
        );
    }
    assert_eq!(managers.hp.lose(10, 200, 0, None).unwrap().delta, -200);
    assert_eq!(managers.hp.lose(-4, 300, 0, None).unwrap().delta, -300);

    let defender_start = run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        1,
        &[],
        Some(2),
    )
    .unwrap();
    let defender_steps =
        crate::engine::packet::timeline::project_test(&defender_start.frames).unwrap();
    let effects = defender_steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter_map(|effect| Some((effect.effect_type?, effect.target_id, effect.effect_num)))
        .collect::<Vec<_>>();
    let heal_index = effects
        .iter()
        .position(|&(effect_type, target_id, effect_num)| {
            effect_type == sonettobuf::effect_type_enum::EffectType::Heal as i32
                && target_id == Some(-4)
                && effect_num == Some(30)
        })
        .expect("defender DmgHeal must emit at defender round start");
    let power_clear_index = effects
        .iter()
        .position(|&(effect_type, _, _)| {
            effect_type == sonettobuf::effect_type_enum::EffectType::Devicepowerclear as i32
        })
        .expect("defender action phase must emit DevicePowerClear");
    assert!(heal_index < power_clear_index);
    assert_eq!(managers.hp.current(-4), 730);
    assert_eq!(managers.hp.current(10), 800);

    let (attacker_start, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[],
        3,
    )
    .unwrap();
    let attacker_steps =
        crate::engine::packet::timeline::project_test(&attacker_start.frames).unwrap();
    let attacker_heals = attacker_steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Heal as i32)
        })
        .map(|effect| (effect.target_id, effect.effect_num))
        .collect::<Vec<_>>();
    assert_eq!(attacker_heals, vec![(Some(10), Some(20))]);
    assert_eq!(managers.hp.current(10), 820);
    assert_eq!(managers.hp.current(-4), 730);
}

#[test]
fn attacker_round_start_duration_settlement_expires_emitter_buffs() {
    init_config();
    let emitter_uid = crate::engine::manager::emitter::UID;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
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
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    assert!(
        !pool
            .attacker_main
            .iter()
            .any(|entity| entity.uid == emitter_uid),
        "emitter::UID must remain a virtual entity outside attacker_main"
    );
    let catalog = SkillEffectCatalog::default();
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_buff(BuffCommand::Grant(
            crate::engine::manager::buff::BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: emitter_uid,
                buff_id: 31170007,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))
        .unwrap();
    assert!(managers.buff.has_buff_id(emitter_uid, 31170007));

    let (attacker_start, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[],
        3,
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(emitter_uid, 31170007));
    let steps = crate::engine::packet::timeline::project_test(&attacker_start.frames).unwrap();
    let removed_count = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                && effect.target_id == Some(emitter_uid)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31170007)
        })
        .count();
    assert_eq!(
        removed_count, 1,
        "expected exactly one BUFFDEL for 31170007 on emitter::UID"
    );
}

#[test]
fn attacker_round_start_field_upgrade_buff_grants_tick_in_settlement() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![990_200],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    let mut upgrade_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(1, "AddBuff"), vec![31280114], Vec::new()),
        TargetRequest {
            code: 103,
            raw: Vec::new(),
        },
    );
    upgrade_slot.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "711039#30003");
    assert_eq!(upgrade_slot.conditions.len(), 1);
    upgrade_slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &upgrade_slot.conditions,
        Default::default(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 990_200,
        slots: vec![upgrade_slot],
    });
    let mut managers = BattleManagers::seeded(&fight);
    let field_origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(50019, "AddMagicCircle"),
    };
    let thresholds =
        crate::engine::skill::behavior::magic_circle::field_thresholds(30002, 1, &managers);
    let lv3_progress = thresholds
        .iter()
        .find(|threshold| threshold.definition.field_id == 30003)
        .expect("expected Pulsing Field Lv.3 threshold")
        .progress;
    managers
        .field
        .execute_command(FieldCommand {
            origin: field_origin,
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 30002,
                    duration: 3,
                },
                create_uid: 10,
                initial_level: 2,
                thresholds,
            },
        })
        .unwrap();
    managers
        .field
        .execute_command(FieldCommand {
            origin: field_origin,
            team: 1,
            operation: FieldOperation::ChangeProgress {
                delta: lv3_progress,
            },
        })
        .unwrap();

    let (attacker_start, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[],
        3,
    )
    .unwrap();

    let consternation = managers
        .buff
        .duration_buff_uids(103, &[10])
        .into_iter()
        .filter_map(|uid| managers.buff.snapshot(10, uid))
        .find(|buff| buff.buff_id == Some(31280114))
        .expect("31280114 granted on RoundStart field upgrade");
    assert_eq!(
        consternation.duration,
        Some(3),
        "takeStage=103 buff granted during RoundStart field upgrade must tick in RoundStartSettlement"
    );
    let steps = crate::engine::packet::timeline::project_test(&attacker_start.frames).unwrap();
    let has_tick = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .any(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffupdate as i32)
                && effect.target_id == Some(10)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31280114)
                && effect.buff.as_ref().and_then(|buff| buff.duration) == Some(3)
        });
    assert!(has_tick, "expected BUFFUPDATE duration=3 for 31280114");
}
