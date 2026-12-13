use super::*;

fn catalog(condition: ParsedCondition) -> SkillEffectCatalog {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(50012, "DirectUseSkillNoAct", vec![200, 1]),
        TargetRequest {
            code: 101,
            raw: Vec::new(),
        },
    );
    slot.conditions = vec![condition];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    catalog
}

fn condition(opcode: i32, type_name: &str, args: &[&str]) -> ParsedCondition {
    let args = args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
    ParsedCondition {
        opcode,
        type_name: type_name.to_owned(),
        kind: crate::engine::skill::condition::registry::parse(opcode, type_name, &args).unwrap(),
        raw_args: args,
    }
}

#[test]
fn round_end_key_receipt_requires_exact_subscription() {
    crate::test_support::init_config();

    for driver in [302, 306] {
        let behavior = ParsedBehavior::from_spec(
            ParsedBehavior::new(60205, "AddBuffAndAddSpecialCount", vec![90071, 5, 1]).spec,
            vec![90071, 5, 1],
            vec![
                "90071".into(),
                "5".into(),
                "1".into(),
                "31070111,31070121,31070131".into(),
            ],
        );

        let mut slot = SkillEffectSlot::new(behavior, TargetRequest::self_only());
        slot.conditions = vec![condition(driver, "None", &[])];
        slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
            &slot.conditions,
            Default::default(),
        );

        let key = DefinitionKey::new(driver, "None");
        assert!(
            slot.compiled_subscriptions()
                .unwrap()
                .iter()
                .any(|subscription| subscription.definition == key
                    && subscription.event == EventKind::RoundEnd)
        );

        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![slot],
        });

        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    current_hp: Some(1000),
                    buffs: vec![
                        BuffInfo {
                            uid: Some(1),
                            from_uid: Some(10),
                            buff_id: Some(90071),
                            layer: Some(5),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(2),
                            from_uid: Some(10),
                            buff_id: Some(31070111),
                            layer: Some(1),
                            act_common_params: Some("1003#1".into()),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };

        let mut managers = BattleManagers::seeded(&fight);
        managers.field.record_transfer(1);

        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: 100,
        });
        invocation.condition_key = Some(key);

        let ops = emit_all_ops(
            invocation,
            &managers,
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(BattleEvent::Kind(EventKind::RoundEnd)),
        )
        .unwrap();

        let mut commands = Vec::new();
        for op in ops {
            match op {
                RuleOp::Command(BattleCommand::Buff(command)) => commands.push(command),
                _ => panic!("unexpected rule op"),
            }
        }
        assert_eq!(commands.len(), 2);
        assert!(matches!(commands[0], BuffCommand::Grant(_)));
        assert!(matches!(commands[1], BuffCommand::AddSpecialCount(_)));

        let mut last_result = None;
        for command in commands {
            last_result = Some(managers.execute_buff(command).unwrap());
        }

        let result = last_result.unwrap();
        assert_eq!(result.change.refreshed.len(), 1);
        assert_eq!(
            result.decryption_key.is_some(),
            driver == 302,
            "RoundEnd driver {driver} must own the receipt"
        );
    }
}

