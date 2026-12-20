use super::*;
use crate::engine::skill::condition::parse_conditions;
use crate::test_support::init_config;

#[test]
fn living_teammate_count_qualifies_the_explicit_round_start_marker() {
    init_config();
    let db = config::configs::get();
    for (raw, driver) in [
        ("73102#3&102", DefinitionKey::new(102, "None")),
        ("73102#3", DefinitionKey::new(73102, "TeammateAliveNum")),
    ] {
        let route =
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()).unwrap();
        assert_eq!(route.branches[0].driver_key(), Some(driver));
    }
}

#[test]
fn completed_effect_tag_route_rejects_malformed_arguments() {
    init_config();
    let db = config::configs::get();
    let condition = DefinitionKey::new(34208, "UseSkillEffectTag");
    for (raw, args) in [
        ("34208", vec![]),
        ("502208#0&34208#1#bad", vec!["1", "bad"]),
        ("34208#1#", vec!["1", ""]),
        ("34208#1,,2", vec!["1,,2"]),
        ("34208#1，，2", vec!["1，，2"]),
    ] {
        assert_eq!(
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()),
            Err(RouteError::MalformedConditionArguments {
                condition,
                args: args.into_iter().map(str::to_owned).collect(),
            }),
        );
    }
}

#[test]
fn buff_absence_for_allied_reactions_requires_an_allied_action_driver() {
    init_config();
    let db = config::configs::get();
    let condition = DefinitionKey::new(57212, "NoBuffId");

    for raw in ["57212#12520201", "103&57212#12520201"] {
        assert_eq!(
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()),
            Err(RouteError::MissingConditionDriver {
                condition,
                event: EventKind::AllyAction,
            }),
            "{raw}"
        );
    }

    let raw = "501212&542212#1251001&25212&57212#12520201";
    let route = ConditionRoute::compile(&parse_conditions(db, raw), Default::default()).unwrap();
    assert_eq!(
        route.branches[0].driver_key(),
        Some(DefinitionKey::new(501212, "UseHurtSkill"))
    );
    let subscriptions = route.branches[0].subscriptions();
    assert_eq!(subscriptions.len(), 1);
    assert_eq!(subscriptions[0].event, EventKind::AllyAction);
}

#[test]
fn version_seven_attacker_setup_keeps_compound_condition_timing() {
    init_config();
    let db = config::configs::get();
    for (raw, expected) in [
        ("103&508104#0", [103].as_slice()),
        ("1103#500|508104#0", [1103, 508104].as_slice()),
    ] {
        let route =
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()).unwrap();
        for owner in [
            Some((FightVersion::V7, 1)),
            Some((FightVersion::V7, 2)),
            Some((FightVersion::V6, 1)),
            None,
        ] {
            assert_eq!(
                route
                    .setup_drivers(SetupStage::RoundStart, 1, owner)
                    .map(|key| key.opcode)
                    .collect::<Vec<_>>(),
                expected,
                "{raw} {owner:?}",
            );
            assert!(
                route
                    .setup_drivers(SetupStage::RoundStartLate, 0, owner)
                    .next()
                    .is_none(),
                "{raw} {owner:?}",
            );
        }
    }
}

#[test]
fn bloodtithe_gain_routes_require_scalar_progress() {
    init_config();
    let db = config::configs::get();
    let row = db.skill_effect.get(8300201).unwrap();
    let grant = BehaviorSpec::new(1, "AddBuff");
    let progress = BehaviorSpec::new(60107, "ProgressChange");
    for (raw, opcode) in [
        (&row.condition2, 742209),
        (&row.condition3, 742210),
        (&row.condition4, 742106),
    ] {
        let conditions = parse_conditions(db, raw);
        let driver = DefinitionKey::new(opcode, "PerBloodPoolAddOrDec");
        let route = ConditionRoute::compile_for_behavior(&conditions, &progress).unwrap();
        assert_eq!(route.branches[0].driver_key(), Some(driver));
        let rejected = |raw: &str, behavior: &BehaviorSpec| {
            let conditions = parse_conditions(db, raw);
            assert_eq!(
                ConditionRoute::compile_for_behavior(&conditions, behavior),
                Err(RouteError::StandaloneConditionRequired {
                    condition: driver,
                    actual: behavior.key.clone(),
                    required: DefinitionKey::new(60107, "ProgressChange"),
                }),
                "{raw}"
            );
        };
        rejected(raw, &grant);
        rejected(&format!("210&{raw}"), &progress);
        rejected(&format!("208&210&{raw}"), &progress);
        rejected(&format!("{raw}&210"), &progress);
        rejected(&format!("19004#30631|{raw}"), &progress);
        rejected(&format!("{raw}!"), &progress);
        rejected(&format!("{raw}！"), &progress);
    }
}

