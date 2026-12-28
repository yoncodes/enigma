use super::*;

#[test]
fn hit_damage_percent_keeps_its_exact_attacked_skill_route_and_grammar() {
    assert_eq!(
        parse(41, "DamagePercentMoreThan", &["300".into()]),
        Some(ParsedConditionKind::HitDamagePercentMoreThan {
            threshold_permille: 300,
        })
    );
    let definition = find_key(41, "DamagePercentMoreThan").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::TargetAttacked,
            phase: None,
        }
    );
    assert_eq!(
        definition.reaction_timing,
        ReactionTimingPolicy::Fixed(ReactionTiming::AttackedSkills)
    );
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["x".into()],
        vec!["300".into(), "1".into()],
    ] {
        assert_eq!(parse(41, "DamagePercentMoreThan", &invalid), None);
    }
    assert!(find_key(41, "DamagePercentLessThan").is_none());
}

#[test]
fn attacked_afflatus_conditions_keep_their_exact_event_route() {
    for (opcode, type_name) in [(33209, "HurtRestraint"), (47209, "HurtNotRestraint")] {
        let definition = find_key(opcode, type_name).unwrap();
        assert_eq!(definition.role, ConditionRole::Predicate);
        assert_eq!(definition.dependencies, &[EventKind::TargetAttacked]);
        assert_eq!(definition.attack_modifier_side, None);
        assert_eq!(
            definition.reaction_timing,
            ReactionTimingPolicy::Fixed(ReactionTiming::AttackedSkills)
        );
    }

    assert!(find_key(33209, "HurtNotRestraint").is_none());
    assert!(find_key(47209, "HurtRestraint").is_none());
}

