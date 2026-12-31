use super::*;
use crate::engine::{
    manager::BattleManagers,
    skill::{
        behavior::classify::BehaviorSpec,
        effect::slot::{ParsedBehavior, ParsedSkillEffect, SkillEffectSlot},
        target::TargetRequest,
    },
};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn round_start_bonus_snapshots_remaining_pool_then_depletes_half() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![
                        BuffInfo {
                            uid: Some(20),
                            buff_id: Some(31340003),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(21),
                            buff_id: Some(31340008),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    buffs: [30810301, 30810302, 30810303, 31340003]
                        .into_iter()
                        .enumerate()
                        .map(|(index, buff_id)| BuffInfo {
                            uid: Some(22 + index as i64),
                            buff_id: Some(buff_id),
                            from_uid: Some(11),
                            ..Default::default()
                        })
                        .collect(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = buff_act::feature_command_origin(
        &managers
            .buff
            .active_features(&managers.hp)
            .into_iter()
            .find(|feature| buff_act::is_kind(feature, BuffActKind::HeatScaleTag))
            .unwrap(),
    )
    .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::ChangeValue { delta: 45 },
        ))
        .unwrap();

    let ops = round_start_attribute_rule_ops_for_team(
        &managers,
        crate::engine::skill::effect::catalog::global(),
        1,
    );

    assert_eq!(ops.len(), 9);
    assert!(ops[..2].iter().all(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(
            BuffGrantChild { act_info: Some(info), .. }
        ))) if info[0].param == [22]
    )));
    assert!(matches!(
        ops[2],
        RuleOp::Command(BattleCommand::Gauge(GaugeCommand {
            operation: GaugeOperation::ChangeValue { delta: -23 },
            raw_delta: Some(-22_500),
            ..
        }))
    ));
    assert_eq!(
        ops.iter()
            .filter_map(|op| match op {
                RuleOp::BuffActInfoMarker(BuffActInfoMarkerResult {
                    buff_uid,
                    act_id: 1062,
                    params,
                    ..
                }) => Some((*buff_uid, params.as_slice())),
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![(22, &[1_125][..]), (23, &[1_125][..]), (24, &[1_125][..])]
    );
    for op in &ops {
        if let RuleOp::Command(BattleCommand::Buff(BuffCommand::SetInternalState(state))) = op {
            managers
                .execute_buff(BuffCommand::SetInternalState(state.clone()))
                .unwrap();
        }
    }
    let next = round_start_attribute_rule_ops_for_team(
        &managers,
        crate::engine::skill::effect::catalog::global(),
        1,
    );
    assert_eq!(
        next.iter()
            .filter_map(|op| match op {
                RuleOp::BuffActInfoMarker(BuffActInfoMarkerResult { params, .. }) => {
                    Some(params.as_slice())
                }
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![&[2_250][..], &[2_250][..], &[2_250][..]]
    );
    assert_eq!(managers.gauge.get(key(1)).unwrap().current, 45);

    managers.hp.register(&FightEntityInfo {
        uid: Some(10),
        current_hp: Some(0),
        ..Default::default()
    });
    let catalog = crate::engine::skill::effect::catalog::global();
    assert!(matches!(
        round_start_attribute_rule_ops_for_team(&managers, catalog, 1).as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(grant))),
            RuleOp::Command(BattleCommand::Gauge(_)),
            ..
        ] if grant.target_uid == 11
    ));
    let transition = round_transition_attribute_rule_ops_for_team(&managers, 1);
    assert!(matches!(
        transition.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(grant))),
            RuleOp::Command(BattleCommand::Gauge(_)),
            ..
        ] if grant.target_uid == 11
    ));
    for op in transition {
        match op {
            RuleOp::Command(BattleCommand::Buff(command)) => {
                managers.execute_buff(command).unwrap();
            }
            RuleOp::Command(BattleCommand::Gauge(command)) => {
                managers.execute_gauge(command).unwrap();
            }
            _ => {}
        }
    }
    assert!(managers.buff.has_buff_id(11, 31340007));
    assert!(!managers.buff.has_buff_id(10, 31340007));
    assert_eq!(managers.gauge.get(key(1)).unwrap().current, 22);
    assert_eq!(managers.gauge.raw_value(key(1)), Some(22_500));
    for uid in [22, 23, 24] {
        assert_eq!(
            managers.buff.snapshot(11, uid).unwrap().act_info[0].param,
            [2_250]
        );
    }
}

