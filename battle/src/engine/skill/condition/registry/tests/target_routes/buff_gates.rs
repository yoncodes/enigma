use super::*;

#[test]
fn round_start_buff_gates_keep_their_exact_registered_keys() {
    for (opcode, priority) in [(19100, 100), (19101, 101), (19102, 102)] {
        assert_eq!(
            find_key(opcode, "HasBuffId").map(|definition| definition.role),
            Some(ConditionRole::Setup {
                stage: SetupStage::RoundStartCondition,
                priority,
            })
        );
        assert_eq!(
            find_key(opcode, "HasBuffId").map(|definition| definition.dependencies),
            Some(&[][..])
        );
        assert_eq!(
            parse(opcode, "HasBuffId", &["109360006".into()]),
            Some(ParsedConditionKind::BuffId {
                mode: BuffConditionMode::Present,
                buff_ids: vec![109360006],
            })
        );
        assert!(
            find_key(opcode, "HasBuffId")
                .unwrap()
                .filters_behavior_targets
        );
    }
}

#[test]
fn round_start_card_buff_gate_routes_to_card_setup() {
    let definition = find_key(19106, "HasBuffId").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::CardSetup,
            priority: 0,
        }
    );
    assert!(definition.dependencies.is_empty());
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        parse(19106, "HasBuffId", &["30870131".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![30870131],
        })
    );
    assert!(parse(19106, "HasBuffId", &[]).is_none());
    assert!(find_key(19106, "NoBuffId").is_none());
}

#[test]
fn mirror_rule_buff_gates_keep_their_exact_phases() {
    crate::test_support::init_config();
    assert_eq!(
        parse(57100, "NoBuffId", &["11790011".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![11790011],
        })
    );
    assert_eq!(
        find_key(57100, "NoBuffId").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: -1,
        })
    );
    // Paired with the round interval condition, the interval stays the driver.
    let paired = crate::engine::skill::rule::route::ConditionRoute::compile(
        &crate::engine::skill::condition::parse_conditions(
            config::configs::get(),
            "45100#2#1&57100#11790011",
        ),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        paired.branches[0].driver_key(),
        Some(crate::engine::skill::rule::DefinitionKey::new(
            45100,
            "HeroRoundInterval"
        ))
    );
    // Alone, it schedules its slot at round start, including for side-owned skills.
    let alone = crate::engine::skill::rule::route::ConditionRoute::compile(
        &crate::engine::skill::condition::parse_conditions(
            config::configs::get(),
            "57100#108300000",
        ),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        alone.branches[0].driver_key(),
        Some(crate::engine::skill::rule::DefinitionKey::new(
            57100, "NoBuffId"
        ))
    );

    assert_eq!(
        find_key(19209, "HasBuffId").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        find_key(19209, "HasBuffId").map(|definition| definition.dependencies),
        Some(&[EventKind::TargetAttacked][..])
    );

    for (opcode, type_name, mode) in [
        (19213, "HasBuffId", BuffConditionMode::Present),
        (57213, "NoBuffId", BuffConditionMode::Absent),
    ] {
        assert_eq!(
            parse(opcode, type_name, &["11790012".into()]),
            Some(ParsedConditionKind::BuffId {
                mode,
                buff_ids: vec![11790012],
            })
        );
        assert_eq!(
            find_key(opcode, type_name).map(|definition| definition.role),
            Some(ConditionRole::Trigger {
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::HitPassives),
            })
        );
    }
}

#[test]
fn single_absent_buff_gate_keeps_its_round_start_lane() {
    assert_eq!(
        parse(57102, "NoBuffId", &["7254037".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![7254037],
        })
    );
    for args in [
        vec![],
        vec!["0".into()],
        vec!["7254037,7254038".into()],
        vec!["7254037".into(), "7254038".into()],
    ] {
        assert_eq!(parse(57102, "NoBuffId", &args), None);
    }
    let definition = find_key(57102, "NoBuffId").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        }
    );
    assert!(definition.filters_behavior_targets);
    assert!(definition.dependencies.is_empty());
}

