use super::*;

#[test]
fn delegated_ultimate_uses_the_debit_that_actually_committed() {
    use crate::engine::manager::ex_point::ExPointKind;

    crate::test_support::init_config();
    let action = SkillRequest {
        source_uid: 10,
        skill_id: 30020131,
    };
    let delegating_skill = 311401511;
    let fixed_recipient_delegation = 100;
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [action.skill_id, delegating_skill, 312101412],
        [],
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: fixed_recipient_delegation,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(60175, "DirectUseBigSkill", Vec::new()),
            TargetRequest::self_only(),
        )],
    });
    for (kind, blocked) in [
        (ExPointKind::Common, false),
        (ExPointKind::Common, true),
        (ExPointKind::Faith, false),
    ] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        team_type: Some(1),
                        current_hp: Some(10_000),
                        ex_skill: Some(action.skill_id),
                        ex_point: Some(7),
                        ex_point_max: Some(5),
                        expoint_max_add: Some(7),
                        ex_point_type: Some(kind.as_wire()),
                        buffs: blocked
                            .then_some(BuffInfo {
                                uid: Some(100),
                                buff_id: Some(5081),
                                from_uid: Some(10),
                                ..Default::default()
                            })
                            .into_iter()
                            .collect(),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        team_type: Some(1),
                        current_hp: Some(10_000),
                        ex_point: Some(0),
                        passive_skill: vec![312101412],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let delegation = if kind == ExPointKind::Common {
            SkillRequest {
                source_uid: 11,
                skill_id: delegating_skill,
            }
        } else {
            SkillRequest {
                source_uid: 10,
                skill_id: fixed_recipient_delegation,
            }
        };
        let result = run(
            &mut managers,
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(delegation.into())],
        )
        .unwrap();
        let paid = if !blocked && kind == ExPointKind::Common {
            5
        } else {
            0
        };
        assert_eq!(managers.ex_point.get(10), 7);
        assert_eq!(managers.ex_point.round_ultimate_spend(1), paid);
        let readiness = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::BuffAdded(change)
                    if change.target_uid == 11 && change.buff_id == 31210125 =>
                {
                    Some(change.after_amount)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let expected = if paid > 0 { vec![paid] } else { Vec::new() };
        assert_eq!(readiness, expected);
        let order = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::AllyAction(cast) if cast.skill_id == action.skill_id => {
                    assert_eq!(cast.moxie_spent, paid);
                    assert_eq!(cast.additional_moxie, 0);
                    Some(0)
                }
                BattleEvent::ExPointChanged(change)
                    if change.target_uid == 10 && change.applied_delta != 0 =>
                {
                    Some(change.applied_delta)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(order, if blocked { vec![0] } else { vec![-5, 0, 5] });
    }
}