#[test]
fn round_decay_truncates_depleted_raw_for_odd_raw_value() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31340003),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = buff_act::feature_command_origin(
        &managers
            .buff
            .active_features(&managers.hp)
            .into_iter()
            .find(|feature| buff_act::is_kind(feature, BuffActKind::HeatScaleTag))
            .unwrap(),
    )
    .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();
    managers
        .execute_gauge(
            GaugeCommand::new(origin, key(1), GaugeOperation::ChangeValue { delta: 55 })
                .with_raw_delta(55_815),
        )
        .unwrap();

    let ops = round_start_attribute_rule_ops_for_team(
        &managers,
        crate::engine::skill::effect::catalog::global(),
        1,
    );
    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(
                BuffGrantChild { act_info: Some(info), .. }
            ))),
            RuleOp::Command(BattleCommand::Gauge(GaugeCommand {
                operation: GaugeOperation::ChangeValue { delta: -28 },
                raw_delta: Some(-27_907),
                ..
            })),
        ] if info[0].param == [27]
    ));
    for op in ops {
        if let RuleOp::Command(BattleCommand::Gauge(command)) = op {
            managers.execute_gauge(command).unwrap();
        }
    }
    assert_eq!(managers.gauge.get(key(1)).unwrap().current, 27);
    assert_eq!(managers.gauge.raw_value(key(1)), Some(27_908));
}

#[test]
fn round_start_bonus_grants_zero_snapshot_without_depleting_empty_pool() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31340003),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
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
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = crate::engine::skill::effect::catalog::global();

    // Without Lingering Glow enabled (e.g. QTE battle), no attribute buff is granted.
    assert!(round_start_attribute_rule_ops_for_team(&managers, catalog, 1).is_empty());

    let origin = buff_act::feature_command_origin(
        &managers
            .buff
            .active_features(&managers.hp)
            .into_iter()
            .find(|feature| buff_act::is_kind(feature, BuffActKind::HeatScaleTag))
            .unwrap(),
    )
    .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();

    let ops = round_start_attribute_rule_ops_for_team(&managers, catalog, 1);
    assert_eq!(ops.len(), 2);
    assert!(ops.iter().zip([10, 11]).all(|(op, uid)| matches!(
        op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(
            BuffGrantChild {
                target_uid,
                buff_id: 31340007,
                act_info: Some(info),
                ..
            }
        ))) if *target_uid == uid && info[0].act_id == Some(1053) && info[0].param == [0]
    )));
    for op in ops {
        let RuleOp::Command(BattleCommand::Buff(command)) = op else {
            panic!("expected only BuffCommand when gauge is 0, got {op:?}");
        };
        managers.execute_buff(command).unwrap();
    }

    // Fractional raw remainder with visible current == 0 (e.g. ep=90002701 r6 after 1 -> 0 halving):
    // RenewTeam grants/renews param=[0] without emitting an invalid delta=0 GaugeCommand.
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::AccumulateRawValue {
                amount: 937,
                stream: 60191,
            },
        ))
        .unwrap();
    assert_eq!(managers.gauge.get(key(1)).unwrap().current, 0);
    assert_eq!(managers.gauge.raw_value(key(1)), Some(937));

    let transition = round_transition_attribute_rule_ops_for_team(&managers, 1);
    assert_eq!(transition.len(), 2);
    for op in transition {
        match op {
            RuleOp::Command(BattleCommand::Buff(command)) => {
                managers.execute_buff(command).unwrap();
            }
            other => panic!("expected only BuffCommand when visible current == 0, got {other:?}"),
        }
    }
    assert_eq!(managers.gauge.raw_value(key(1)), Some(937));
}