#[test]
fn predicate_order_does_not_change_the_after_hit_route() {
    init_config();
    let expected = Some(ConditionDriver::Trigger(ConditionTrigger {
        key: crate::engine::skill::rule::DefinitionKey::new(210, "None"),
        event: EventKind::SkillAction,
        phase: Some(SkillPhase::AfterHit),
    }));

    for raw in ["210&19004#30631", "19004#30631&210"] {
        let conditions = parse_conditions(config::configs::get(), raw);
        let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

        assert_eq!(route.branches[0].driver, expected);
        assert_eq!(route.branches[0].subscriptions().len(), 1);
        assert_eq!(
            route.branches[0].subscriptions()[0].event,
            EventKind::SkillAction
        );
        assert_eq!(route.branches[0].conditions.len(), 2);
    }
}

#[test]
fn life_more_subscribes_after_damage_unless_an_explicit_trigger_owns_the_slot() {
    init_config();
    let db = config::configs::get();
    for (skill, opcode, name, phase) in [
        (3120004, 2210, "LifeMore", SkillPhase::AfterDamage),
        (1221001, 25210, "UseExSkill", SkillPhase::AfterHit),
        (9291013, 25210, "UseExSkill", SkillPhase::AfterHit),
    ] {
        let row = db.skill_effect.get(skill).unwrap();
        let route =
            ConditionRoute::compile(&parse_conditions(db, &row.condition1), Default::default())
                .unwrap();
        assert_eq!(
            route.branches[0].subscriptions(),
            vec![ConditionTrigger {
                key: DefinitionKey::new(opcode, name),
                event: EventKind::SkillAction,
                phase: Some(phase),
            }]
        );
    }
}

#[test]
fn team_roster_predicate_leaves_assassination_as_the_compound_driver() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "1000212#3122,3123&1001212");
    let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(1001212, "Assassinate",),
            event: EventKind::AllyAction,
            phase: None,
        }))
    );
    assert_eq!(route.branches[0].conditions.len(), 2);
}

#[test]
fn leading_reactive_predicate_drives_all_of_its_declared_events() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "583004#90071#20");
    let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

    assert_eq!(
        route.branches[0].subscriptions(),
        vec![
            ConditionTrigger {
                key: crate::engine::skill::rule::DefinitionKey::new(
                    583004,
                    "AccTeamAddBuffCountByBuffId",
                ),
                event: EventKind::BuffAdded,
                phase: None,
            },
            ConditionTrigger {
                key: crate::engine::skill::rule::DefinitionKey::new(
                    583004,
                    "AccTeamAddBuffCountByBuffId",
                ),
                event: EventKind::BuffChanged,
                phase: None,
            },
        ]
    );
}

#[test]
fn standalone_action_threshold_owns_the_ally_action_route() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "535212#31060004#3");
    let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(535212, "TypeIdBuffCountMoreThan",),
            event: EventKind::AllyAction,
            phase: None,
        }))
    );
}

#[test]
fn power_change_uses_the_critical_condition_timing() {
    init_config();
    let route = ConditionRoute::compile_for_behavior(
        &parse_conditions(config::configs::get(), "30210"),
        &BehaviorSpec::new(50017, "ChangePower"),
    )
    .unwrap();
    assert_eq!(route.branches[0].driver, None);
    assert_eq!(
        route.branches[0].subscriptions(),
        vec![ConditionTrigger {
            key: DefinitionKey::new(30210, "AttackCrit"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }]
    );
}

#[test]
fn incompatible_drivers_fail_instead_of_using_the_first_condition() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "208&210");

    assert!(matches!(
        ConditionRoute::compile(&conditions, Default::default()),
        Err(RouteError::ConflictingConditionDrivers { .. })
    ));
}