#[test]
fn delegated_ultimate_splits_base_cost_and_excess_moxie_for_consume_ex_point() {
    use crate::engine::runtime::record::FrameItem;

    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31140151, 31140131, 434411, 434421],
        [434431],
    );
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    model_id: Some(3114),
                    career: Some(1),
                    current_hp: Some(10_000),
                    ex_skill: Some(31140131),
                    ex_point: Some(6),
                    ex_point_max: Some(5),
                    expoint_max_add: Some(3),
                    passive_skill: vec![434411],
                    buffs: vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(434431),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(2_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    position: Some(2),
                    current_hp: Some(10_000),
                    ex_point: Some(0),
                    ex_point_max: Some(5),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(200_000),
                attr: Some(HeroAttribute {
                    hp: Some(200_000),
                    defense: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 0,
        skill_id: 31140151,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
    invocation.card_index = 1;

    let result = run(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 5);
    assert_eq!(managers.ex_point.get(11), 1);
    assert_eq!(managers.ex_point.round_ultimate_spend(1), 6);

    let completed = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::AllyAction(action) if action.skill_id == 31140131 => Some(action),
            _ => None,
        })
        .expect("delegated 31140131 must emit AllyAction");
    assert_eq!(completed.moxie_spent, 6);
    assert_eq!(completed.additional_moxie, 1);

    let flood = result
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::Skill {
                    skill_id: 31140151,
                    ..
                }
            )
        })
        .expect("Flood of Fiction 31140151 frame");
    let top_moxie = flood
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                BattleChange::ExPoint(
                    crate::engine::manager::ex_point::ExPointChanges::Value { change, .. },
                ) => Some(change.applied_delta),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        top_moxie,
        vec![-5, 5],
        "60175 must debit base cost (-5) before DIRECTUSEEXSKILL and refund (+5) after"
    );
    let ult = flood
        .items
        .iter()
        .find_map(|item| match item {
            FrameItem::Child(child)
                if matches!(
                    child.owner,
                    FrameOwner::Skill {
                        skill_id: 31140131,
                        ..
                    }
                ) =>
            {
                Some(child.as_ref())
            }
            _ => None,
        })
        .expect("delegated 31140131 child frame");
    let ult_moxie = ult
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                BattleChange::ExPoint(
                    crate::engine::manager::ex_point::ExPointChanges::Value { change, .. },
                ) => Some((change.target_uid, change.applied_delta)),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        ult_moxie,
        vec![(10, -1), (11, 1)],
        "60174 must debit excess Moxie (-1) and grant ally (+1) inside 31140131"
    );
    let buff_434421_layers = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change)
                if change.buff_id == 434421 =>
            {
                Some(change.after_amount)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        buff_434421_layers,
        vec![5, 6],
        "434421 must split into layer=5 on base debit and layer=6 on excess debit"
    );
    let damage = result
        .outcomes
        .iter()
        .map(RuleOutcome::applied_damage)
        .sum::<i32>();
    // Base rate (450% + 450% = 900%) * (2000 - 1000 = 1000) * might (1000 + 30 + 12 = 1042) = 9378
    assert_eq!(
        damage, 9_378,
        "434411 (58201 PerExPoint) must observe 1 held excess Moxie (+12 Ultimate Might) alongside 60174 (+30)"
    );
}

#[test]
fn delegated_ultimate_preserves_unpaid_base_cost_when_moxie_guard_blocks_debit() {
    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31140151, 31140131], []);
    for (initial_moxie, expected_additional, expected_final_moxie) in [(5, 0, 5), (6, 1, 5)] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        team_type: Some(1),
                        position: Some(1),
                        model_id: Some(3114),
                        career: Some(1),
                        current_hp: Some(10_000),
                        ex_skill: Some(31140131),
                        ex_point: Some(initial_moxie),
                        ex_point_max: Some(5),
                        expoint_max_add: Some(3),
                        buffs: vec![BuffInfo {
                            uid: Some(100),
                            buff_id: Some(5081),
                            from_uid: Some(10),
                            ..Default::default()
                        }],
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            attack: Some(2_000),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        team_type: Some(1),
                        position: Some(2),
                        current_hp: Some(10_000),
                        ex_point: Some(0),
                        ex_point_max: Some(5),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(200_000),
                    attr: Some(HeroAttribute {
                        hp: Some(200_000),
                        defense: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 0,
            skill_id: 31140151,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        invocation.card_index = 1;

        let result = run(
            &mut managers,
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            [RuleOp::Skill(invocation)],
        )
        .unwrap();

        assert_eq!(managers.ex_point.get(10), expected_final_moxie);
        assert_eq!(managers.ex_point.get(11), expected_additional);
        let completed = result
            .events
            .iter()
            .find_map(|event| match event {
                BattleEvent::AllyAction(action) if action.skill_id == 31140131 => Some(action),
                _ => None,
            })
            .expect("delegated 31140131 must emit AllyAction");
        assert_eq!(completed.moxie_spent, expected_additional);
        assert_eq!(completed.additional_moxie, expected_additional);
    }
}