#[test]
fn field_level_key_receipt_requires_exact_subscription() {
    crate::test_support::init_config();
    for (driver, name, expression, should_publish) in [
        (711039, "AddMagicCircle", "711039#30003", true),
        (
            712040,
            "RemoveMagicCircle",
            "712040#30002|711039#30003",
            false,
        ),
    ] {
        let key = DefinitionKey::new(driver, name);
        let args = vec![5];
        let spec = ParsedBehavior::new(60204, "AddBuffSpecialCount", args.clone()).spec;
        let behavior = ParsedBehavior::from_spec(
            spec,
            args,
            vec!["5".into(), "31070111,31070121,31070131".into()],
        );
        let mut slot = SkillEffectSlot::new(behavior, TargetRequest::self_only());
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), expression);
        slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
            &slot.conditions,
            Default::default(),
        );
        assert!(
            slot.compiled_subscriptions()
                .unwrap()
                .iter()
                .any(|subscription| subscription.definition == key
                    && subscription.event == EventKind::FieldChanged)
        );
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![slot],
        });
        let marker = BuffInfo {
            uid: Some(2),
            from_uid: Some(10),
            buff_id: Some(31070111),
            layer: Some(1),
            act_common_params: Some("1003#3".into()),
            ..Default::default()
        };
        let entity = FightEntityInfo {
            uid: Some(10),
            position: Some(1),
            current_hp: Some(1000),
            buffs: vec![marker],
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![entity],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let event = BattleEvent::FieldChanged(crate::engine::event::payload::FieldChangeEvent {
            origin: FIELD_ORIGIN,
            team: 1,
            kind: crate::engine::manager::field::FieldChangeKind::Level,
            field_id: 30003,
            before_level: 2,
            after_level: 3,
            before_progress: 80,
            after_progress: 100,
            overflow: 0,
        });
        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: 100,
        });
        invocation.condition_key = Some(key);
        let ops = emit_all_ops(
            invocation,
            &managers,
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(event),
        )
        .unwrap();
        let [RuleOp::Command(BattleCommand::Buff(BuffCommand::AddSpecialCount(count)))]: [RuleOp;
            1] = ops.try_into().ok().unwrap()
        else {
            panic!("expected routed special count for field driver {driver}");
        };
        assert_eq!((count.count, count.target_uid), (5, 10));
        let changes = managers
            .execute_buff(BuffCommand::AddSpecialCount(count))
            .unwrap();
        assert_eq!(changes.change.refreshed.len(), 1);
        assert_eq!(managers.buff.special_count(10, &[31070111]), 8);
        assert_eq!(
            changes.decryption_key.is_some(),
            should_publish,
            "Field driver {driver} receipt ownership"
        );
    }
}