#[test]
fn the_ultimate_owns_timing_when_qualified_by_its_effect_tag() {
    init_config();
    for (raw, key, phase) in [
        (
            "25210&500210#1&34210#5",
            DefinitionKey::new(25210, "UseExSkill"),
            SkillPhase::AfterHit,
        ),
        (
            "34210#5&500210#1&25210",
            DefinitionKey::new(25210, "UseExSkill"),
            SkillPhase::AfterHit,
        ),
        (
            "34210#3",
            DefinitionKey::new(34210, "UseSkillEffectTag"),
            SkillPhase::HitPassives,
        ),
    ] {
        let conditions = parse_conditions(config::configs::get(), raw);
        let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();
        assert_eq!(
            route.branches[0].driver,
            Some(ConditionDriver::Trigger(ConditionTrigger {
                key,
                event: EventKind::SkillAction,
                phase: Some(phase),
            })),
        );
        assert_eq!(route.branches[0].conditions.len(), conditions.len());
    }
}

#[test]
fn tag_qualification_requires_a_supported_positive_pair_in_one_branch() {
    init_config();
    let db = config::configs::get();
    for raw in [
        "25210#1&34210#5",
        "25210&34210#bad",
        "25210!&34210#5",
        "25210&34210#5!",
    ] {
        assert!(matches!(
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()),
            Err(RouteError::ConflictingConditionDrivers { .. })
        ));
    }

    let alternatives = parse_conditions(db, "25210|34210#5");
    let route = ConditionRoute::compile(&alternatives, Default::default()).unwrap();
    assert_eq!(
        route
            .branches
            .iter()
            .filter_map(ConditionBranchRoute::driver_key)
            .collect::<Vec<_>>(),
        [
            DefinitionKey::new(25210, "UseExSkill"),
            DefinitionKey::new(34210, "UseSkillEffectTag")
        ]
    );
}

#[test]
fn pre_effect_publication_owns_same_phase_action_conditions() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "502203#0&34203#1#2&500203#1");

    let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(34203, "UseSkillEffectTag"),
            event: EventKind::SkillEffectStarted,
            phase: Some(SkillPhase::Immediate),
        }))
    );
}

#[test]
fn shell_deploy_condition_keeps_parent_specific_timing() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "214");

    let shell = ConditionRoute::compile(&conditions, Default::default()).unwrap();
    let synchronization = ConditionRoute::compile_for_behavior(
        &conditions,
        &crate::engine::skill::behavior::classify::BehaviorSpec::new(
            100022,
            "EzioBigSkillCheckTimes",
        ),
    )
    .unwrap();

    assert_eq!(
        shell.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(214, "None"),
            event: EventKind::ShellDeployed,
            phase: None,
        }))
    );
    assert_eq!(
        synchronization.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(214, "None"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::HitPassives),
        }))
    );
}

#[test]
fn incoming_attack_conditions_only_subscribe_transactional_behaviors() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "33204&25204");

    let transaction = ConditionRoute::compile_for_behavior(
        &conditions,
        &crate::engine::skill::behavior::classify::BehaviorSpec::new(50014, "ConsumeBuffByTypeId"),
    )
    .unwrap();
    let modifier = ConditionRoute::compile_for_behavior(
        &conditions,
        &crate::engine::skill::behavior::classify::BehaviorSpec::new(10004, "AttrFix"),
    )
    .unwrap();

    assert_eq!(
        transaction.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(33204, "HurtRestraint"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }))
    );
    assert_eq!(modifier.branches[0].driver, None);
    assert!(modifier.branches[0].subscriptions().is_empty());
}

#[test]
fn pre_effect_power_compare_owns_compatible_immediate_conditions() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "66203#1#0&180203#1#1#2");

    let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(180203, "PowerCompare"),
            event: EventKind::SkillEffectStarted,
            phase: Some(SkillPhase::Immediate),
        }))
    );
    assert_eq!(route.branches[0].conditions.len(), 2);
}

#[test]
fn configured_buff_consumption_owns_source_opening() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "203");
    let route = ConditionRoute::compile_for_behavior(
        &conditions,
        &crate::engine::skill::behavior::classify::BehaviorSpec::new(50014, "ConsumeBuffByTypeId"),
    )
    .unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(203, "None"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::SourceOpening),
        }))
    );
}