#[test]
fn delegated_ultimate_uses_canonical_cost_when_skill_effect_omits_big_skill_point() {
    crate::test_support::init_config();
    // 31320131 is a Common-Moxie ultimate whose skill_effect row omits bigSkillPoint (0).
    assert_eq!(
        BattleManagers::seeded(&Fight::default())
            .catalog()
            .skill_big_skill_point(31320131),
        0
    );
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [311401511, 31320131], []);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    model_id: Some(3132),
                    current_hp: Some(10_000),
                    ex_skill: Some(31320131),
                    ex_point: Some(6),
                    ex_point_max: Some(5),
                    expoint_max_add: Some(3),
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
                    position: Some(2),
                    current_hp: Some(10_000),
                    ex_point: Some(0),
                    ex_point_max: Some(5),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(200_000),
                attr: Some(HeroAttribute {
                    hp: Some(200_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let result = run(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(
            SkillRequest {
                source_uid: 11,
                skill_id: 311401511,
            }
            .into(),
        )],
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 6);
    assert_eq!(managers.ex_point.round_ultimate_spend(1), 5);
    let deltas = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::ExPointChanged(change)
                if change.target_uid == 10 && change.applied_delta != 0 =>
            {
                Some(change.applied_delta)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(deltas, vec![-5, 5]);
    let completed = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::AllyAction(action) if action.skill_id == 31320131 => Some(action),
            _ => None,
        })
        .expect("delegated 31320131 must emit AllyAction");
    assert_eq!(completed.moxie_spent, 5);
    assert_eq!(completed.additional_moxie, 0);
}

#[test]
fn round_end_paid_ultimate_spends_before_hitting_the_marked_enemy() {
    use crate::engine::{event::kind::EventKind, runtime::record::FrameItem};

    crate::test_support::init_config();
    let entity = |uid, team, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30920001, 434931], []);
    for points in [7, 10] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        passive_skill: vec![434931],
                        ..entity(11, 1, 1)
                    },
                    FightEntityInfo {
                        model_id: Some(3092),
                        passive_skill: vec![30920001],
                        ex_skill: Some(30920151),
                        ex_point_max: Some(12),
                        ex_point: Some(points),
                        ..entity(10, 1, 2)
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    entity(-1, 2, 1),
                    FightEntityInfo {
                        buffs: vec![BuffInfo {
                            buff_id: Some(30920103),
                            uid: Some(100),
                            from_uid: Some(10),
                            duration: Some(1),
                            layer: Some(1),
                            ..Default::default()
                        }],
                        ..entity(-2, 2, 2)
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let result = run_group_event(
            BattleAccess::new(
                &mut managers,
                &TargetPool::from_fight(&fight),
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext {
                    current_round: 2,
                    ..Default::default()
                },
            ),
            BattleEvent::Kind(EventKind::RoundEnd),
            ReactionLane::Skills,
            Some(&[10]),
        )
        .unwrap();
        let cost = result.events.iter().position(|event| {
            matches!(event,
                BattleEvent::ExPointChanged(value) if value.applied_delta == -8
            )
        });
        let hit = result.events.iter().position(|event| {
            matches!(event,
                BattleEvent::Hit(value) if value.skill_id == 30920151 && value.target_uid == -2
            )
        });
        if points == 7 {
            assert_eq!((cost, hit, managers.ex_point.get(10)), (None, None, 7));
            assert_eq!(managers.ex_point.round_ultimate_spend(1), 0);
        } else {
            assert!(matches!((cost, hit), (Some(cost), Some(hit)) if cost < hit));
            assert_eq!(managers.ex_point.get(10), 2);
            assert_eq!(managers.ex_point.round_ultimate_spend(1), 8);
            let observer = result.events.iter().position(|event| matches!(event,
                BattleEvent::BuffAdded(change) if change.buff_id == 434921 && change.target_uid == 10
            ));
            assert!(matches!((cost, observer, hit),
                (Some(cost), Some(observer), Some(hit)) if cost < observer && observer < hit));
            assert_eq!(
                result
                    .events
                    .iter()
                    .filter(|event| matches!(event,
                        BattleEvent::AllyAction(action) if action.skill_id == 30920151
                            && action.target_uid == -2 && action.moxie_spent == 8
                    ))
                    .count(),
                1
            );
            let [FrameItem::Child(settlement)] = result.frames[0].items.as_slice() else {
                panic!("expected one round-end settlement event");
            };
            let is_cost = |item: &FrameItem| {
                matches!(item,
                    FrameItem::Change(change) if matches!(change.as_ref(),
                        BattleChange::ExPoint(crate::engine::manager::ex_point::ExPointChanges::Value { change, .. })
                            if change.target_uid == 10 && change.applied_delta == -8
                    )
                )
            };
            let [FrameItem::Child(passive), rest @ ..] = settlement.items.as_slice() else {
                panic!("expected the auto-cast passive before its debit");
            };
            let ultimate = passive
                .items
                .iter()
                .find_map(|item| match item {
                    FrameItem::Child(frame)
                        if matches!(
                            frame.owner,
                            FrameOwner::Skill {
                                skill_id: 30920151,
                                ..
                            }
                        ) =>
                    {
                        Some(frame)
                    }
                    _ => None,
                })
                .unwrap();
            assert!(!ultimate.items.iter().any(is_cost));
            assert!(rest.iter().any(is_cost));
            let reward = rest
                .iter()
                .find_map(|item| match item {
                    FrameItem::Child(frame)
                        if matches!(
                            frame.owner,
                            FrameOwner::Skill {
                                source_uid: 11,
                                skill_id: 434931,
                                target_uid: Some(11),
                                ..
                            }
                        ) =>
                    {
                        Some(frame)
                    }
                    _ => None,
                })
                .expect("the Moxie-spend subscriber owns the reaction");
            assert_eq!(
                reward
                    .items
                    .iter()
                    .filter(|item| matches!(item,
                        FrameItem::Child(frame) if matches!(frame.owner, FrameOwner::Skill {
                            source_uid: 11, skill_id: 434921, target_uid: Some(10), ..
                        })
                    ))
                    .count(),
                8
            );
            let payment = result
                .events
                .iter()
                .find_map(|event| match event {
                    BattleEvent::ExPointChanged(change) if change.applied_delta == -8 => {
                        Some(*change)
                    }
                    _ => None,
                })
                .unwrap();
            let common_spend = BattleEvent::ExPointChanged(payment);
            assert_eq!(common_spend.moxie_spender(), Some(10));
            let definition =
                crate::engine::skill::condition::registry::find_key(660008, "PerDecrExPoint")
                    .unwrap();
            let pool = TargetPool::from_fight(&fight);
            for (event, expected_target) in [
                (
                    BattleEvent::ExPointChanged(
                        crate::engine::event::payload::ExPointChangeEvent {
                            spent: false,
                            source_uid: -1,
                            ..payment
                        },
                    ),
                    Some(11),
                ),
                (
                    BattleEvent::ExPointChanged(
                        crate::engine::event::payload::ExPointChangeEvent {
                            kind: crate::engine::manager::ex_point::ExPointKind::Synchronization,
                            ..payment
                        },
                    ),
                    Some(11),
                ),
            ] {
                assert_eq!(event.moxie_spender(), None);
                assert_eq!(
                    reaction_skill_target(
                        &pool,
                        &event,
                        11,
                        definition.reaction_frame_target,
                        None,
                    ),
                    expected_target,
                );
            }
        }
    }
}

