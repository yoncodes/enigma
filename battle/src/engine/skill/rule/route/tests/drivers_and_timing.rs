use super::*;
use crate::engine::skill::condition::parse_conditions;
use crate::test_support::init_config;

#[test]
fn periodic_gates_keep_both_conditions_and_use_the_interval_in_either_order() {
    let db = crate::test_support::game_data();
    for (interval, gate, opcode) in [
        ("45100#2#2", "19100#7160019", 45100),
        ("45102#3#3", "73102#0", 45102),
        ("45102#3#3", "19102#8134", 45102),
        ("45104#2#2", "19104#4004", 45104),
    ] {
        for raw in [format!("{interval}&{gate}"), format!("{gate}&{interval}")] {
            let route =
                ConditionRoute::compile(&parse_conditions(db, &raw), Default::default()).unwrap();
            assert_eq!(
                route.branches[0].driver_key(),
                Some(DefinitionKey::new(opcode, "HeroRoundInterval")),
                "{raw}"
            );
            assert_eq!(route.branches[0].conditions.len(), 2);
        }
    }
    let unrelated = parse_conditions(db, "45102#2#2&19100#7160019");
    assert!(matches!(
        ConditionRoute::compile(&unrelated, Default::default()),
        Err(RouteError::ConflictingConditionDrivers { .. })
    ));
}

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
    for (skill, slot_condition, opcode, name, phase) in [
        (3120004, 1, 2210, "LifeMore", SkillPhase::AfterDamage),
        (3120002, 1, 1210, "LifeLess", SkillPhase::AfterDamage),
        (3120003, 1, 1210, "LifeLess", SkillPhase::AfterDamage),
        (1221001, 1, 25210, "UseExSkill", SkillPhase::AfterHit),
        (9291013, 1, 25210, "UseExSkill", SkillPhase::AfterHit),
        (9291013, 2, 25210, "UseExSkill", SkillPhase::AfterHit),
    ] {
        let row = db.skill_effect.get(skill).unwrap();
        let raw = if slot_condition == 1 {
            &row.condition1
        } else {
            &row.condition2
        };
        let route =
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()).unwrap();
        assert_eq!(
            route.branches[0].subscriptions(),
            vec![ConditionTrigger {
                key: DefinitionKey::new(opcode, name),
                event: EventKind::SkillAction,
                phase: Some(phase),
            }]
        );
    }

    for (raw, args) in [
        ("1210", vec![]),
        ("1210#0", vec!["0"]),
        ("1210#1000", vec!["1000"]),
        ("1210#300#", vec!["300", ""]),
        ("1210#300#1", vec!["300", "1"]),
    ] {
        assert_eq!(
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()),
            Err(RouteError::MalformedConditionArguments {
                condition: DefinitionKey::new(1210, "LifeLess"),
                args: args.into_iter().map(str::to_owned).collect(),
            }),
            "{raw}"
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