#[test]
fn career_predicate_preserves_the_exact_skill_action_driver() {
    init_config();
    let expected = Some(ConditionDriver::Trigger(ConditionTrigger {
        key: crate::engine::skill::rule::DefinitionKey::new(629210, "TeammateInjuryCount"),
        event: EventKind::SkillAction,
        phase: None,
    }));

    for raw in ["16210#1&629210#3", "629210#3&16210#1"] {
        let conditions = parse_conditions(config::configs::get(), raw);
        let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

        assert_eq!(route.branches[0].driver, expected);
        assert_eq!(route.branches[0].conditions.len(), 2);
    }
}

#[test]
fn buff_sync_drives_its_companion_enemy_buff_count_predicate() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "19104#30810102&565104#4150001#6");

    let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Setup(ConditionSetup {
            key: crate::engine::skill::rule::DefinitionKey::new(19104, "HasBuffId"),
            stage: SetupStage::BuffSync,
            priority: 0,
        }))
    );
    assert_eq!(route.branches[0].conditions.len(), 2);
}

#[test]
fn setup_condition_compiles_to_its_stage() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "595002#3091");
    let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Setup(ConditionSetup {
            key: crate::engine::skill::rule::DefinitionKey::new(595002, "TargetIncludeHero",),
            stage: SetupStage::EnterFight,
            priority: 0,
        }))
    );
}

#[test]
fn entity_count_event_comes_from_its_exact_definition() {
    init_config();
    let conditions = parse_conditions(config::configs::get(), "24102");
    let route = ConditionRoute::compile(&conditions, Default::default()).unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(24102, "TeammateAlive"),
            event: EventKind::RoundStart,
            phase: None,
        }))
    );
}

#[test]
fn round_interval_owns_timing_when_qualified_by_a_living_teammate() {
    init_config();
    let db = config::configs::get();
    for skill_id in [212000242, 1163855126] {
        let row = db.skill_effect.get(skill_id).unwrap();
        let expected = Some(ConditionDriver::Setup(ConditionSetup {
            key: DefinitionKey::new(45102, "HeroRoundInterval"),
            stage: SetupStage::RoundTransitionStart,
            priority: 0,
        }));
        for raw in [&row.condition1, &row.condition2] {
            let route =
                ConditionRoute::compile(&parse_conditions(db, raw), Default::default()).unwrap();
            assert_eq!(route.branches[0].driver, expected);
        }
    }
}

#[test]
fn common_lifecycle_and_buff_gate_routes_compile_exactly() {
    init_config();
    let setup = ConditionRoute::compile(
        &parse_conditions(config::configs::get(), "5"),
        Default::default(),
    )
    .unwrap();
    let round_start = ConditionRoute::compile(
        &parse_conditions(config::configs::get(), "57104#530000111&57104#530000112"),
        Default::default(),
    )
    .unwrap();
    let action = ConditionRoute::compile(
        &parse_conditions(config::configs::get(), "208&19208#30631"),
        Default::default(),
    )
    .unwrap();

    assert_eq!(
        setup.branches[0].driver,
        Some(ConditionDriver::Setup(ConditionSetup {
            key: crate::engine::skill::rule::DefinitionKey::new(5, "EnterFight"),
            stage: SetupStage::EnterFight,
            priority: 0,
        }))
    );
    assert_eq!(round_start.branches[0].driver, None);
    assert_eq!(
        round_start.branches[0].subscriptions(),
        vec![ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(57104, "NoBuffId"),
            event: EventKind::RoundStart,
            phase: None,
        }]
    );
    assert_eq!(
        action.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(208, "None"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }))
    );
    assert_eq!(action.branches[0].conditions.len(), 2);
}

#[test]
fn bloodtithe_spend_owns_the_contextual_no_buff_setup_route() {
    init_config();
    let route = ConditionRoute::compile_for_behavior(
        &parse_conditions(config::configs::get(), "57104#31200143"),
        &crate::engine::skill::behavior::classify::BehaviorSpec::new(60211, "ConsumeBloodAddBuff2"),
    )
    .unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Setup(ConditionSetup {
            key: crate::engine::skill::rule::DefinitionKey::new(57104, "NoBuffId"),
            stage: SetupStage::RoundStart,
            priority: 3,
        }))
    );
}