#[test]
fn paid_ultimate_runs_immediate_skill_reactions_before_payment() {
    use crate::engine::skill::action::ActionPayment;

    crate::test_support::init_config();
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [311401351, 311401441, 434425], []);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                ex_skill: Some(311401351),
                ex_point: Some(5),
                ex_point_max: Some(5),
                passive_skill: vec![311401441, 434425],
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(100),
                    buff_id: Some(311401111),
                    from_uid: Some(10),
                    layer: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let result = run_round_action(
        BattleAccess::new(
            &mut managers,
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
        ),
        [],
        Some(ActionPayment::ExPoint {
            cost: ExPointCommand::Spend(ExPointChange {
                origin: CARD_PLAY_ORIGIN,
                source_uid: 10,
                target_uid: 10,
                delta: -5,
                config_effect: 0,
                effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
            }),
            composition: Vec::new(),
        }),
        SkillInvocation {
            mode: SkillExecutionMode::Active,
            card_index: 1,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id: 311401351,
            }
            .into()
        },
    )
    .unwrap();

    let prep = result.events.iter().position(|event| {
        matches!(
            event,
            BattleEvent::BuffAdded(change) if change.buff_id == 311401431 && change.target_uid == 10
        )
    });
    let crit_stack = result.events.iter().position(|event| {
        matches!(
            event,
            BattleEvent::BuffAdded(change) if change.buff_id == 434425 && change.target_uid == 10
        )
    });
    assert!(
        matches!(
            (prep, crit_stack),
            (Some(prep), Some(crit_stack)) if prep < crit_stack
        ),
        "expected SkillAction immediate reaction before BeforePublish payment reaction: prep={prep:?} crit_stack={crit_stack:?}"
    );

    fn flatten_effects<'a>(
        steps: &'a [sonettobuf::FightStep],
        out: &mut Vec<&'a sonettobuf::ActEffect>,
    ) {
        for step in steps {
            for effect in &step.act_effect {
                out.push(effect);
                if let Some(child) = effect.fight_step.as_ref() {
                    flatten_effects(std::slice::from_ref(child), out);
                }
            }
        }
    }

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let mut wire = Vec::new();
    flatten_effects(&steps, &mut wire);
    let wire_prep = wire
        .iter()
        .position(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(311401431));
    let wire_crit = wire
        .iter()
        .position(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(434425));
    let wire_spend = wire.iter().position(|effect| {
        effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
            && effect.target_id == Some(10)
            && effect.effect_num == Some(-5)
    });
    assert!(
        matches!(
            (wire_prep, wire_crit, wire_spend),
            (Some(prep), Some(crit), Some(spend)) if prep < crit && crit < spend
        ),
        "expected wire order prep < crit < spend, got wire_prep={wire_prep:?} wire_crit={wire_crit:?} wire_spend={wire_spend:?}"
    );
}