#[test]
fn restrained_ultimate_conditions_keep_their_exact_action_roles() {
    let ultimate = find_key(25204, "UseExSkill").unwrap();
    assert_eq!(
        ultimate.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert_eq!(
        ultimate.skill_action_observer,
        SkillActionObserver::AttackTarget
    );

    let restrained = find_key(33204, "HurtRestraint").unwrap();
    assert_eq!(
        restrained.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert_eq!(
        restrained.skill_action_observer,
        SkillActionObserver::AttackTarget
    );
}

#[test]
fn received_hit_afflatus_conditions_keep_their_exact_event_lane() {
    for (opcode, type_name) in [(33209, "HurtRestraint"), (47209, "HurtNotRestraint")] {
        let definition = find_key(opcode, type_name).unwrap();
        assert_eq!(definition.role, ConditionRole::Predicate);
        assert_eq!(definition.dependencies, &[EventKind::TargetAttacked]);
        assert_eq!(definition.attack_modifier_side, None);
    }
}

#[test]
fn bound_pair_threshold_keeps_its_per_entity_predicate() {
    assert_eq!(
        parse(
            535212,
            "TypeIdBuffCountMoreThan",
            &["31000303".into(), "8".into()],
        ),
        Some(ParsedConditionKind::AnyTargetBuffTypeCount {
            type_ids: vec![31000303],
            threshold: 8,
        })
    );
    assert_eq!(
        find_key(535212, "TypeIdBuffCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        })
    );
    assert!(find_key(535212, "HasTypeIdBuffMoreThan").is_none());
}

#[test]
fn distinct_status_type_count_keeps_its_exact_predicate_route() {
    let definition = find_key(85203, "PerBuffTypeCountGroupByTypeId").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(
        (definition.parse)(
            85203,
            "PerBuffTypeCountGroupByTypeId",
            &["1,3,5".into(), "14".into()],
        ),
        Some(ParsedConditionKind::PerTeamBuffStatusTypeCount {
            status_ids: vec![1, 3, 5, 14],
            divisor: 1,
            max_count: i32::MAX,
        })
    );
    assert!(find_key(85203, "PerBuffTypeCountGroupByTypeIdLimit").is_none());
}

#[test]
fn incoming_distinct_status_type_count_keeps_its_exact_modifier_route() {
    let definition = find_key(85204, "PerBuffTypeCountGroupByTypeId").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(
        definition.attack_modifier_side,
        Some(AttackModifierSide::IncomingTarget)
    );
    assert_eq!(
        definition.required_behaviors,
        &[crate::engine::skill::behavior::registry::ATTR_FIX_KEY]
    );
    assert_eq!(
        (definition.parse)(85204, "PerBuffTypeCountGroupByTypeId", &["1,3,5".into()]),
        Some(ParsedConditionKind::PerTeamBuffStatusTypeCount {
            status_ids: vec![1, 3, 5],
            divisor: 1,
            max_count: i32::MAX,
        })
    );
    assert!(find_key(85204, "PerBuffTypeCountGroupByTypeIdLimit").is_none());
}

#[test]
fn distinct_status_type_count_with_limit_keeps_its_exact_predicate_route() {
    let definition = find_key(503203, "PerBuffTypeCountGroupByTypeIdLimit").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(
        (definition.parse)(
            503203,
            "PerBuffTypeCountGroupByTypeIdLimit",
            &["4".into(), "2,4,6".into()],
        ),
        Some(ParsedConditionKind::PerTeamBuffStatusTypeCount {
            status_ids: vec![2, 4, 6],
            divisor: 1,
            max_count: 4,
        })
    );
    assert_eq!(
        (definition.parse)(
            503203,
            "PerBuffTypeCountGroupByTypeIdLimit",
            &["0".into(), "2,4,6".into()],
        ),
        None
    );
    assert_eq!(
        (definition.parse)(503203, "PerBuffTypeCountGroupByTypeIdLimit", &["4".into()]),
        None
    );
    assert!(find_key(503203, "PerBuffTypeCountGroupByTypeId").is_none());
}

#[test]
fn status_type_count_with_limit_keeps_its_exact_predicate_route() {
    let definition = find_key(705203, "PerBuffTypeCountWithLimit").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(
        (definition.parse)(
            705203,
            "PerBuffTypeCountWithLimit",
            &["6".into(), "1".into(), "5".into()],
        ),
        Some(ParsedConditionKind::PerTeamBuffStatusTypeCount {
            status_ids: vec![6],
            divisor: 1,
            max_count: 5,
        })
    );
    assert_eq!(
        (definition.parse)(
            705203,
            "PerBuffTypeCountWithLimit",
            &["6".into(), "5".into(), "1".into()],
        ),
        Some(ParsedConditionKind::PerTeamBuffStatusTypeCount {
            status_ids: vec![6],
            divisor: 5,
            max_count: 1,
        })
    );
    assert_eq!(
        (definition.parse)(
            705203,
            "PerBuffTypeCountWithLimit",
            &["6".into(), "0".into(), "5".into()],
        ),
        None
    );
    assert_eq!(
        (definition.parse)(
            705203,
            "PerBuffTypeCountWithLimit",
            &["6".into(), "1".into()],
        ),
        None
    );
    assert!(find_key(705203, "PerBuffTypeCountGroupByTypeId").is_none());
}

#[test]
fn status_layer_count_with_limit_keeps_its_exact_predicate_route() {
    let definition = find_key(706203, "PerBuffLayerCountWithLimit").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(
        (definition.parse)(
            706203,
            "PerBuffLayerCountWithLimit",
            &["6".into(), "1".into(), "10".into()],
        ),
        Some(ParsedConditionKind::PerBuffStatusLayerCount {
            status_ids: vec![6],
            divisor: 1,
            max_count: 10,
        })
    );
    assert_eq!(
        (definition.parse)(
            706203,
            "PerBuffLayerCountWithLimit",
            &["6".into(), "0".into(), "10".into()],
        ),
        None
    );
    assert_eq!(
        (definition.parse)(
            706203,
            "PerBuffLayerCountWithLimit",
            &["6".into(), "1".into()],
        ),
        None
    );
    assert!(find_key(706203, "PerBuffTypeCountWithLimit").is_none());
}

#[test]
fn have_trigger_buff_keeps_its_exact_round_start_and_prepared_routes() {
    let round_start = find_key(704100, "HaveTriggerBuff").unwrap();
    assert_eq!(
        round_start.role,
        ConditionRole::Setup {
            stage: crate::engine::skill::rule::SetupStage::RoundStartCondition,
            priority: 100,
        }
    );
    assert_eq!(
        (round_start.parse)(704100, "HaveTriggerBuff", &["31110141".into()]),
        Some(ParsedConditionKind::HaveTriggerBuff(31110141))
    );
    assert_eq!(
        (round_start.parse)(704100, "HaveTriggerBuff", &["0".into()]),
        None
    );
    assert_eq!((round_start.parse)(704100, "HaveTriggerBuff", &[]), None);

    let prepared = find_key(7042032, "HaveTriggerBuff").unwrap();
    assert_eq!(
        prepared.role,
        ConditionRole::Trigger {
            event: EventKind::SkillEffectsPrepared,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert_eq!(
        (prepared.parse)(7042032, "HaveTriggerBuff", &["31110141".into()]),
        Some(ParsedConditionKind::HaveTriggerBuff(31110141))
    );
    assert!(find_key(704100, "HasBuffId").is_none());
    assert!(find_key(7042032, "HasBuffId").is_none());
}

#[test]
fn after_hit_per_buff_id_count_61402_keeps_its_exact_route() {
    let definition = find_key(61402, "PerBuffIdCount").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert_eq!(
        (definition.parse)(61402, "PerBuffIdCount", &["31110201".into()]),
        Some(ParsedConditionKind::BuffIdCount {
            buff_ids: vec![31110201],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    assert_eq!((definition.parse)(61402, "PerBuffIdCount", &[]), None);
    assert_eq!(
        (definition.parse)(61402, "PerBuffIdCount", &["31110201".into(), "2".into()]),
        None
    );
    assert!(find_key(61402, "HasBuffId").is_none());
}

#[test]
fn static_status_predicate_keeps_its_exact_source_side_route() {
    let definition = find_key(18201, "HasBuff").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(definition.attack_modifier_side, None);
    assert_eq!(
        parse(18201, "HasBuff", &["1".into(), "5".into()]),
        Some(ParsedConditionKind::PrimaryStatusPresent(vec![
            crate::engine::manager::buff::BuffStatus::StatsUp,
            crate::engine::manager::buff::BuffStatus::PositiveStatus,
        ]))
    );
    assert!(find_key(18201, "HasBuffId").is_none());
}

#[test]
fn after_damage_status_condition_filters_behavior_targets() {
    let definition = find_key(18208, "HasBuff").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        parse(18208, "HasBuff", &["2".into(), "4".into(), "6".into()]),
        Some(ParsedConditionKind::BuffStatusCount {
            status_ids: vec![2, 4, 6],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
}

#[test]
fn after_damage_status_absence_keeps_every_configured_category() {
    let definition = find_key(56208, "NoBuff").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        parse(56208, "NoBuff", &["2".into(), "4".into(), "6".into()]),
        Some(ParsedConditionKind::PrimaryStatusAbsent(vec![
            crate::engine::manager::buff::BuffStatus::StatsDown,
            crate::engine::manager::buff::BuffStatus::Control,
            crate::engine::manager::buff::BuffStatus::NegativeStatus,
        ]))
    );
    assert_eq!(
        parse(56208, "NoBuff", &["2".into(), "4".into()]),
        Some(ParsedConditionKind::PrimaryStatusAbsent(vec![
            crate::engine::manager::buff::BuffStatus::StatsDown,
            crate::engine::manager::buff::BuffStatus::Control,
        ]))
    );
    assert_eq!(
        parse(56208, "NoBuff", &["7".into()]),
        Some(ParsedConditionKind::PrimaryStatusAbsent(vec![
            crate::engine::manager::buff::BuffStatus::Shield,
        ]))
    );
    assert_eq!(parse(56208, "NoBuff", &["999".into()]), None);
}

#[test]
fn control_status_round_end_gate_fires_at_small_round_end() {
    assert_eq!(
        parse(18301, "HasBuff", &["4".into()]),
        Some(ParsedConditionKind::BuffStatusCount {
            status_ids: vec![4],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    let definition = find_key(18301, "HasBuff").expect("18301 is registered");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: crate::engine::event::kind::EventKind::SmallRoundEnd,
            phase: None,
        }
    );
    assert!(definition.filters_behavior_targets);
}

#[test]
fn missing_buff_incoming_modifier_keeps_exact_identity() {
    assert_eq!(
        parse(57204, "NoBuffId", &["22300341".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![22300341],
        })
    );
    let definition = find_key(57204, "NoBuffId").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        definition.attack_modifier_side,
        Some(AttackModifierSide::IncomingTarget)
    );
}

#[test]
fn active_skill_buff_threshold_is_inclusive() {
    assert_eq!(
        parse(
            535201,
            "TypeIdBuffCountMoreThan",
            &["30830111".into(), "6".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![30830111],
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 6,
        })
    );
    assert_eq!(
        find_key(535201, "TypeIdBuffCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        })
    );
}

#[test]
fn round_end_buff_threshold_routes_to_after_settlement() {
    assert_eq!(
        parse(
            535304,
            "TypeIdBuffCountMoreThan",
            &["116385672".into(), "5".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![116385672],
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 5,
        })
    );

    let definition = find_key(535304, "TypeIdBuffCountMoreThan").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_scope, ReactionFrameScope::Causing);
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    assert!(definition.dependencies.is_empty());
    assert!(find_key(535304, "TypeIdBuffCountLessThan").is_none());
    assert_eq!(
        parse(
            535304,
            "TypeIdBuffCountMoreThan",
            &["116385672".into(), "5".into(), "999".into()]
        ),
        None
    );
}

#[test]
fn active_skill_buff_ceiling_is_inclusive() {
    assert_eq!(
        parse(
            536201,
            "TypeIdBuffCountLessThan",
            &["30830111".into(), "5".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![30830111],
            compare: super::super::super::parse::ConditionCompare::LessThanOrEqual,
            threshold: 5,
        })
    );
    assert_eq!(
        find_key(536201, "TypeIdBuffCountLessThan").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        })
    );
}

#[test]
fn active_skill_enemy_count_includes_special_entities() {
    for opcode in [548201, 548903] {
        assert_eq!(
            parse(opcode, "EnemyNumIncludeSpEqual", &["2".into()]),
            Some(ParsedConditionKind::EntityCount {
                scope: super::super::super::parse::EntityCountScope::AliveEnemiesIncludeSp,
                compare: super::super::super::parse::ConditionCompare::Equal,
                count: 2,
            })
        );
        assert_eq!(
            find_key(opcode, "EnemyNumIncludeSpEqual").map(|definition| definition.role),
            Some(ConditionRole::Trigger {
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::Immediate),
            })
        );
    }
}

#[test]
fn conduit_switch_enemy_counts_run_after_the_skill_hits() {
    for (opcode, type_name, compare) in [
        (
            546210,
            "EnemyNumIncludeSpMoreThan",
            ConditionCompare::GreaterThanOrEqual,
        ),
        (548210, "EnemyNumIncludeSpEqual", ConditionCompare::Equal),
    ] {
        assert_eq!(
            parse(opcode, type_name, &["1".into()]),
            Some(ParsedConditionKind::EntityCount {
                scope: super::super::super::parse::EntityCountScope::AliveEnemiesIncludeSp,
                compare,
                count: 1,
            })
        );
        assert_eq!(
            find_key(opcode, type_name).map(|definition| definition.role),
            Some(ConditionRole::Trigger {
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::AfterHit),
            })
        );
    }
}

#[test]
fn round_end_enemy_count_at_most_routes_to_owner_and_evaluates_assist_boss_counts() {
    crate::test_support::init_config();
    assert_eq!(
        parse(
            547302,
            "EnemyNumIncludeSpLessThan",
            &["1".into(), "2".into()]
        ),
        Some(ParsedConditionKind::EntityCount {
            scope: super::super::super::parse::EntityCountScope::AliveEnemiesIncludeSp,
            compare: ConditionCompare::LessThanOrEqual,
            count: 1,
        })
    );
    let definition = find_key(547302, "EnemyNumIncludeSpLessThan").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    assert!(find_key(547302, "EnemyNumIncludeSpMoreThan").is_none());

    let conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "547302#1#2");
    let make_entity = |uid, hp| sonettobuf::FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        ..Default::default()
    };
    for (defender_hps, expected) in [(&[][..], 1), (&[100][..], 1), (&[100, 100][..], 0)] {
        let fight = sonettobuf::Fight {
            attacker: Some(sonettobuf::FightTeam {
                entitys: vec![make_entity(10, 100)],
                assist_boss: Some(sonettobuf::FightEntityInfo {
                    uid: Some(-1),
                    model_id: Some(3),
                    entity_type: Some(5),
                    current_hp: Some(999_999),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            defender: Some(sonettobuf::FightTeam {
                entitys: defender_hps
                    .iter()
                    .enumerate()
                    .map(|(idx, &hp)| make_entity(-2 - idx as i64, hp))
                    .collect(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
        let managers = crate::engine::manager::BattleManagers::seeded(&fight);
        assert_eq!(
            crate::engine::skill::condition::conditions_fire_count(
                &conditions,
                -1,
                &[-1],
                Some(&managers),
                &pool,
                Default::default(),
            ),
            expected,
            "defender_hps={defender_hps:?}"
        );
    }
}

#[test]
fn after_damage_status_threshold_checks_the_actor() {
    let definition = find_key(42208, "HasTypeBuffMoreThan").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert!(!definition.filters_behavior_targets);
    assert_eq!(
        parse(42208, "HasTypeBuffMoreThan", &["2".into(), "1,5".into()]),
        Some(ParsedConditionKind::BuffStatusCount {
            status_ids: vec![1, 5],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 2,
        })
    );
}

#[test]
fn active_skill_status_thresholds_use_inclusive_bounds() {
    assert_eq!(
        parse(42203, "HasTypeBuffMoreThan", &["6".into(), "1,5".into()]),
        Some(ParsedConditionKind::VisibleStackedStatusTypeCount {
            status_ids: vec![1, 5],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 6,
        })
    );
    assert_eq!(
        parse(43203, "HasTypeBuffLessThan", &["6".into(), "1,5".into()]),
        Some(ParsedConditionKind::VisibleStackedStatusTypeCount {
            status_ids: vec![1, 5],
            compare: crate::engine::skill::condition::ConditionCompare::LessThanOrEqual,
            threshold: 6,
        })
    );
    for (opcode, type_name) in [
        (42203, "HasTypeBuffMoreThan"),
        (43203, "HasTypeBuffLessThan"),
    ] {
        assert_eq!(
            find_key(opcode, type_name).unwrap().behavior_target_source,
            BehaviorTargetSource::Resolved
        );
    }

    assert_eq!(
        find_key(42203, "HasTypeBuffMoreThan").unwrap().role,
        ConditionRole::Trigger {
            event: EventKind::SkillEffectsPrepared,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert_eq!(
        find_key(42203, "HasTypeBuffMoreThan")
            .unwrap()
            .skill_action_trigger,
        SkillActionTriggerPolicy::SkipEnergyCards
    );
    assert_eq!(
        find_key(508212, "CareerCheck")
            .unwrap()
            .skill_action_trigger,
        SkillActionTriggerPolicy::SkipEnergyCards
    );
    assert_eq!(
        find_key(630212, "TeammateInjuryCountNotReset")
            .unwrap()
            .skill_action_trigger,
        SkillActionTriggerPolicy::SkipEnergyCards
    );
    assert_eq!(
        find_key(630212, "TeammateInjuryCountNotReset")
            .unwrap()
            .reaction_frame_target,
        ReactionFrameTarget::CausingFrame
    );
    assert_eq!(
        find_key(42203, "HasTypeBuffMoreThan")
            .unwrap()
            .reaction_frame_target,
        ReactionFrameTarget::CausingFrame
    );
    assert_eq!(
        find_key(43203, "HasTypeBuffLessThan").unwrap().role,
        ConditionRole::Predicate
    );
}

#[test]
fn psychube_status_threshold_keeps_its_pre_attack_lane() {
    for (args, threshold, status_ids) in [
        (vec!["2".into(), "6".into()], 2, vec![6]),
        (vec!["3".into(), "1,5".into()], 3, vec![1, 5]),
    ] {
        assert_eq!(
            parse(42201, "HasTypeBuffMoreThan", &args),
            Some(ParsedConditionKind::VisibleStackedStatusTypeCount {
                status_ids,
                compare: ConditionCompare::GreaterThanOrEqual,
                threshold,
            })
        );
    }
    for args in [
        vec!["0".into(), "6".into()],
        vec!["4".into(), "6".into()],
        vec!["2".into(), "0".into()],
        vec!["2".into(), "6".into(), "extra".into()],
    ] {
        assert_eq!(parse(42201, "HasTypeBuffMoreThan", &args), None);
    }
    let definition = find_key(42201, "HasTypeBuffMoreThan").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillEffectStarted,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert_eq!(
        definition.skill_action_trigger,
        SkillActionTriggerPolicy::AttackOnly
    );
}

#[test]
fn has_buff_id_19_predicate_parses_single_and_multi_id_checks() {
    assert_eq!(
        parse(19, "HasBuffId", &["117371041".into(), "117371042".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![117371041, 117371042],
        })
    );
    assert_eq!(
        parse(19, "HasBuffId", &["117371067".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![117371067],
        })
    );
    let definition = find_key(19, "HasBuffId").expect("19 is registered");
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.filters_behavior_targets);
}

#[test]
fn no_buff_56102_checks_status_category_absence_at_round_start_102() {
    assert_eq!(
        parse(56102, "NoBuff", &["4".into()]),
        Some(ParsedConditionKind::StatusCategoryAbsent(vec![4]))
    );
    assert_eq!(
        parse(56102, "NoBuff", &["6".into()]),
        Some(ParsedConditionKind::StatusCategoryAbsent(vec![6]))
    );
    assert_eq!(
        parse(56102, "NoBuff", &["7".into()]),
        Some(ParsedConditionKind::StatusCategoryAbsent(vec![7]))
    );
    assert_eq!(
        parse(56102, "NoBuff", &["117371041".into()]),
        Some(ParsedConditionKind::StatusCategoryAbsent(vec![117371041]))
    );
    assert_eq!(
        parse(56102, "NoBuff", &["4".into(), "117371041".into()]),
        Some(ParsedConditionKind::StatusCategoryAbsent(vec![
            4, 117371041
        ]))
    );
    assert_eq!(parse(56102, "NoBuff", &["0".into()]), None);
    assert_eq!(parse(56102, "NoBuff", &["-1".into()]), None);
    assert_eq!(parse(56102, "NoBuff", &[]), None);
    let definition = find_key(56102, "NoBuff").expect("56102 is registered");
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        }
    );
    assert!(definition.filters_behavior_targets);
}

#[test]
fn no_buff_56209_checks_primary_status_absence_on_target_attacked() {
    assert_eq!(
        parse(56209, "NoBuff", &["14".into()]),
        Some(ParsedConditionKind::PrimaryStatusAbsent(vec![
            crate::engine::manager::buff::BuffStatus::Channel,
        ]))
    );
    assert_eq!(parse(56209, "NoBuff", &["999".into()]), None);
    let definition = find_key(56209, "NoBuff").expect("56209 is registered");
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::TargetAttacked]);
    assert_eq!(
        definition.reaction_timing,
        ReactionTimingPolicy::Fixed(ReactionTiming::AttackedSkills)
    );
    assert!(definition.filters_behavior_targets);
}