#[test]
fn active_skill_tag_stays_a_predicate_on_the_ally_action_driver() {
    init_config();
    let route = ConditionRoute::compile(
        &parse_conditions(config::configs::get(), "502212#1&34212#3"),
        Default::default(),
    )
    .unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(502212, "ActiveUseSkill"),
            event: EventKind::AllyAction,
            phase: None,
        }))
    );
    assert_eq!(route.branches[0].conditions.len(), 2);
}

#[test]
fn can_use_skill_stays_a_predicate_on_its_exact_skill_action_driver() {
    init_config();
    let route = ConditionRoute::compile(
        &parse_conditions(
            config::configs::get(),
            "507201#308801711&615201#308801711&578#20",
        ),
        Default::default(),
    )
    .unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(507201, "UseSkillId"),
            event: EventKind::SkillAction,
            phase: None,
        }))
    );
    assert_eq!(route.branches[0].conditions.len(), 3);
    assert_eq!(
        route.branches[0].conditions[1].key,
        crate::engine::skill::rule::DefinitionKey::new(615201, "CanUseSkill")
    );
}

#[test]
fn hp_threshold_stays_a_predicate_on_the_attacked_driver() {
    init_config();
    let route = ConditionRoute::compile(
        &parse_conditions(config::configs::get(), "1209#300&22209"),
        Default::default(),
    )
    .unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(22209, "BeAttacked"),
            event: EventKind::TargetAttacked,
            phase: None,
        }))
    );
    assert_eq!(route.branches[0].conditions.len(), 2);
}

#[test]
fn reality_attack_routes_the_grant_without_resubscribing_the_modifier() {
    init_config();
    let db = config::configs::get();
    let row = db.skill_effect.get(1163855086).unwrap();
    let modifier = BehaviorSpec::new(10004, "AttrFix");
    let grant = BehaviorSpec::new(1, "AddBuff");
    let modifier_route =
        ConditionRoute::compile_for_behavior(&parse_conditions(db, &row.condition1), &modifier)
            .unwrap();
    let grant_route =
        ConditionRoute::compile_for_behavior(&parse_conditions(db, &row.condition2), &grant)
            .unwrap();

    assert!(modifier_route.branches[0].subscriptions().is_empty());
    assert_eq!(
        grant_route.branches[0].subscriptions(),
        [ConditionTrigger {
            key: DefinitionKey::new(20204, "HurtReal"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }]
    );
    let explicit_hit = ConditionRoute::compile_for_behavior(
        &parse_conditions(db, &db.skill_effect.get(512011202).unwrap().condition1),
        &BehaviorSpec::new(30005, "LostLife"),
    )
    .unwrap();
    assert_eq!(
        explicit_hit.branches[0].subscriptions(),
        [ConditionTrigger {
            key: DefinitionKey::new(22204, "BeAttacked"),
            event: EventKind::TargetAttacked,
            phase: None,
        }]
    );
    for (raw, output) in [
        (
            &db.skill_effect.get(811446).unwrap().condition1,
            BehaviorSpec::new(20002, "AddExPoint"),
        ),
        (
            &db.skill_effect.get(1194008).unwrap().condition2,
            BehaviorSpec::new(30004, "Disperse2"),
        ),
    ] {
        let route =
            ConditionRoute::compile_for_behavior(&parse_conditions(db, raw), &output).unwrap();
        assert!(route.branches[0].subscriptions().is_empty());
    }
}

#[test]
fn mirror_rule_compounds_keep_one_exact_driver() {
    init_config();

    let cases = [
        (
            "45100#2#1&57100#11790011",
            ConditionDriver::Setup(ConditionSetup {
                key: crate::engine::skill::rule::DefinitionKey::new(45100, "HeroRoundInterval"),
                stage: SetupStage::RoundStart,
                priority: -1,
            }),
        ),
        (
            "22209&19209#11790012",
            ConditionDriver::Trigger(ConditionTrigger {
                key: crate::engine::skill::rule::DefinitionKey::new(22209, "BeAttacked"),
                event: EventKind::TargetAttacked,
                phase: None,
            }),
        ),
        (
            "51213#11790022#5&19213#11790012",
            ConditionDriver::Trigger(ConditionTrigger {
                key: crate::engine::skill::rule::DefinitionKey::new(19213, "HasBuffId"),
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::HitPassives),
            }),
        ),
        (
            "51213#11790022#5&57213#11790012",
            ConditionDriver::Trigger(ConditionTrigger {
                key: crate::engine::skill::rule::DefinitionKey::new(57213, "NoBuffId"),
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::HitPassives),
            }),
        ),
    ];

    for (raw, expected) in cases {
        let route = ConditionRoute::compile(
            &parse_conditions(config::configs::get(), raw),
            Default::default(),
        )
        .unwrap();
        assert_eq!(route.branches[0].driver, Some(expected));
        assert_eq!(route.branches[0].conditions.len(), 2);
    }
}

