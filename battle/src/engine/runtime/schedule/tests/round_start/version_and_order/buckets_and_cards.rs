use super::*;
use crate::engine::fight::versions::FightVersion;

#[test]
fn round_start_event_setup_preserves_stage_then_owner_order_for_each_layout() {
    init_config();
    for version in [6, 7] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        team_type: Some(1),
                        current_hp: Some(100),
                        passive_skill: vec![100, 101],
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        team_type: Some(1),
                        current_hp: Some(100),
                        passive_skill: vec![200, 201],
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
        let mut catalog = SkillEffectCatalog::default();
        let slot = |condition| {
            let mut slot = SkillEffectSlot::new(
                ParsedBehavior::from_spec(
                    BehaviorSpec::new(20002, "AddExPoint"),
                    vec![1],
                    Vec::new(),
                ),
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
        let transition_start = || ParsedCondition {
            opcode: 45104,
            type_name: "HeroRoundInterval".to_owned(),
            kind: ParsedConditionKind::RoundInterval {
                start_round: 1,
                period: 1,
            },
            raw_args: vec!["1".to_owned(), "1".to_owned()],
        };
        for (skill_id, condition) in [
            (100, round_start()),
            (101, transition_start()),
            (200, round_start()),
            (201, transition_start()),
        ] {
            catalog.insert(ParsedSkillEffect {
                skill_id,
                slots: vec![slot(condition)],
            });
        }
        let mut managers = BattleManagers::seeded(&fight);

        let (round, _, _, _) = run_round_start_after_ai_split(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 3,
                ..Default::default()
            },
            &[],
            0,
        )
        .unwrap();

        fn collect_skills(frame: &SemanticFrame, skills: &mut Vec<i32>) {
            if let FrameOwner::Skill { skill_id, .. } = frame.owner
                && [100, 101, 200, 201].contains(&skill_id)
            {
                skills.push(skill_id);
            }
            for item in &frame.items {
                if let FrameItem::Child(child) = item {
                    collect_skills(child, skills);
                }
            }
        }
        let mut skills = Vec::new();
        for frame in &round.frames {
            collect_skills(frame, &mut skills);
        }
        assert_eq!(skills, [100, 200, 101, 201], "version {version}");
    }
}

#[test]
fn round_start_interval_45104_evaluates_against_entering_round() {
    init_config();
    let db = config::configs::get();
    for (entering_round, expected_nightmare) in [(2, true), (3, false), (4, true)] {
        let fight = Fight {
            version: Some(FightVersion::V7.as_i32()),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(1000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(1000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_roots(db, [32821010], [4031]);
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .battle_rule
            .extend_owned_skills([crate::engine::fight::rules::OwnedBattleSkill {
                owner_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
                skill_id: 32821010,
            }]);

        run_round_start_after_ai_split(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: entering_round,
                ..Default::default()
            },
            &[],
            0,
        )
        .unwrap();

        assert_eq!(
            managers.buff.has_active_buff_id(10, 4031),
            expected_nightmare,
            "entering round {entering_round}"
        );
    }

    // Confirm 45104 (ROUND_START_INTERVAL) does not fire during opening setup
    // (`run_start` only runs priority-0 RoundStartLate).
    let opening_fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1000),
                passive_skill: vec![811475],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let opening_pool = TargetPool::from_fight(&opening_fight);
    let opening_catalog = SkillEffectCatalog::from_fight(db, &opening_fight);
    let mut opening_managers = BattleManagers::seeded(&opening_fight);
    let (opening, _) = crate::engine::runtime::schedule::run_start(
        crate::catalog::BattleCatalog::new(db),
        BattleAccess::new(
            &mut opening_managers,
            &opening_pool,
            &opening_catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();
    assert!(
        !opening.outcomes.iter().any(|outcome| {
            matches!(
                outcome,
                crate::engine::runtime::schedule::RuleOutcome::Buff(_)
            )
        }),
        "45104 must not fire during opening RoundStartLate priority 0"
    );
}

#[test]
fn round_start_excludes_before_ap_resolution_from_its_phase_buckets() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(0),
                passive_skill: vec![40],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    let slot = |opcode, mode, amount| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(20002, "AddExPoint"),
                vec![amount],
                Vec::new(),
            ),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![ParsedCondition {
            opcode,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(mode),
            raw_args: Vec::new(),
        }];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![
            slot(107, NoneMode::BeforeApResolve, 1),
            slot(105, NoneMode::AfterRoundStart, 2),
        ],
    });
    let mut managers = BattleManagers::seeded(&fight);

    let (fight_steps, next_round_begin_steps) = run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        1,
    )
    .unwrap();
    assert_eq!(managers.ex_point.get(10), 2);
    fn contains_ex_point_change(frame: &crate::engine::runtime::record::SemanticFrame) -> bool {
        frame.items.iter().any(|item| match item {
            crate::engine::runtime::record::FrameItem::Change(change) => {
                matches!(
                    change.as_ref(),
                    crate::engine::runtime::change::BattleChange::ExPoint(_)
                )
            }
            crate::engine::runtime::record::FrameItem::Child(child) => {
                contains_ex_point_change(child)
            }
            crate::engine::runtime::record::FrameItem::Cue(_) => false,
        })
    }
    let after_round_start = next_round_begin_steps
        .frames
        .iter()
        .position(contains_ex_point_change)
        .expect("after-round-start change is recorded");
    let layer_halo_sync = next_round_begin_steps
        .frames
        .iter()
        .position(|frame| {
            frame.items.iter().any(|item| {
                matches!(
                    item,
                    crate::engine::runtime::record::FrameItem::Cue(
                        crate::engine::runtime::record::RoundCue::LayerHaloSync { .. }
                    )
                )
            })
        })
        .expect("layer-halo synchronization is recorded");
    assert!(after_round_start < layer_halo_sync);
    let fight_steps = crate::engine::packet::timeline::project_test(&fight_steps.frames).unwrap();
    let next_round_begin_steps =
        crate::engine::packet::timeline::project_test(&next_round_begin_steps.frames).unwrap();
    fn collect_ex_point_changes(effects: &[sonettobuf::ActEffect], changes: &mut Vec<i32>) {
        for effect in effects {
            if effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
                && let Some(amount) = effect.effect_num
            {
                changes.push(amount);
            }
            if let Some(step) = &effect.fight_step {
                collect_ex_point_changes(&step.act_effect, changes);
            }
        }
    }
    let ex_point_changes = |steps: &[sonettobuf::FightStep]| {
        let mut changes = Vec::new();
        for step in steps {
            collect_ex_point_changes(&step.act_effect, &mut changes);
        }
        changes
    };

    assert!(ex_point_changes(&fight_steps).is_empty());
    assert_eq!(ex_point_changes(&next_round_begin_steps), vec![2]);
    assert_eq!(
        fight_steps[0].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Changeround as i32)
    );
    assert_eq!(
        next_round_begin_steps[0].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Dealcard1 as i32)
    );
    let final_effects = &next_round_begin_steps.last().unwrap().act_effect;
    assert_eq!(
        final_effects
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            sonettobuf::effect_type_enum::EffectType::Cardspush as i32,
            sonettobuf::effect_type_enum::EffectType::Carddecknum as i32,
        ]
    );
}