#[test]
fn absent_buff_lists_keep_their_round_end_lane() {
    for (args, buff_ids) in [
        (vec!["8085".into()], vec![8085]),
        (
            vec!["8085".into(), "8407".into(), "8410".into()],
            vec![8085, 8407, 8410],
        ),
        (vec!["4150007,4150015".into()], vec![4150007, 4150015]),
    ] {
        assert_eq!(
            parse(57302, "NoBuffId", &args),
            Some(ParsedConditionKind::BuffId {
                mode: BuffConditionMode::Absent,
                buff_ids,
            })
        );
    }
    for args in [
        vec![],
        vec!["0".into()],
        vec!["-1".into()],
        vec!["8085,bad".into()],
    ] {
        assert_eq!(parse(57302, "NoBuffId", &args), None);
    }
    let definition = find_key(57302, "NoBuffId").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        }
    );
    assert!(definition.filters_behavior_targets);
}

#[test]
fn nested_no_action_teammate_death_keeps_its_exact_event_key() {
    assert_eq!(
        parse(17012, "TeammateDead", &[]),
        Some(ParsedConditionKind::TeammateDead)
    );
    assert_eq!(
        find_key(17012, "TeammateDead").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::EntityDied,
            phase: None,
        })
    );
    assert!(find_key(17013, "TeammateDead").is_none());
}

#[test]
fn hp_less_round_start_keys_keep_their_distinct_lanes() {
    use crate::engine::skill::{
        condition::parse_conditions,
        rule::{
            DefinitionKey,
            route::{ConditionRoute, RouteError},
        },
    };

    for opcode in [1101, 1102] {
        for threshold in [100, 200, 250, 500, 750, 800] {
            assert_eq!(
                parse(opcode, "LifeLess", &[threshold.to_string()]),
                Some(ParsedConditionKind::HpPermille {
                    compare: ConditionCompare::LessThan,
                    threshold,
                })
            );
        }
        for args in [
            vec![],
            vec!["0".into()],
            vec!["1000".into()],
            vec!["500".into(), "extra".into()],
        ] {
            assert_eq!(parse(opcode, "LifeLess", &args), None);
        }
    }
    assert_eq!(
        find_key(1101, "LifeLess").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        })
    );
    let round_start_102 = find_key(1102, "LifeLess").unwrap();
    assert_eq!(
        round_start_102.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        }
    );
    assert!(round_start_102.strict_arguments);
    crate::test_support::init_config();
    let db = config::configs::get();
    for (raw, args) in [
        ("1102", vec![]),
        ("1102#0", vec!["0"]),
        ("1102#1000", vec!["1000"]),
        ("1102#200#", vec!["200", ""]),
        ("1102#200#1", vec!["200", "1"]),
    ] {
        assert_eq!(
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()),
            Err(RouteError::MalformedConditionArguments {
                condition: DefinitionKey::new(1102, "LifeLess"),
                args: args.into_iter().map(str::to_owned).collect(),
            }),
            "{raw}"
        );
    }
    assert_eq!(
        find_key(1103, "LifeLess").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        })
    );
    assert_eq!(
        find_key(1104, "LifeLess").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartLate,
            priority: 0,
        })
    );
}

#[test]
fn per_buff_id_skill_condition_selects_entry_counting() {
    assert_eq!(
        parse(
            59203,
            "PerBuffId",
            &["109320110".into(), "109320111".into()],
        ),
        Some(ParsedConditionKind::PerBuffEntry(vec![
            109320110, 109320111
        ]))
    );
    assert_eq!(
        find_key(59203, "PerBuffId").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert!(find_key(59203, "PerBuffIdCount").is_none());

    assert_eq!(
        find_key(59302, "PerBuffId").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        })
    );
    assert!(find_key(59302, "PerBuffIdCount").is_none());
}