#[test]
fn paid_ultimate_runs_immediate_skill_action_before_prepared_effects_and_payment() {
    use crate::engine::{manager::buff::moxie_field::Credit, skill::action::ActionPayment};

    crate::test_support::init_config();
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [311401351, 311401441, 434425], []);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    ex_skill: Some(311401351),
                    ex_point: Some(5),
                    ex_point_max: Some(5),
                    passive_skill: vec![311401441, 434425],
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(311401111),
                        from_uid: Some(10),
                        layer: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let field_uid = managers
        .buff
        .execute(
            &managers.hp,
            crate::engine::manager::buff::BuffCommand::Grant(
                crate::engine::manager::buff::BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(1, "AddBuff"),
                    },
                    source_uid: 20,
                    target_uid: 20,
                    buff_id: 31570007,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
            ),
        )
        .unwrap()
        .change
        .added
        .and_then(|added| added.buff.uid)
        .unwrap();
    managers.buff.credit_moxie_field(Credit {
        owner_uid: 20,
        buff_uid: field_uid,
        amount: 10,
    });
    let result = run_round_action(
        BattleAccess::new(
            &mut managers,
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
        ),
        [],
        Some(ActionPayment::ExPoint {
            cost: ExPointCommand::Spend(ExPointChange {
                origin: CARD_PLAY_ORIGIN,
                source_uid: 10,
                target_uid: 10,
                delta: -5,
                config_effect: 0,
                effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
            }),
            composition: Vec::new(),
        }),
        SkillInvocation {
            mode: SkillExecutionMode::Active,
            card_index: 1,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id: 311401351,
            }
            .into()
        },
    )
    .unwrap();

    fn flatten_effects<'a>(
        steps: &'a [sonettobuf::FightStep],
        out: &mut Vec<&'a sonettobuf::ActEffect>,
    ) {
        for step in steps {
            for effect in &step.act_effect {
                out.push(effect);
                if let Some(child) = effect.fight_step.as_ref() {
                    flatten_effects(std::slice::from_ref(child), out);
                }
            }
        }
    }

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let mut wire = Vec::new();
    flatten_effects(&steps, &mut wire);
    let wire_prep = wire
        .iter()
        .position(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(311401431));
    let wire_moxie_field = wire.iter().position(|effect| {
        effect.target_id == Some(20)
            && effect
                .buff_act_info
                .as_ref()
                .is_some_and(|info| info.act_id == Some(1157) && info.param == [10])
    });
    let wire_crit = wire
        .iter()
        .position(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(434425));
    let wire_spend = wire.iter().position(|effect| {
        effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
            && effect.target_id == Some(10)
            && effect.effect_num == Some(-5)
    });
    assert!(
        matches!(
            (wire_prep, wire_moxie_field, wire_crit, wire_spend),
            (Some(prep), Some(field), Some(crit), Some(spend))
                if prep < field && field < crit && crit < spend
        ),
        "expected wire order prep < moxie_field < crit < spend, got prep={wire_prep:?} field={wire_moxie_field:?} crit={wire_crit:?} spend={wire_spend:?}"
    );
}