#[test]
fn direct_lingering_glow_gain_uses_the_active_team_modifier() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31270410),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = crate::engine::skill::rule::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(60191, "BloodPoolValueChange"),
    };
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();

    let ops = value_change_rule_ops(
        &managers,
        GaugeCommand::new(origin, key(1), GaugeOperation::ChangeValue { delta: 20 })
            .with_raw_delta(20_000)
            .with_progress_raw_delta(20_000),
    );

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Gauge(GaugeCommand {
            operation: GaugeOperation::AccumulateRawValue {
                amount: 21_600,
                stream: 60191,
            },
            raw_delta: Some(21_600),
            progress_raw_delta: Some(21_600),
            ..
        }))]
    ));
}

#[test]
fn activation_counter_floors_raw_progress_and_crystals_keep_separate_owners() {
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 31340163,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60246, "HeatScaleUseSkillAddCount"),
                vec![75_000],
                vec!["75000".to_owned()],
            ),
            TargetRequest::self_only(),
        )],
    });
    let card = feature(
        10,
        1,
        20,
        31340008,
        "CardNotCalSize",
        vec![951, 31340161, 31340163],
    );
    let tag = feature(10, 1, 21, 31340003, "HeatScaleTag", vec![1052]);
    let halo = feature(-1, 2, 30, 31340001, "MasterHalo", vec![771, 31340001]);
    let use_skill = feature(10, 1, 22, 31340004, "HeatScaleUseSkill", vec![1050]);
    let decrement = feature(
        10,
        1,
        23,
        31340005,
        "HeatScaleDecrCounter",
        vec![1062, 2_000],
    );
    let features = vec![tag, card, halo, use_skill, decrement];
    let mut managers = BattleManagers::default();
    let mut runtime = LingeringGlowRuntime::default();
    let enable = enable_rule_ops(&managers.gauge, &features, &catalog)
        .pop()
        .unwrap();
    let RuleOp::Command(BattleCommand::Gauge(command)) = enable.output else {
        panic!("gauge command");
    };
    managers.execute_gauge(command).unwrap();
    assert!(runtime.register(&managers.gauge, enable.create));

    let input = burn_or_halo_rule_op(
        &managers.gauge,
        &features,
        heat_scale::BurnOrHaloAdded {
            source_team: 1,
            target_uid: -1,
            buff_uid: 30,
            added_layers: 1,
            alive_enemy_count: 3,
        },
    )
    .unwrap();
    let RuleOp::Command(BattleCommand::Gauge(command)) = input.output else {
        panic!("gauge command");
    };
    let change = managers.execute_gauge(command).unwrap();
    assert!(runtime.apply_change(change, input.raw_delta));

    assert_eq!(managers.gauge.get(key(1)).unwrap().current, 1);
    assert_eq!(runtime.raw_value(1), 1_666);
    assert_eq!(
        visible_counter_info(&managers.gauge, &features, 1)
            .unwrap()
            .current,
        1
    );
    assert_eq!(
        runtime.decrement_counter_infos(&features, 1)[0].value,
        3_332
    );
    assert!(managers.emanation.select(10, 110));
    assert_eq!(managers.emanation.counts(10), [1, 1, 0]);
    assert_eq!(managers.emanation.choose(10, 0), Some(0));
}