#[test]
fn round_end_per_buff_id_count_keeps_one_repeat_per_layer() {
    assert_eq!(
        parse(61302, "PerBuffIdCount", &["116340011".into()]),
        Some(ParsedConditionKind::BuffIdCount {
            buff_ids: vec![116340011],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    assert_eq!(
        find_key(61302, "PerBuffIdCount").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        })
    );
    assert_eq!(
        parse(61302, "PerBuffIdCount", &["116340011".into(), "2".into()]),
        None
    );

    assert_eq!(
        parse(61304, "PerBuffIdCount", &["4150001".into()]),
        Some(ParsedConditionKind::BuffIdCount {
            buff_ids: vec![4150001],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    assert_eq!(
        find_key(61304, "PerBuffIdCount").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        })
    );
    assert_eq!(parse(61304, "PerBuffIdCount", &[]), None);
    assert_eq!(
        parse(61304, "PerBuffIdCount", &["4150001".into(), "2".into()]),
        None
    );
}

#[test]
fn small_round_end_buff_and_status_gates_keep_separate_exact_keys() {
    assert_eq!(
        parse(19301, "HasBuffId", &["118353052".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![118353052],
        })
    );
    assert_eq!(
        parse(56301, "NoBuff", &["4".into()]),
        Some(ParsedConditionKind::BuffStatusCount {
            status_ids: vec![4],
            compare: ConditionCompare::Equal,
            threshold: 0,
        })
    );
    for (opcode, type_name) in [(19301, "HasBuffId"), (56301, "NoBuff")] {
        assert_eq!(
            find_key(opcode, type_name).map(|definition| definition.role),
            Some(ConditionRole::Trigger {
                event: EventKind::SmallRoundEnd,
                phase: None,
            })
        );
    }
    assert_eq!(
        find_key(19301, "HasBuffId").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
}

#[test]
fn after_settlement_buff_id_gate_keeps_its_exact_key() {
    assert_eq!(
        parse(19304, "HasBuffId", &["11410032".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![11410032],
        })
    );
    assert_eq!(
        find_key(19304, "HasBuffId").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        })
    );
}

#[test]
fn conduit_round_end_buff_id_gate_keeps_its_exact_key() {
    assert_eq!(
        parse(19307, "HasBuffId", &["8011".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![8011],
        })
    );
    assert_eq!(
        find_key(19307, "HasBuffId").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSideFinalExpiry,
            phase: None,
        })
    );
}

#[test]
fn entity_settlement_buff_id_gate_keeps_owner_scope_and_exact_key() {
    assert_eq!(
        parse(19303, "HasBuffId", &["31460001".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![31460001],
        })
    );
    let definition = find_key(19303, "HasBuffId").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndEntitySettlement,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    assert!(definition.filters_behavior_targets);
}

#[test]
fn round_end_buff_id_gate_frames_on_its_owner() {
    let definition = find_key(19302, "HasBuffId").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    assert!(definition.filters_behavior_targets);
}

#[test]
fn accumulated_owner_buff_count_keeps_owner_scope_and_exact_key() {
    assert_eq!(
        parse(
            581,
            "AccAddBuffCountByBuffId",
            &["118353092".into(), "40".into()],
        ),
        Some(ParsedConditionKind::AccBuffAddedCount {
            buff_ids: vec![118353092],
            threshold: 40,
            scope: BuffAddedScope::Owner,
        })
    );
    let definition = find_key(581, "AccAddBuffCountByBuffId").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(
        definition.dependencies,
        &[EventKind::BuffAdded, EventKind::BuffChanged]
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
}

#[test]
fn accumulated_owner_buff_type_count_keeps_its_exact_key() {
    assert_eq!(
        parse(
            730212,
            "AccAddBuffCountByBuffTypeIdAllEffect",
            &["31400004".into(), "8".into()],
        ),
        Some(ParsedConditionKind::AccBuffTypeAddedCount {
            type_ids: vec![31400004],
            threshold: 8,
        })
    );
    let definition = find_key(730212, "AccAddBuffCountByBuffTypeIdAllEffect").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(
        definition.dependencies,
        &[EventKind::BuffAdded, EventKind::BuffChanged]
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
}

#[test]
fn final_settlement_buff_threshold_is_boolean_and_exact() {
    assert_eq!(
        parse(
            581307,
            "AccAddBuffCountByBuffId",
            &["118353082".into(), "5".into()],
        ),
        Some(ParsedConditionKind::BuffIdThreshold {
            buff_ids: vec![118353082],
            threshold: 5,
        })
    );
    assert_eq!(
        find_key(581307, "AccAddBuffCountByBuffId").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEndFinalSettlement,
            phase: None,
        })
    );
}