#[test]
fn round_start_card_event_advances_buffs_added_late_in_round_start() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: [(10, 1010, vec![40]), (20, 1020, Vec::new())]
                .into_iter()
                .map(|(uid, buff_uid, passive_skill)| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill,
                    buffs: vec![BuffInfo {
                        uid: Some(buff_uid),
                        buff_id: Some(31390132),
                        from_uid: Some(uid),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(1, "AddBuff"), vec![30810116], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 104,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut after_start = SkillEffectSlot::new(
        ParsedBehavior::new(20002, "AddExPoint", vec![1]),
        TargetRequest::self_only(),
    );
    after_start.conditions = vec![ParsedCondition {
        opcode: 105,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::AfterRoundStart),
        raw_args: Vec::new(),
    }];
    after_start.compiled_route =
        ConditionRoute::compile(&after_start.conditions, Default::default());
    let mut power = SkillEffectSlot::new(
        ParsedBehavior::new(60291, "AddDevicePower", vec![1, 1]),
        TargetRequest::self_only(),
    );
    let raw_args = vec!["31390132".to_owned()];
    power.conditions = vec![ParsedCondition {
        opcode: 19105,
        type_name: "HasBuffId".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(19105, "HasBuffId", &raw_args)
            .unwrap(),
        raw_args,
    }];
    power.compiled_route = ConditionRoute::compile(&power.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot, after_start, power],
    });
    let mut managers = BattleManagers::seeded(&fight);

    let (_, next_round) = run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        1,
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(10, 30810116));
    assert!(!managers.buff.has_buff_id(10, 31390132));
    assert!(!managers.buff.has_buff_id(20, 31390132));
    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&next_round.frames, FightVersion::V7)
            .unwrap();
    let expiry_groups = steps
        .iter()
        .map(|step| {
            step.act_effect
                .iter()
                .filter(|effect| {
                    effect.effect_type
                        == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                })
                .filter_map(|effect| Some((effect.target_id?, effect.buff.as_ref()?.buff_id?)))
                .collect::<Vec<_>>()
        })
        .filter(|effects| !effects.is_empty())
        .collect::<Vec<_>>();
    assert_eq!(
        expiry_groups,
        vec![vec![(10, 30810116)], vec![(10, 31390132), (20, 31390132)]]
    );
    use sonettobuf::effect_type_enum::EffectType;
    let setup = &steps[1].act_effect;
    assert_eq!(setup.len(), 1);
    let reaction = &steps[2].act_effect;
    assert_eq!(
        reaction
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![EffectType::Buffdel as i32, EffectType::Fightstep as i32],
    );
    assert_eq!(managers.ex_point.get(10), 1);
    assert_eq!(managers.conduit.power(1, 1), 1);
    let round_start_card = next_round
        .events
        .iter()
        .position(|event| matches!(event, BattleEvent::Kind(EventKind::RoundStartCard)))
        .expect("round-start-card event");
    let expired = next_round
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffRemoved(change) if change.buff_id == 30810116),
        )
        .expect("duration expiry");
    assert!(round_start_card < expired);
    assert_eq!(
        next_round
            .events
            .iter()
            .filter(|event| matches!(event, BattleEvent::Kind(EventKind::RoundStartCard)))
            .count(),
        1
    );
}