#[test]
fn captured_conditions_keep_their_exact_drivers() {
    init_config();

    let unconditional = ConditionRoute::compile(
        &parse_conditions(config::configs::get(), "0"),
        Default::default(),
    )
    .unwrap();
    let bloodtithe = ConditionRoute::compile(
        &parse_conditions(config::configs::get(), "1203#800&740203#50#999"),
        Default::default(),
    )
    .unwrap();
    let critical_field = ConditionRoute::compile(
        &parse_conditions(config::configs::get(), "30210&542210#30003"),
        Default::default(),
    )
    .unwrap();

    assert_eq!(unconditional.branches[0].driver, None);
    assert_eq!(
        bloodtithe.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(740203, "BloodPoolMax"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }))
    );
    assert_eq!(
        critical_field.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(542210, "InMagicCircleId"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }))
    );
    assert_eq!(bloodtithe.branches[0].conditions.len(), 2);
    assert_eq!(critical_field.branches[0].conditions.len(), 2);
}

#[test]
fn parsed_but_unregistered_conditions_still_fail() {
    let condition = ParsedCondition {
        opcode: 999_999,
        type_name: "LifeLess".into(),
        kind: ParsedConditionKind::HpPermille {
            compare: crate::engine::skill::condition::ConditionCompare::LessThan,
            threshold: 500,
        },
        raw_args: vec!["500".into()],
    };

    assert!(matches!(
        ConditionRoute::compile(&[condition], Default::default()),
        Err(RouteError::UnregisteredExactKey {
            opcode: 999_999,
            ..
        })
    ));
}

#[test]
fn exact_active_skill_aliases_keep_their_phases() {
    init_config();

    for (raw, opcode, phase) in [
        ("662208#30630121,30630122", 662208, SkillPhase::AfterDamage),
        ("34210#9", 34210, SkillPhase::HitPassives),
    ] {
        let route = ConditionRoute::compile(
            &parse_conditions(config::configs::get(), raw),
            Default::default(),
        )
        .unwrap();
        assert_eq!(
            route.branches[0].driver,
            Some(ConditionDriver::Trigger(ConditionTrigger {
                key: crate::engine::skill::rule::DefinitionKey::new(
                    opcode,
                    if opcode == 662208 {
                        "ActiveUseSkillId"
                    } else {
                        "UseSkillEffectTag"
                    },
                ),
                event: EventKind::SkillAction,
                phase: Some(phase),
            }))
        );
    }
}

#[test]
fn repeated_cast_keeps_both_exact_after_hit_gates() {
    init_config();
    let route = ConditionRoute::compile(
        &parse_conditions(config::configs::get(), "552402#250&620402#2,3"),
        Default::default(),
    )
    .unwrap();

    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: crate::engine::skill::rule::DefinitionKey::new(552402, "Random"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }))
    );
    assert_eq!(route.branches[0].conditions.len(), 2);
}

#[test]
fn is_effect_entity_subscribes_to_ally_action_when_standalone_and_keeps_compound_driver() {
    init_config();
    let db = config::configs::get();

    let standalone =
        ConditionRoute::compile(&parse_conditions(db, "737212!"), Default::default()).unwrap();
    assert_eq!(standalone.branches[0].driver, None);
    let subscriptions = standalone.branches[0].subscriptions();
    assert_eq!(subscriptions.len(), 1);
    assert_eq!(
        subscriptions[0].key,
        DefinitionKey::new(737212, "IsEffectEntity")
    );
    assert_eq!(subscriptions[0].event, EventKind::AllyAction);
    assert_eq!(subscriptions[0].phase, None);

    let compound =
        ConditionRoute::compile(&parse_conditions(db, "25212&737212"), Default::default()).unwrap();
    assert_eq!(
        compound.branches[0].driver_key(),
        Some(DefinitionKey::new(25212, "UseExSkill"))
    );
    let compound_subscriptions = compound.branches[0].subscriptions();
    assert_eq!(compound_subscriptions.len(), 1);
    assert_eq!(compound_subscriptions[0].event, EventKind::AllyAction);
}