#[test]
fn analysis_entry_decryption_key_receipt_is_routed() {
    use crate::engine::{
        event::payload::{BuffChangeEvent, BuffExpiry},
        manager::field::{FieldCommand, FieldDefinition, FieldOperation},
    };
    crate::test_support::init_config();
    let authored_catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let level_grant = authored_catalog
        .get(31070141)
        .unwrap()
        .slots
        .iter()
        .find(|slot| slot.behavior.slot == 6)
        .unwrap();
    for (marker_id, prefix, field_id, field_gate, seeded, added, expect_count, expect_receipt) in [
        (31070111, 1003, 0, true, true, true, false, false),
        (31070111, 1003, 30002, true, true, true, false, false),
        (31070111, 1003, 30003, true, true, false, false, false),
        (31070111, 1003, 30003, false, true, true, true, false),
        (31070111, 1003, 30003, true, false, true, true, false),
        (31070111, 1003, 30003, true, true, true, true, true),
        (31070121, 1003, 30003, true, true, true, true, true),
        (31070131, 1002, 30003, true, true, true, true, true),
        (228002, 1002, 30003, true, true, true, true, false),
        (228003, 1003, 30003, true, true, true, true, false),
    ] {
        let args = vec![5];
        let spec = ParsedBehavior::new(60204, "AddBuffSpecialCount", args.clone()).spec;
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(spec, args, vec!["5".into(), marker_id.to_string()]),
            TargetRequest::self_only(),
        );
        let expression = if field_gate {
            format!("10#{marker_id}&542004#30003")
        } else {
            format!("10#{marker_id}")
        };
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), &expression);
        slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
            &slot.conditions,
            Default::default(),
        );
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 31070141,
            slots: vec![slot, level_grant.clone()],
        });
        let buffs = seeded
            .then(|| BuffInfo {
                uid: Some(2),
                from_uid: Some(10),
                buff_id: Some(marker_id),
                layer: Some(1),
                act_common_params: Some(format!("{prefix}#0")),
                ..Default::default()
            })
            .into_iter()
            .collect();
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    current_hp: Some(1000),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        if field_id != 0 {
            managers
                .execute_field(FieldCommand {
                    origin: FIELD_ORIGIN,
                    team: 1,
                    operation: FieldOperation::DeployIfAbsent {
                        definition: FieldDefinition {
                            field_id,
                            duration: 3,
                        },
                        create_uid: 10,
                        initial_level: if field_id == 30003 { 3 } else { 2 },
                        thresholds: Vec::new(),
                    },
                })
                .unwrap();
        }
        let gain = BuffChangeEvent {
            source_uid: 10,
            target_uid: 10,
            buff_uid: 2,
            buff_id: marker_id,
            before_amount: i32::from(!added),
            after_amount: 1,
            added_type_total: None,
            act_id: 0,
            act_value: 0,
            replaced_fixed_max_hp: None,
            replaced_buff_id: None,
            depleted_by: None,
            expiry: BuffExpiry::None,
        };
        let event = if added {
            BattleEvent::BuffAdded(gain)
        } else {
            BattleEvent::BuffChanged(gain)
        };
        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: 31070141,
        });
        invocation.condition_key = Some(DefinitionKey::new(10, "BuffIdAdd"));
        let ops = emit_all_ops(
            invocation,
            &managers,
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(event),
        )
        .unwrap();
        if !expect_count {
            assert!(
                ops.is_empty(),
                "{expression}, field {field_id}, added {added}"
            );
            continue;
        }
        let [RuleOp::Command(BattleCommand::Buff(BuffCommand::AddSpecialCount(count)))]: [RuleOp;
            1] = ops.try_into().ok().unwrap()
        else {
            panic!("expected routed special count");
        };
        assert_eq!(
            (count.count, count.target_uid, count.marker_ids.as_slice()),
            (5, 10, &[marker_id][..])
        );
        let changes = managers
            .execute_buff(BuffCommand::AddSpecialCount(count))
            .unwrap();
        assert_eq!(changes.change.refreshed.len(), usize::from(seeded));
        assert_eq!(
            managers.buff.special_count(10, &[marker_id]),
            if seeded { 5 } else { 0 }
        );
        assert_eq!(
            changes.decryption_key.map(|receipt| receipt.target_uid()),
            expect_receipt.then_some(10),
            "Analysis-entry receipt for {marker_id}, field {field_id}, gate {field_gate}"
        );
    }
}

fn eureka_event(delta: i32) -> BattleEvent {
    let before = if delta < 0 { 2 } else { 1 };
    BattleEvent::EurekaChanged(crate::engine::event::payload::EurekaChangeEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "SpendEureka"),
        },
        source_uid: 20,
        target_uid: 20,
        power_id: 1,
        before,
        requested_delta: delta,
        applied_delta: delta,
        after: before + delta,
        overflow: 0,
    })
}

fn child_target(
    condition: ParsedCondition,
    key: DefinitionKey,
    context: TargetContext,
    delta: i32,
) -> i64 {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    current_hp: Some(1),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = catalog(condition);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.condition_key = Some(key);

    let children = child_skills(
        emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            context,
            &SkillOpTrigger::Event(eureka_event(delta)),
        )
        .unwrap(),
    );
    let SkillTarget::Explicit(target_uid) = children[0].target else {
        panic!("lost-power child should have an explicit target");
    };
    target_uid
}

#[test]
fn lost_power_direct_cast_targets_the_eureka_consumer() {
    assert_eq!(
        crate::engine::skill::condition::registry::find_key(571017, "LostPower")
            .map(|definition| definition.child_target_source),
        Some(crate::engine::skill::condition::registry::ChildTargetSource::Event)
    );
    assert_eq!(
        child_target(
            condition(571017, "LostPower", &["1", "1"]),
            DefinitionKey::new(571017, "LostPower"),
            TargetContext::default(),
            -1,
        ),
        20
    );
}