#[test]
fn round_start_card_event_runs_buff_gated_skill_rules() {
    init_config();
    let (fight, catalog) = buff_gated_generic_temp_card_fixture();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let (_, next_round) = run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        1,
    )
    .unwrap();
    assert_buff_gated_generic_temp_card(&managers, &next_round);
}

#[test]
fn round_start_card_splits_buff_acts_and_skills_into_separate_command_steps() {
    init_config();
    let db = config::configs::get();
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3116),
                    team_type: Some(1),
                    current_hp: Some(1000),
                    buffs: vec![
                        BuffInfo {
                            uid: Some(1001),
                            buff_id: Some(31160141),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(1002),
                            buff_id: Some(31160099),
                            from_uid: Some(10),
                            layer: Some(2),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3087),
                    team_type: Some(1),
                    current_hp: Some(1000),
                    passive_skill: vec![30870341],
                    buffs: vec![BuffInfo {
                        uid: Some(2001),
                        buff_id: Some(30870131),
                        from_uid: Some(20),
                        duration: Some(2),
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
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    let mut managers = BattleManagers::seeded(&fight);

    let (_, next_round) = run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        1,
    )
    .unwrap();

    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&next_round.frames, FightVersion::V7)
            .unwrap();
    use sonettobuf::effect_type_enum::EffectType;
    assert_eq!(
        steps[0].act_effect[0].effect_type,
        Some(EffectType::Dealcard1 as i32)
    );
    assert_eq!(steps[1].act_effect.len(), 1);
    assert_eq!(
        steps[1].act_effect[0]
            .fight_step
            .as_ref()
            .and_then(|step| step.act_id),
        Some(31160141),
        "buff-act RoundStartCard reaction owns its own top-level command step"
    );
    assert_eq!(steps[2].act_effect.len(), 1);
    let skill_act_id = steps[2].act_effect[0]
        .fight_step
        .as_ref()
        .and_then(|step| step.act_effect.first())
        .and_then(|effect| effect.fight_step.as_ref())
        .and_then(|step| step.act_id);
    assert_eq!(
        skill_act_id,
        Some(30870341),
        "skill-lane RoundStartCard reaction opens a separate top-level command step"
    );
}

#[test]
fn condition_19106_runs_in_card_setup_stage_after_stage_106_duration_and_condition_106() {
    init_config();
    let db = config::configs::get();
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3142),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(1000),
                    passive_skill: vec![31421151],
                    skill_group1: vec![31420111, 31420112, 31420113],
                    skill_group2: vec![31420121, 31420122, 31420123],
                    buffs: vec![
                        BuffInfo {
                            uid: Some(1001),
                            buff_id: Some(31420004),
                            from_uid: Some(10),
                            duration: Some(2),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(1002),
                            buff_id: Some(31420001),
                            from_uid: Some(10),
                            layer: Some(1),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3087),
                    team_type: Some(1),
                    position: Some(2),
                    current_hp: Some(1000),
                    passive_skill: vec![30870341],
                    buffs: vec![BuffInfo {
                        uid: Some(2001),
                        buff_id: Some(30870131),
                        from_uid: Some(20),
                        duration: Some(2),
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
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(31420111),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 0,
        }))
        .unwrap();

    let (_, next_round) = run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        1,
    )
    .unwrap();

    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&next_round.frames, FightVersion::V7)
            .unwrap();
    use sonettobuf::effect_type_enum::EffectType;
    assert_eq!(
        steps[0].act_effect[0].effect_type,
        Some(EffectType::Dealcard1 as i32)
    );
    // Stage 105 (RoundStartCard): 1106 AddTempEnchantCard from 31420004.
    assert_eq!(
        steps[1].act_effect[0]
            .fight_step
            .as_ref()
            .and_then(|step| step.act_effect.first())
            .and_then(|effect| effect.effect_type),
        Some(EffectType::Spcardadd as i32)
    );
    // Stage 106 (CardSetup): takeStage=106 BUFFUPDATE -> 106 (31421151) -> 19106 (30870341).
    let stage_106 = &steps[2].act_effect;
    assert_eq!(
        stage_106[0].effect_type,
        Some(EffectType::Buffupdate as i32)
    );
    let nested_skill = |effect: &sonettobuf::ActEffect| {
        effect
            .fight_step
            .as_ref()
            .and_then(|step| step.act_effect.first())
            .and_then(|inner| inner.fight_step.as_ref())
            .and_then(|step| step.act_id)
    };
    assert_eq!(nested_skill(&stage_106[1]), Some(31421151));
    assert_eq!(nested_skill(&stage_106[2]), Some(30870341));
}