#[test]
fn post_hit_has_buff_predicate_subscribes_after_hit_and_keeps_explicit_compound_driver() {
    init_config();
    let db = config::configs::get();

    for raw in ["19210#31550009", "19210#31550001!&19210#31550002!"] {
        let route =
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()).unwrap();
        assert_eq!(route.branches[0].driver, None);
        let subscriptions = route.branches[0].subscriptions();
        assert_eq!(subscriptions.len(), 1, "{raw}");
        assert_eq!(
            subscriptions[0].key,
            DefinitionKey::new(19210, "HasBuffId"),
            "{raw}"
        );
        assert_eq!(subscriptions[0].event, EventKind::SkillAction, "{raw}");
        assert_eq!(subscriptions[0].phase, Some(SkillPhase::AfterHit), "{raw}");
    }

    let compound = ConditionRoute::compile(
        &parse_conditions(db, "25210&19210#8334"),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        compound.branches[0].driver_key(),
        Some(DefinitionKey::new(25210, "UseExSkill"))
    );
    let subscriptions = compound.branches[0].subscriptions();
    assert_eq!(subscriptions.len(), 1);
    assert_eq!(subscriptions[0].event, EventKind::SkillAction);
    assert_eq!(subscriptions[0].phase, Some(SkillPhase::AfterHit));
}

#[test]
fn additional_damage_buff_predicates_subscribe_in_additional_damage() {
    init_config();
    let db = config::configs::get();

    for (raw, opcode, type_name) in [
        ("192081#306601611", 192081, "HasBuffId"),
        ("572081#306601611", 572081, "NoBuffId"),
    ] {
        let route =
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()).unwrap();
        assert_eq!(route.branches[0].driver, None);
        let subscriptions = route.branches[0].subscriptions();
        assert_eq!(subscriptions.len(), 1, "{raw}");
        assert_eq!(
            subscriptions[0].key,
            DefinitionKey::new(opcode, type_name),
            "{raw}"
        );
        assert_eq!(subscriptions[0].event, EventKind::SkillAction, "{raw}");
        assert_eq!(
            subscriptions[0].phase,
            Some(SkillPhase::AdditionalDamage),
            "{raw}"
        );
    }
}

#[test]
fn type_id_buff_count_predicate_requires_entity_died_driver() {
    init_config();
    let db = config::configs::get();

    let route = ConditionRoute::compile(
        &parse_conditions(db, "17&535#105300115#25"),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: DefinitionKey::new(17, "TeammateDead"),
            event: EventKind::EntityDied,
            phase: None,
        }))
    );

    for raw in ["535#110120104#3", "49#110080101&535#110080102#1"] {
        assert_eq!(
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()),
            Err(RouteError::MissingConditionDriver {
                condition: DefinitionKey::new(535, "TypeIdBuffCountMoreThan"),
                event: EventKind::EntityDied,
            }),
            "{raw}"
        );
    }

    assert!(matches!(
        ConditionRoute::compile(
            &parse_conditions(db, "17&535#105300115#0"),
            Default::default(),
        ),
        Err(RouteError::MalformedConditionArguments { condition, .. })
            if condition == DefinitionKey::new(535, "TypeIdBuffCountMoreThan")
    ));
}

#[test]
fn consume_buff_into_charge_and_rewards_routes_before_attack_buff_gate_to_source_opening() {
    init_config();
    let db = config::configs::get();
    let conditions = parse_conditions(db, "19201#31460001");

    let route = ConditionRoute::compile_for_behavior(
        &conditions,
        &crate::engine::skill::behavior::classify::BehaviorSpec::new(60305, "ConsumeBuffMeiLeiEr"),
    )
    .unwrap();
    assert_eq!(
        route.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: DefinitionKey::new(19201, "HasBuffId"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::SourceOpening),
        }))
    );

    let default_route = ConditionRoute::compile(&conditions, Default::default()).unwrap();
    assert_eq!(default_route.branches[0].driver, None);
}