#[test]
fn another_eureka_condition_ignores_stale_lost_power_context() {
    assert_eq!(
        child_target(
            condition(589, "PowerIncrChange", &["1", "1", "1"]),
            DefinitionKey::new(589, "PowerIncrChange"),
            TargetContext {
                runtime_target_uid: 20,
                lost_power_id: 1,
                lost_power_amount: 1,
                ..Default::default()
            },
            1,
        ),
        10
    );
}

#[test]
fn conduit_ultimate_compound_counts_only_device_ultimates() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3144),
                current_hp: Some(1),
                ex_skill: Some(31440131),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let emit = |skill_id, mode| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 116370013,
        }
        .into();
        invocation.condition_key = Some(DefinitionKey::new(792208, "UseDeviceSkill"));
        invocation.phase = Some(SkillPhase::AfterDamage);
        let BattleEvent::SkillAction(mut action) = super::skill_action_event(0, 0) else {
            unreachable!();
        };
        action.skill_id = skill_id;
        action.mode = mode;
        emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(BattleEvent::SkillAction(action)),
        )
        .unwrap()
    };

    use crate::engine::skill::action::SkillExecutionMode;

    let ultimate = emit(31440131, SkillExecutionMode::Device);
    assert!(matches!(
        ultimate.as_slice(),
        [RuleOp::Command(BattleCommand::Indicator(change))]
            if change.indicator_id == 3712 && change.amount == 1
    ));
    assert!(emit(31440111, SkillExecutionMode::Device).is_empty());
    assert!(emit(31440131, SkillExecutionMode::Active).is_empty());
}

#[test]
fn round_end_conduit_counter_repeats_for_each_activation() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3144),
                position: Some(1),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .conduit
        .execute(
            crate::engine::manager::conduit::ConduitCommand::ChangeCounter(
                crate::engine::manager::conduit::ConduitCounterChange {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60297, "AddDeviceCounter"),
                    },
                    source_uid: 10,
                    team: 1,
                    skill_id: 0,
                    kind: crate::engine::manager::conduit::ConduitCounterKind::Activation,
                    delta: 7,
                },
            ),
        )
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 116370023,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(786303, "PerDeviceCounter"));

    let ops = emit_all_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Event(BattleEvent::Kind(EventKind::RoundEnd)),
    )
    .unwrap();

    assert_eq!(ops.len(), 7);
    assert!(ops.iter().all(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Indicator(change))
            if change.indicator_id == 3713 && change.amount == 1
    )));
}

#[test]
fn round_end_indicator_delete_emits_a_clear_command() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .indicator
        .add(crate::engine::manager::indicator::IndicatorCommand {
            indicator_id: 42,
            amount: 7,
            config_effect: 60016,
        });
    let pool = TargetPool::from_fight(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(60017, "DelIndicator", vec![42]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 98306,
        type_name: "IndicatorNum".to_owned(),
        kind: crate::engine::skill::condition::ParsedConditionKind::Not(Box::new(
            crate::engine::skill::condition::ParsedConditionKind::IndicatorAtLeast {
                indicator_id: 42,
                threshold: 10,
            },
        )),
        raw_args: vec!["42".to_owned(), "10".to_owned()],
    }];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    let emit = |managers: &BattleManagers| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        invocation.condition_key = Some(DefinitionKey::new(98306, "IndicatorNum"));
        emit_all_ops(
            invocation,
            managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(BattleEvent::Kind(EventKind::RoundEnd)),
        )
        .unwrap()
    };

    let ops = emit(&managers);

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::IndicatorClear(command))]
            if command.indicator_id == 42 && command.config_effect == 60017
    ));

    managers
        .indicator
        .add(crate::engine::manager::indicator::IndicatorCommand {
            indicator_id: 42,
            amount: 3,
            config_effect: 60016,
        });
    assert!(emit(&managers).is_empty());
}