#[test]
fn halo_gains_advance_destined_doom_at_the_shared_pool_cap() {
    let mut managers = BattleManagers::default();
    let pool = key(1);
    let tag = feature(10, 1, 20, 31340003, "HeatScaleTag", vec![1052]);
    let origin = buff_act::feature_command_origin(&tag).unwrap();
    let features = [
        tag,
        feature(-1, 2, 30, 31340001, "Radiance", vec![1048, 250, 102, 40]),
        feature(10, 1, 21, 31340005, "HeatScaleUseSkill", vec![1050]),
    ];
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            pool,
            GaugeOperation::Enable { max: Some(20) },
        ))
        .unwrap();

    let gain = burn_or_halo_rule_op(
        &managers.gauge,
        &features,
        heat_scale::BurnOrHaloAdded {
            source_team: 1,
            target_uid: -1,
            buff_uid: 30,
            added_layers: 2,
            alive_enemy_count: 1,
        },
    )
    .unwrap();
    let RuleOp::Command(BattleCommand::Gauge(command)) = gain.output else {
        panic!("expected a gauge command");
    };
    for operation in [
        GaugeOperation::ChangeValue { delta: 20 },
        GaugeOperation::ConsumeAccumulated {
            listener_uid: 21,
            listener_opcode: 1050,
            amount: 15,
        },
    ] {
        managers
            .execute_gauge(GaugeCommand::new(origin, pool, operation))
            .unwrap();
    }
    let change = managers.execute_gauge(command).unwrap();
    assert_eq!(change.progress_raw_delta, 10_000);
    assert_eq!(managers.gauge.get(pool).unwrap().current, 20);
    assert_eq!(
        visible_counter_info(&managers.gauge, &features, 1)
            .unwrap()
            .current,
        15
    );
}

#[test]
fn ready_cast_is_derived_from_the_subscriber_and_current_state() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    uid: Some(40),
                    buff_id: Some(999),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin =
        buff_act::feature_command_origin(&feature(10, 1, 20, 31340003, "HeatScaleTag", vec![1052]))
            .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::Enable { max: Some(200) },
        ))
        .unwrap();
    managers
        .execute_gauge(
            GaugeCommand::new(origin, key(1), GaugeOperation::ChangeValue { delta: 200 })
                .with_progress_raw_delta(150_000),
        )
        .unwrap();
    let mut runtime = LingeringGlowRuntime::default();
    assert!(runtime.register(
        &managers.gauge,
        HeatScaleCreate {
            team: 1,
            amount: 200,
            raw_amount: 200_000,
            source_buff_id: 31340003,
        },
    ));
    assert!(managers.emanation.select(10, 2));
    let use_skill = crate::engine::skill::subscriber::BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 30,
        buff_id: 31340004,
        amount: 1,
        team_type: 1,
        owner_alive: true,
        key: crate::engine::event::subscription::SubscriptionKey::new(
            crate::engine::event::kind::EventKind::AllyAction,
            crate::engine::skill::rule::DefinitionKey::new(1050, "HeatScaleUseSkill"),
        ),
        act_type: "HeatScaleUseSkill".to_owned(),
        effect_time: 0,
        effect_condition: 0,
        raw: "1050#150000#111,222,333#0#0#999#-50000".to_owned(),
        args: vec![150_000],
    };

    let cast = ready_cast_rule_ops(
        &managers,
        &crate::engine::skill::target::TargetPool::default(),
        &SkillEffectCatalog::default(),
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        &use_skill,
    )
    .unwrap();

    assert_eq!(cast.cast.skill_id, 333);
    assert_eq!(cast.cast.trigger_value, 150);
    assert_eq!(cast.cast.current, 50);
    assert_eq!(cast.cast.consume_buff_id, Some(999));
    assert!(matches!(
        cast.outputs.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                target_uid: 10,
                selector: BuffSelector::IdOrType(999),
                amount: 1,
                ..
            }))),
            RuleOp::Command(BattleCommand::Gauge(GaugeCommand {
                operation: GaugeOperation::ConsumeAccumulated {
                    listener_uid: 30,
                    listener_opcode: 1050,
                    amount: 100,
                },
                ..
            })),
            RuleOp::BuffActInfoMarker(BuffActInfoMarkerResult {
                target_uid: 10,
                buff_uid: 30,
                act_id: 1050,
                params,
                ..
            }),
            RuleOp::Skill(invocation),
        ] if params == &[50]
            && invocation.plan.skill_id == 333
            && invocation.mode == SkillExecutionMode::Active
    ));

    let progress_consume = cast.outputs.iter().find_map(|op| match op {
        RuleOp::Command(BattleCommand::Gauge(command))
            if matches!(command.operation, GaugeOperation::ConsumeAccumulated { .. }) =>
        {
            Some(*command)
        }
        _ => None,
    });
    managers.execute_gauge(progress_consume.unwrap()).unwrap();
    assert_eq!(managers.gauge.get(key(1)).unwrap().current, 200);
    assert_eq!(managers.gauge.accumulated_value(key(1), 30, 1050), Some(50));
}

