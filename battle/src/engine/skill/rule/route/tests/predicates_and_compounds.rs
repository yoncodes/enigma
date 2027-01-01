use super::*;
use crate::engine::skill::condition::parse_conditions;
use crate::test_support::init_config;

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
fn round_interval_owns_timing_when_qualified_by_round_start_buff_id() {
    init_config();
    let db = config::configs::get();
    let row = db.skill_effect.get(7253534).unwrap();
    let expected = Some(ConditionDriver::Setup(ConditionSetup {
        key: DefinitionKey::new(45102, "HeroRoundInterval"),
        stage: SetupStage::RoundTransitionStart,
        priority: 0,
    }));
    for raw in [&row.condition1, &row.condition2] {
        let route =
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()).unwrap();
        assert_eq!(route.branches[0].driver, expected);
        assert_eq!(route.branches[0].conditions.len(), 2);
    }

    let standalone =
        ConditionRoute::compile(&parse_conditions(db, "19102#7253534"), Default::default())
            .unwrap();
    assert_eq!(
        standalone.branches[0].driver,
        Some(ConditionDriver::Setup(ConditionSetup {
            key: DefinitionKey::new(19102, "HasBuffId"),
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        }))
    );
}

#[test]
fn per_buff_type_count_85209_drives_hit_passives_standalone_and_qualifies_22209() {
    init_config();
    let db = config::configs::get();

    let standalone_row = db.skill_effect.get(72540408).unwrap();
    let standalone = ConditionRoute::compile(
        &parse_conditions(db, &standalone_row.condition1),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        standalone.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: DefinitionKey::new(85209, "PerBuffTypeCountGroupByTypeId"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::HitPassives),
        }))
    );
    let definition =
        crate::engine::skill::condition::registry::find_key(85209, "PerBuffTypeCountGroupByTypeId")
            .unwrap();
    assert_eq!(
        definition.skill_action_observer,
        crate::engine::skill::condition::registry::SkillActionObserver::OpposingTarget
    );
    assert_eq!(
        definition.publication,
        crate::engine::event::subscription::PublicationPhase::BeforePublish
    );

    let compound_row = db.skill_effect.get(3121005).unwrap();
    let compound = ConditionRoute::compile(
        &parse_conditions(db, &compound_row.condition1),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        compound.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: DefinitionKey::new(22209, "BeAttacked"),
            event: EventKind::TargetAttacked,
            phase: None,
        }))
    );
    assert_eq!(compound.branches[0].conditions.len(), 2);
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
fn incoming_buff_id_condition_routes_add_buff_on_incoming_attack_and_qualifies_be_attacked() {
    init_config();

    let db = config::configs::get();
    let morgan = db.skill_effect.get(119401141).unwrap();
    let grant = BehaviorSpec::new(1, "AddBuff");
    let modifier = BehaviorSpec::new(10004, "AttrFix");
    let morgan_route =
        ConditionRoute::compile_for_behavior(&parse_conditions(db, &morgan.condition1), &grant)
            .unwrap();
    assert_eq!(
        morgan_route.branches[0].subscriptions(),
        [ConditionTrigger {
            key: DefinitionKey::new(19204, "HasBuffId"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }]
    );
    let definition =
        crate::engine::skill::condition::registry::find_key(19204, "HasBuffId").unwrap();
    assert_eq!(
        definition.skill_action_observer,
        crate::engine::skill::condition::registry::SkillActionObserver::AttackTarget
    );
    assert!(definition.dependencies.is_empty());

    let shield_guard = db.skill_effect.get(106320201).unwrap();
    let modifier_route = ConditionRoute::compile_for_behavior(
        &parse_conditions(db, &shield_guard.condition2),
        &modifier,
    )
    .unwrap();
    assert!(modifier_route.branches[0].subscriptions().is_empty());

    let compound_grant = ConditionRoute::compile_for_behavior(
        &parse_conditions(db, &shield_guard.condition3),
        &grant,
    )
    .unwrap();
    assert_eq!(
        compound_grant.branches[0].subscriptions(),
        [ConditionTrigger {
            key: DefinitionKey::new(22204, "BeAttacked"),
            event: EventKind::TargetAttacked,
            phase: None,
        }]
    );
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

#[test]
fn blood_pool_value_triggers_after_hit_standalone_and_qualifies_use_ex_skill() {
    init_config();
    let db = config::configs::get();

    let standalone = ConditionRoute::compile(
        &parse_conditions(db, "726210#300000#599999#1"),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        standalone.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: DefinitionKey::new(726210, "BloodPoolValue"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }))
    );

    let compound = ConditionRoute::compile(
        &parse_conditions(db, "25210&726210#120000#1000000#1"),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        compound.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: DefinitionKey::new(25210, "UseExSkill"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }))
    );
}

#[test]
fn blood_pool_value_after_damage_keeps_the_authored_pool_bounds_and_attack_driver() {
    use crate::engine::skill::{
        condition::conditions_match,
        target::{TargetContext, TargetPool},
    };
    let db = crate::test_support::game_data();
    for (id, min, max, blood) in [
        (6270005, 1, 9999, true),
        (106320101, 60000, 1000000, false),
        (116370112, 100000, 1000000, false),
        (116370122, 400000, 1000000, false),
        (116370212, 20, 200, false),
        (116370222, 50, 200, false),
    ] {
        let raw = &db.skill_effect.get(id).unwrap().condition1;
        let conditions = parse_conditions(db, raw);
        if id == 106320101 {
            let route = ConditionRoute::compile(
                &conditions,
                RouteOptions {
                    behavior: Some(DefinitionKey::new(60107, "ProgressChange")),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(
                route.branches[0].driver,
                Some(ConditionDriver::Trigger(ConditionTrigger {
                    key: DefinitionKey::new(501208, "UseHurtSkill"),
                    event: EventKind::SkillAction,
                    phase: Some(SkillPhase::AfterDamage)
                })),
                "effect {id}"
            );
        } else {
            assert!(matches!(
                ConditionRoute::compile(&conditions, Default::default()),
                Err(RouteError::UnsupportedConditionBehavior { .. })
            ));
        }
        let gate = conditions.iter().find(|c| c.opcode == 726208).unwrap();
        for value in [min - 1, min, max, max + 1] {
            let context = TargetContext {
                blood_pool_value: if blood { value } else { min },
                heat_scale_raw_value: if blood { min } else { value },
                ..Default::default()
            };
            assert_eq!(
                conditions_match(
                    std::slice::from_ref(gate),
                    10,
                    &[10],
                    None,
                    &TargetPool::default(),
                    context
                ),
                (min..=max).contains(&value),
                "effect {id}, value {value}"
            );
        }
    }
}