#[test]
fn bloodtithe_and_lingering_glow_cannot_both_enable_for_one_team() {
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 31340163,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60246, "HeatScaleUseSkillAddCount"),
                vec![75_000],
                vec!["75000".to_owned()],
            ),
            TargetRequest::self_only(),
        )],
    });
    let glow_features = vec![
        feature(10, 1, 20, 31340003, "HeatScaleTag", vec![1052]),
        feature(
            10,
            1,
            21,
            31340008,
            "CardNotCalSize",
            vec![951, 31340161, 31340163],
        ),
    ];
    let blood_features = [
        feature(10, 1, 30, 6270501, "BloodPoolTag", vec![953]),
        feature(11, 1, 31, 6270501, "BloodPoolTag", vec![953]),
    ];

    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        version: Some(7),
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                model_id: Some(3120),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);

    let mut glow_first = BattleManagers::seeded(&fight);
    let enable = enable_rule_ops(&glow_first.gauge, &glow_features, &catalog)
        .pop()
        .unwrap();
    let RuleOp::Command(BattleCommand::Gauge(command)) = enable.output else {
        panic!("gauge command");
    };
    glow_first.execute_gauge(command).unwrap();
    assert!(bloodtithe::rule::enable_rule_op(&glow_first, &pool, &blood_features[0]).is_none());

    let mut blood_first = BattleManagers::seeded(&fight);
    let RuleOp::Command(BattleCommand::Gauge(command)) =
        bloodtithe::rule::enable_rule_op(&blood_first, &pool, &blood_features[0]).unwrap()
    else {
        panic!("gauge command");
    };
    blood_first.execute_gauge(command).unwrap();
    assert!(enable_rule_ops(&blood_first.gauge, &glow_features, &catalog).is_empty());
}

#[test]
fn ready_cast_targets_living_enemy_with_highest_configured_buff_layers() {
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(1_000),
                    buffs: vec![BuffInfo {
                        uid: Some(1001),
                        buff_id: Some(31340001),
                        layer: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(0),
                    buffs: vec![BuffInfo {
                        uid: Some(1002),
                        buff_id: Some(31340001),
                        layer: Some(20),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    team_type: Some(2),
                    position: Some(3),
                    current_hp: Some(1_000),
                    buffs: vec![BuffInfo {
                        uid: Some(1003),
                        buff_id: Some(31340001),
                        layer: Some(12),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let origin =
        buff_act::feature_command_origin(&feature(10, 1, 20, 31340003, "HeatScaleTag", vec![1052]))
            .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();
    managers
        .execute_gauge(
            GaugeCommand::new(origin, key(1), GaugeOperation::ChangeValue { delta: 150 })
                .with_progress_raw_delta(150_000),
        )
        .unwrap();

    let use_skill = crate::engine::skill::subscriber::BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 30,
        buff_id: 313400054,
        amount: 1,
        team_type: 1,
        owner_alive: true,
        key: crate::engine::event::subscription::SubscriptionKey::new(
            crate::engine::event::kind::EventKind::AllyAction,
            crate::engine::skill::rule::DefinitionKey::new(1050, "HeatScaleUseSkill"),
        ),
        act_type: "HeatScaleUseSkill".to_owned(),
        effect_time: 0,
        effect_condition: 0,
        raw: "1050#150000#111,222,333#31340001#10#31340002#-50000".to_owned(),
        args: vec![150_000],
    };

    let cast = ready_cast_rule_ops(
        &managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        &use_skill,
    )
    .unwrap();
    assert!(matches!(
        cast.outputs.last(),
        Some(RuleOp::Skill(invocation))
            if invocation.plan.skill_id == 111
                && invocation.target == crate::engine::skill::action::SkillTarget::Explicit(-3)
    ));
}

#[test]
fn ready_cast_prefers_boss_enemy_when_target_buff_stacks_tie() {
    use crate::engine::{
        manager::BattleManagers,
        skill::{
            effect::SkillEffectCatalog, rule::output::RuleOp, subscriber::BuffActSubscriber,
            target::TargetPool,
        },
    };
    use sonettobuf::{BuffActInfo, BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();

    let fight = Fight {
        version: Some(7),
        battle_id: Some(9000221),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1001),
                    buff_id: Some(313400054),
                    from_uid: Some(10),
                    act_info: vec![BuffActInfo {
                        act_id: Some(1050),
                        param: vec![150],
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(900022103),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    model_id: Some(900022101),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let origin =
        buff_act::feature_command_origin(&feature(10, 1, 20, 31340003, "HeatScaleTag", vec![1052]))
            .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();
    managers
        .execute_gauge(
            GaugeCommand::new(origin, key(1), GaugeOperation::ChangeValue { delta: 150 })
                .with_progress_raw_delta(150_000),
        )
        .unwrap();
    let use_skill = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 1001,
        buff_id: 313400054,
        amount: 1,
        team_type: 1,
        owner_alive: true,
        key: crate::engine::event::subscription::SubscriptionKey::new(
            crate::engine::event::kind::EventKind::AllyAction,
            crate::engine::skill::rule::DefinitionKey::new(1050, "HeatScaleUseSkill"),
        ),
        act_type: "HeatScaleUseSkill".to_owned(),
        effect_time: 0,
        effect_condition: 0,
        raw: "1050#150000#111,222,333#31340001#10#31340002#-50000".to_owned(),
        args: vec![150_000],
    };

    let target_for = |managers: &BattleManagers| {
        let cast = ready_cast_rule_ops(
            managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
            &use_skill,
        )
        .unwrap();
        match cast.outputs.last() {
            Some(RuleOp::Skill(invocation)) => invocation.target,
            other => panic!("expected skill invocation, got {other:?}"),
        }
    };

    // Both enemies at 0 Halo -> boss (-4) wins.
    assert_eq!(
        target_for(&managers),
        crate::engine::skill::action::SkillTarget::Explicit(-4)
    );

    // Both enemies tied at 3 Halo -> boss (-4) still wins.
    managers.buff.add(&managers.hp, 10, -2, 31340001, 3);
    managers.buff.add(&managers.hp, 10, -4, 31340001, 3);
    assert_eq!(
        target_for(&managers),
        crate::engine::skill::action::SkillTarget::Explicit(-4)
    );

    // Non-boss strictly higher (4 vs 3) -> non-boss (-2) wins.
    managers.buff.add(&managers.hp, 10, -2, 31340001, 1);
    assert_eq!(
        target_for(&managers),
        crate::engine::skill::action::SkillTarget::Explicit(-2)
    );
}

#[test]
fn ready_cast_breaks_non_boss_target_buff_ties_via_round_determinism() {
    use crate::engine::{
        manager::BattleManagers,
        runtime::determinism::{RoundDeterminism, SkillTargetChoice},
        skill::{
            effect::SkillEffectCatalog, rule::output::RuleOp, subscriber::BuffActSubscriber,
            target::TargetPool,
        },
    };
    use sonettobuf::{BuffActInfo, BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();

    let fight = Fight {
        version: Some(7),
        battle_id: Some(9000303),
        cur_wave: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1001),
                    buff_id: Some(313400054),
                    from_uid: Some(10),
                    act_info: vec![BuffActInfo {
                        act_id: Some(1050),
                        param: vec![150],
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(900030302),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(91_155),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    model_id: Some(900030301),
                    team_type: Some(2),
                    position: Some(3),
                    current_hp: Some(65_535),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let origin =
        buff_act::feature_command_origin(&feature(10, 1, 20, 31340003, "HeatScaleTag", vec![1052]))
            .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key(1),
            GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();
    managers
        .execute_gauge(
            GaugeCommand::new(origin, key(1), GaugeOperation::ChangeValue { delta: 150 })
                .with_progress_raw_delta(150_000),
        )
        .unwrap();
    let use_skill = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 1001,
        buff_id: 313400054,
        amount: 1,
        team_type: 1,
        owner_alive: true,
        key: crate::engine::event::subscription::SubscriptionKey::new(
            crate::engine::event::kind::EventKind::AllyAction,
            crate::engine::skill::rule::DefinitionKey::new(1050, "HeatScaleUseSkill"),
        ),
        act_type: "HeatScaleUseSkill".to_owned(),
        effect_time: 0,
        effect_condition: 0,
        raw: "1050#150000#111,222,333#31340001#10#31340002#-50000".to_owned(),
        args: vec![150_000],
    };

    managers.buff.add(&managers.hp, 10, -2, 31340001, 4);
    managers.buff.add(&managers.hp, 10, -4, 31340001, 4);

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_logic_target(111, 202);
    let seed = 42_u64;
    let fresh_next = RoundDeterminism::with_seed(seed).lua_random_index(100);
    for expected in [-4, -2] {
        let mut determinism = RoundDeterminism::with_seed(seed);
        determinism.enqueue_skill_target_choices([SkillTargetChoice {
            skill_id: 111,
            source_uid: 10,
            target_code: 202,
            targets: vec![expected],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        }]);
        let cast =
            ready_cast_rule_ops(&managers, &pool, &catalog, &mut determinism, &use_skill).unwrap();
        assert!(matches!(
            cast.outputs.last(),
            Some(RuleOp::Skill(invocation))
                if invocation.target == crate::engine::skill::action::SkillTarget::Explicit(expected)
        ));
        assert_eq!(determinism.lua_random_index(100), fresh_next);
    }

    // Unscripted tie falls back to lua_random_index over the tied candidates and advances RNG.
    let candidates = [-2_i64, -4_i64];
    let mut reference = RoundDeterminism::with_seed(seed);
    let expected_unscripted = candidates[reference.lua_random_index(candidates.len()).unwrap()];
    let mut unscripted = RoundDeterminism::with_seed(seed);
    let cast =
        ready_cast_rule_ops(&managers, &pool, &catalog, &mut unscripted, &use_skill).unwrap();
    assert!(matches!(
        cast.outputs.last(),
        Some(RuleOp::Skill(invocation))
            if invocation.target
                == crate::engine::skill::action::SkillTarget::Explicit(expected_unscripted)
    ));
    assert_eq!(
        unscripted.lua_random_index(100),
        reference.lua_random_index(100)
    );

    // Non-tied winner selects deterministically without advancing RNG.
    managers.buff.add(&managers.hp, 10, -2, 31340001, 1);
    let mut non_tied = RoundDeterminism::with_seed(seed);
    let cast = ready_cast_rule_ops(&managers, &pool, &catalog, &mut non_tied, &use_skill).unwrap();
    assert!(matches!(
        cast.outputs.last(),
        Some(RuleOp::Skill(invocation))
            if invocation.target == crate::engine::skill::action::SkillTarget::Explicit(-2)
    ));
    assert_eq!(non_tied.lua_random_index(100), fresh_next);
}

fn feature(
    owner_uid: i64,
    team_type: i32,
    buff_uid: i64,
    buff_id: i32,
    act_type: &str,
    values: Vec<i32>,
) -> ActiveBuffFeature {
    ActiveBuffFeature {
        owner_uid,
        source_uid: 10,
        buff_uid,
        buff_id,
        amount: 1,
        team_type,
        owner_alive: true,
        act_type: act_type.to_owned(),
        effect_time: 0,
        effect_condition: 0,
        raw: values
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join("#"),
        values,
    }
}
