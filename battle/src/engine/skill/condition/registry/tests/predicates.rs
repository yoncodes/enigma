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
fn child_skill_buff_threshold_stays_a_predicate() {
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
    assert_eq!(definition.role, ConditionRole::Predicate);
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
fn post_hit_status_ceiling_is_inclusive() {
    assert_eq!(
        parse(
            512210,
            "HasTypeBuffIdsLessThan",
            &["2".into(), "2,4,6".into()]
        ),
        Some(ParsedConditionKind::BuffStatusCount {
            status_ids: vec![2, 4, 6],
            compare: crate::engine::skill::condition::ConditionCompare::LessThanOrEqual,
            threshold: 2,
        })
    );
    assert_eq!(
        find_key(512210, "HasTypeBuffIdsLessThan").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
}

#[test]
fn team_status_type_groups_keep_divisor_cap_and_categories() {
    use crate::engine::manager::buff::BuffStatus;

    assert_eq!(
        parse(
            539301,
            "PerSelfTeamTypeType2BuffTypeIdNum",
            &["3".into(), "5".into(), "1,3,5,7,14".into()]
        ),
        Some(ParsedConditionKind::PerFieldAllyStatusTypeCount {
            statuses: vec![
                BuffStatus::StatsUp,
                BuffStatus::Counter,
                BuffStatus::PositiveStatus,
                BuffStatus::Shield,
                BuffStatus::Channel,
            ],
            divisor: 3,
            max_count: 5,
        })
    );
    assert_eq!(
        find_key(539301, "PerSelfTeamTypeType2BuffTypeIdNum").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        })
    );
}

#[test]
fn defender_action_phase_fight_progress_gate_keeps_its_exact_route_and_payload_order() {
    assert_eq!(
        parse(
            1010301,
            "ProgressValue",
            &["8".into(), "3".into(), "100".into()]
        ),
        Some(ParsedConditionKind::FightProgressValue {
            progress_id: 8,
            compare_code: 3,
            threshold: 100,
        })
    );
    assert_eq!(
        find_key(1010301, "ProgressValue").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::DefenderActionPhaseStart,
            phase: None,
        })
    );
    assert_eq!(
        find_key(1010301, "ProgressValue").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
    assert!(find_key(1010101, "ProgressValue").is_none());
    assert_eq!(
        find_key(1010012, "ProgressValue").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::EntityDied,
            phase: None,
        })
    );
    assert_eq!(
        parse(
            1010301,
            "ProgressValue",
            &["8".into(), "4".into(), "100".into()]
        ),
        None
    );
}

#[test]
fn round_end_progress_value_routes_1010302_to_round_end() {
    use crate::engine::skill::effect::SkillEffectCatalog;

    crate::test_support::init_config();
    assert_eq!(
        parse(
            1010302,
            "ProgressValue",
            &["1".into(), "3".into(), "100".into()]
        ),
        Some(ParsedConditionKind::FightProgressValue {
            progress_id: 1,
            compare_code: 3,
            threshold: 100,
        })
    );
    for invalid in [
        vec![],
        vec!["1".into(), "3".into()],
        vec!["1".into(), "4".into(), "100".into()],
        vec!["1".into(), "3".into(), "100".into(), "0".into()],
    ] {
        assert_eq!(parse(1010302, "ProgressValue", &invalid), None);
    }
    assert_eq!(
        find_key(1010302, "ProgressValue").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        })
    );
    assert_eq!(
        find_key(1010302, "ProgressValue").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [109400107], []);
    assert!(
        catalog.issues(109400107).is_empty(),
        "unexpected catalog issues for 109400107: {:?}",
        catalog.issues(109400107)
    );
    let effect = catalog.get(109400107).unwrap();
    for slot in &effect.slots[1..=2] {
        let subscriptions = slot.compiled_subscriptions().unwrap();
        assert_eq!(subscriptions.len(), 1);
        assert_eq!(subscriptions[0].event, EventKind::RoundEnd);
        assert_eq!(
            subscriptions[0].definition,
            DefinitionKey::new(1010302, "ProgressValue")
        );
    }
}

#[test]
fn no_buff_id_57201_allows_skill_rate_up_summon_and_add_buff_while_rejecting_unproven_behaviors() {
    use crate::engine::skill::behavior::registry::{ADD_BUFF_KEY, SKILL_RATE_UP_KEY, SUMMON_KEY};
    use crate::engine::skill::effect::{SkillEffectCatalog, catalog::RuleIssueReason};

    crate::test_support::init_config();
    assert_eq!(
        parse(57201, "NoBuffId", &["109320109".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![109320109],
        })
    );
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["109320109".into(), "109320110".into()],
    ] {
        assert_eq!(parse(57201, "NoBuffId", &invalid), None);
    }

    let definition = find_key(57201, "NoBuffId").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(
        definition.required_behaviors,
        &[SKILL_RATE_UP_KEY, SUMMON_KEY, ADD_BUFF_KEY]
    );

    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [109400108, 6200157, 304101411], []);
    for proven_skill_id in [109400108, 304101411] {
        assert!(
            !catalog.issues(proven_skill_id).iter().any(|issue| matches!(
                issue.reason,
                RuleIssueReason::UnsupportedConditionBehavior { .. }
            ))
        );
    }
    assert!(
        catalog.get(109400108).unwrap().slots[1]
            .compiled_route
            .is_ok()
    );
    assert!(
        catalog.get(304101411).unwrap().slots[3]
            .compiled_route
            .is_ok()
    );

    assert!(catalog.issues(6200157).iter().any(|issue| {
        matches!(
            issue.reason,
            RuleIssueReason::UnsupportedConditionBehavior { condition, .. }
                if condition == DefinitionKey::new(57201, "NoBuffId")
        )
    }));
}

#[test]
fn no_buff_id_57201_summons_base_cavalryman_only_when_strengthening_buffs_are_absent() {
    use crate::engine::{
        manager::BattleManagers,
        packet::timeline::project_test,
        runtime::{determinism::RoundDeterminism, drain::run_skill},
        skill::{
            action::{SkillInvocation, SkillModifiers, SkillRequest, SkillTarget},
            effect::SkillEffectCatalog,
            target::{TargetContext, TargetPool},
        },
    };
    use sonettobuf::{
        BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute, effect_type_enum::EffectType,
    };

    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_game_db(db);

    let summoned_models = |boss_buffs: Vec<BuffInfo>| -> Vec<i32> {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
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
                entitys: vec![FightEntityInfo {
                    uid: Some(-3),
                    model_id: Some(109400001),
                    team_type: Some(2),
                    position: Some(3),
                    current_hp: Some(100_000),
                    attr: Some(HeroAttribute {
                        hp: Some(100_000),
                        ..Default::default()
                    }),
                    buffs: boss_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: -3,
            skill_id: 109400108,
        });
        invocation.target = SkillTarget::Explicit(-3);
        let result = run_skill(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            invocation,
            SkillModifiers::default(),
        )
        .unwrap();
        let steps = project_test(&result.frames).unwrap();
        steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .filter(|effect| effect.effect_type == Some(EffectType::Summon as i32))
            .filter_map(|effect| effect.effect_num)
            .collect()
    };

    assert_eq!(summoned_models(Vec::new()), vec![109400003, 109400002]);
    assert_eq!(
        summoned_models(vec![BuffInfo {
            uid: Some(500),
            buff_id: Some(109320109),
            from_uid: Some(-3),
            ..Default::default()
        }]),
        vec![109400004, 109400002]
    );
    assert_eq!(
        summoned_models(vec![BuffInfo {
            uid: Some(501),
            buff_id: Some(109320110),
            from_uid: Some(-3),
            ..Default::default()
        }]),
        vec![109400005, 109400002]
    );
}

#[test]
fn hp_loss_progress_completion_keeps_its_exact_predicate() {
    assert_eq!(
        parse(
            1010003,
            "ProgressValue",
            &["8".into(), "3".into(), "100".into()]
        ),
        Some(ParsedConditionKind::FightProgressValue {
            progress_id: 8,
            compare_code: 3,
            threshold: 100,
        })
    );
    assert_eq!(
        find_key(1010003, "ProgressValue").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    for invalid in [
        vec![],
        vec!["8".into(), "3".into()],
        vec!["7".into(), "3".into(), "100".into()],
        vec!["8".into(), "2".into(), "100".into()],
        vec!["8".into(), "3".into(), "99".into()],
        vec!["8".into(), "3".into(), "100".into(), "0".into()],
    ] {
        assert_eq!(parse(1010003, "ProgressValue", &invalid), None);
    }
}

#[test]
fn hp_loss_progress_bands_keep_their_exact_predicate() {
    for (compare_code, threshold) in [(1, 0), (1, 30), (1, 60), (2, 29), (2, 59), (2, 99)] {
        assert_eq!(
            parse(
                1010004,
                "ProgressValue",
                &["8".into(), compare_code.to_string(), threshold.to_string()]
            ),
            Some(ParsedConditionKind::FightProgressValue {
                progress_id: 8,
                compare_code,
                threshold,
            })
        );
    }
    assert_eq!(
        find_key(1010004, "ProgressValue").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    for invalid in [
        vec![],
        vec!["8".into(), "1".into()],
        vec!["7".into(), "1".into(), "30".into()],
        vec!["8".into(), "3".into(), "30".into()],
        vec!["8".into(), "1".into(), "29".into()],
        vec!["8".into(), "2".into(), "30".into()],
        vec!["8".into(), "1".into(), "30".into(), "0".into()],
    ] {
        assert_eq!(parse(1010004, "ProgressValue", &invalid), None);
    }
}

#[test]
fn synchronization_runs_in_its_captured_round_start_stage() {
    let definition = find_key(1008101, "Synchronization").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        }
    );
    assert!(definition.dependencies.is_empty());
}

#[test]
fn active_team_status_type_count_keeps_its_exact_predicate_route() {
    let definition = find_key(539203, "PerSelfTeamTypeType2BuffTypeIdNum").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(
        parse(
            539203,
            "PerSelfTeamTypeType2BuffTypeIdNum",
            &["1".into(), "99".into(), "6".into()]
        ),
        Some(ParsedConditionKind::PerTeamBuffStatusTypeCount {
            status_ids: vec![6],
            divisor: 1,
            max_count: 99,
        })
    );
    for arguments in [
        vec!["0".into(), "99".into(), "6".into()],
        vec!["1".into(), "0".into(), "6".into()],
        vec!["1".into(), "99".into(), "0".into()],
        vec!["1".into(), "99".into(), "6".into(), "7".into()],
    ] {
        assert_eq!(
            parse(539203, "PerSelfTeamTypeType2BuffTypeIdNum", &arguments),
            None
        );
    }
    assert!(find_key(539203, "PerBuffTypeCountGroupByTypeId").is_none());
}

#[test]
fn active_buff_group_count_keeps_its_exact_predicate_route() {
    let definition = find_key(669203, "PerBuffGroupCount").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(
        definition.behavior_target_source,
        BehaviorTargetSource::ActiveSkillTargetGroup
    );
    assert_eq!(
        parse(669203, "PerBuffGroupCount", &["7".into()]),
        Some(ParsedConditionKind::PerBuffGroupCount { group_id: 7 })
    );
    for arguments in [
        vec![],
        vec!["0".into()],
        vec!["-7".into()],
        vec!["7".into(), "5".into()],
    ] {
        assert_eq!(parse(669203, "PerBuffGroupCount", &arguments), None);
    }
    assert!(find_key(669203, "HasBuffGroup").is_none());
}

#[test]
fn bullet_type_count_keeps_its_exact_active_modifier_route() {
    let definition = find_key(651203, "PerBullet").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(
        definition.behavior_target_source,
        BehaviorTargetSource::ActiveSkillTargets
    );
    assert_eq!(
        parse(651203, "PerBullet", &["1".into(), "8".into()]),
        Some(ParsedConditionKind::PerBullet {
            divisor: 1,
            max_count: 8,
        })
    );
    for arguments in [
        vec![],
        vec!["1".into()],
        vec!["0".into(), "8".into()],
        vec!["1".into(), "0".into()],
        vec!["1".into(), "8".into(), "99".into()],
    ] {
        assert_eq!(parse(651203, "PerBullet", &arguments), None);
    }
    assert!(find_key(651203, "PerBuffGroupCount").is_none());
}

#[test]
fn bullet_type_count_keeps_its_exact_after_hit_route() {
    let definition = find_key(651210, "PerBullet").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert_eq!(
        definition.behavior_target_source,
        BehaviorTargetSource::ActiveSkillTargets
    );
    assert_eq!(
        parse(651210, "PerBullet", &["1".into(), "99".into()]),
        Some(ParsedConditionKind::PerBullet {
            divisor: 1,
            max_count: 99,
        })
    );
    assert!(find_key(651210, "PerBuffIdCount").is_none());
}

#[test]
fn firebud_rank_gate_uses_the_exact_after_damage_lane() {
    for (opcode, type_name) in [(66208, "UseSpecificSkill"), (501208, "UseHurtSkill")] {
        assert_eq!(
            find_key(opcode, type_name).map(|definition| definition.role),
            Some(ConditionRole::Trigger {
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::AfterDamage),
            })
        );
    }
    assert_eq!(
        parse(66208, "UseSpecificSkill", &["5".to_owned(), "3".to_owned()]),
        Some(ParsedConditionKind::SpecificSkill { group: 5, rank: 3 })
    );
    assert_eq!(
        parse(501208, "UseHurtSkill", &[]),
        Some(ParsedConditionKind::UseHurtSkill)
    );
    assert_eq!(
        find_key(501208, "UseHurtSkill")
            .unwrap()
            .behavior_target_source,
        BehaviorTargetSource::HitTargets
    );
}

#[test]
fn damaging_skill_post_hit_gate_keeps_its_exact_lane() {
    assert_eq!(
        parse(501210, "UseHurtSkill", &[]),
        Some(ParsedConditionKind::UseHurtSkill)
    );
    assert_eq!(
        find_key(501210, "UseHurtSkill").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
}

#[test]
fn ally_action_buff_absence_is_a_gate_without_its_own_subscription() {
    let definition = find_key(57212, "NoBuffId").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.dependencies.is_empty());
    assert_eq!(
        parse(57212, "NoBuffId", &["4001,4002".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![4001, 4002],
        })
    );
    for args in [
        vec![],
        vec!["4001,0".into()],
        vec!["4001,".into()],
        vec!["4001".into(), "4002".into()],
    ] {
        assert_eq!(parse(57212, "NoBuffId", &args), None);
    }
}

#[test]
fn ally_damaging_skill_keeps_the_completed_action_lane() {
    assert_eq!(
        parse(501212, "UseHurtSkill", &[]),
        Some(ParsedConditionKind::UseHurtSkill)
    );
    let definition = find_key(501212, "UseHurtSkill").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        }
    );
    assert_eq!(
        definition.reaction_frame_target,
        ReactionFrameTarget::CausingFrame
    );
}

#[test]
fn ally_incantation_rank_uses_the_exact_ally_action_lane() {
    assert_eq!(
        find_key(620212, "CurrSkillLevel").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        })
    );
    assert_eq!(
        parse(620212, "CurrSkillLevel", &["1".to_owned()]),
        Some(ParsedConditionKind::JudgedSkillRank {
            compare: crate::engine::skill::condition::ConditionCompare::Equal,
            ranks: vec![1],
        })
    );
    assert!(parse(620212, "CurrSkillLevel", &["2".into(), "3".into()]).is_none());
    assert!(parse(620212, "CurrSkillLevel", &["4".into()]).is_none());
}

#[test]
fn ultimate_blood_pool_threshold_is_an_exact_static_predicate() {
    let definition = find_key(726210, "BloodPoolValue").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.dependencies.is_empty());
    assert!(find_key(726211, "BloodPoolValue").is_none());
}

#[test]
fn attack_crit_after_damage_route_is_exact() {
    assert_eq!(
        find_key(30208, "AttackCrit").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        })
    );
    assert_eq!(
        find_key(30402, "AttackCrit").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        })
    );
    assert_eq!(
        find_key(30210, "AttackCrit").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        find_key(30208, "AttackCrit").map(|definition| definition.skill_action_trigger),
        Some(SkillActionTriggerPolicy::Default)
    );
    assert_eq!(
        find_key(30402, "AttackCrit").map(|definition| definition.skill_action_trigger),
        Some(SkillActionTriggerPolicy::InitialCriticalFollowUp)
    );
    assert_eq!(
        find_key(30402, "AttackCrit")
            .and_then(|definition| definition.skill_action_trigger.child_skill_kind()),
        Some(crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp)
    );
    assert!(find_key(30402, "AttackCrit").is_some_and(|definition| {
        definition.skill_action_trigger.rejects_extra_skill(
            crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp.id(),
        )
    }));
    assert!(find_key(30208, "AttackCrit").is_some_and(|definition| {
        !definition.skill_action_trigger.rejects_extra_skill(
            crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp.id(),
        )
    }));
    assert_eq!(
        find_key(30210, "AttackCrit").map(|definition| definition.skill_action_trigger),
        Some(SkillActionTriggerPolicy::Default)
    );
    assert_eq!(
        find_key(30209, "AttackCrit").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        find_key(30209, "AttackCrit").map(|definition| definition.dependencies),
        Some(&[EventKind::TargetAttacked][..])
    );
    assert_eq!(
        find_key(30209, "AttackCrit").map(|definition| definition.reaction_timing),
        Some(ReactionTimingPolicy::Fixed(ReactionTiming::AttackedSkills))
    );
    assert_eq!(
        find_key(30209, "AttackCrit").map(|definition| definition.reaction_observer_scope),
        Some(ReactionObserverScope::EventTarget)
    );
}

#[test]
fn before_crit_has_its_own_pre_damage_route() {
    assert_eq!(
        parse(7203, "BeforeCrit", &[]),
        Some(ParsedConditionKind::BeforeCrit)
    );
    assert_eq!(
        find_key(7203, "BeforeCrit").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Damage),
        })
    );
    assert!(find_key(7204, "BeforeCrit").is_none());
}

#[test]
fn active_life_more_gate_keeps_its_exact_static_route() {
    assert_eq!(
        find_key(2203, "LifeMore").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        parse(2203, "LifeMore", &["500".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::GreaterThan,
            threshold: 500,
        })
    );
    assert!(find_key(2204, "LifeMore").is_none());
}

#[test]
fn source_life_less_gate_keeps_its_exact_static_route() {
    assert_eq!(
        find_key(1201, "LifeLess").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        parse(1201, "LifeLess", &["500".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 500,
        })
    );
    assert!(find_key(1201, "LifeMore").is_none());
}

#[test]
fn hp_loss_life_less_gate_keeps_its_exact_identity() {
    assert_eq!(
        find_key(1, "LifeLess").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        find_key(1, "LifeLess").map(|definition| definition.dependencies),
        Some([EventKind::HpLost].as_slice())
    );
    assert_eq!(
        find_key(1, "LifeLess").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
    assert_eq!(
        parse(1, "LifeLess", &["11".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 11,
        })
    );
}

#[test]
fn round_end_life_more_gate_uses_a_strict_threshold() {
    assert_eq!(
        parse(2301, "LifeMore", &["900".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::GreaterThan,
            threshold: 900,
        })
    );
    assert_eq!(
        find_key(2301, "LifeMore").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        })
    );
}

#[test]
fn round_start_hp_gates_keep_their_exact_setup_stages() {
    for (opcode, type_name, stage) in [
        (1104, "LifeLess", SetupStage::RoundStartLate),
        (1105, "LifeLess", SetupStage::AfterRoundStart),
        (2104, "LifeMore", SetupStage::RoundStartLate),
    ] {
        assert_eq!(
            find_key(opcode, type_name).map(|definition| definition.role),
            Some(ConditionRole::Setup { stage, priority: 0 })
        );
    }
    assert_eq!(
        parse(2104, "LifeMore", &["500".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::GreaterThan,
            threshold: 500,
        })
    );
}

#[test]
fn buff_type_equality_keeps_the_exact_after_damage_route() {
    let name = "HasTypeIdBuffEqual";
    assert_eq!(
        parse(504208, name, &["12410010".into(), "2".into()]),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![12410010],
            compare: super::super::super::parse::ConditionCompare::Equal,
            threshold: 2,
        })
    );
    assert_eq!(
        find_key(504208, name).map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        })
    );
    for invalid in [
        vec!["12410010".into(), "0".into()],
        vec!["12410010,12410011".into(), "2".into()],
        vec!["12410010".into(), "2".into(), "3".into()],
    ] {
        assert!(parse(504208, name, &invalid).is_none());
    }
}

#[test]
fn incoming_life_less_gate_keeps_its_exact_modifier_route() {
    assert_eq!(
        parse(1204, "LifeLess", &["500".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 500,
        })
    );
    assert!(find_key(2204, "LifeLess").is_none());
}

#[test]
fn per_buff_type_layer_is_an_exact_static_multiplier() {
    assert_eq!(
        parse(
            518203,
            "PerHasBuffTypeLayer",
            &["1".into(), "100".into(), "31280114".into()]
        ),
        Some(ParsedConditionKind::PerBuffTypeLayer {
            type_ids: vec![31280114],
            layers_per_repeat: 1,
            max_repeats: 100,
            sum_targets: false,
        })
    );
    assert_eq!(
        find_key(518203, "PerHasBuffTypeLayer").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert!(find_key(518204, "PerHasBuffTypeLayer").is_none());
}

#[test]
fn post_hit_buff_layer_conversion_keeps_its_repeat_cap() {
    assert_eq!(
        parse(
            518210,
            "PerHasBuffTypeLayer",
            &["1".into(), "3".into(), "31100147".into()]
        ),
        Some(ParsedConditionKind::PerBuffTypeLayer {
            type_ids: vec![31100147],
            layers_per_repeat: 1,
            max_repeats: 3,
            sum_targets: false,
        })
    );
    assert_eq!(
        find_key(518210, "PerHasBuffTypeLayer").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
}

#[test]
fn per_self_team_buff_type_layer_routes_round_start_and_after_damage() {
    assert_eq!(
        parse(
            519208,
            "PerSelfTeamHasBuffTypeLayer",
            &["1".into(), "4150001".into()]
        ),
        Some(ParsedConditionKind::PerBuffTypeLayer {
            type_ids: vec![4150001],
            layers_per_repeat: 1,
            max_repeats: i32::MAX,
            sum_targets: true,
        })
    );
    assert_eq!(
        find_key(519208, "PerSelfTeamHasBuffTypeLayer").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        })
    );
    assert_eq!(
        find_key(519101, "PerSelfTeamHasBuffTypeLayer").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundStart,
            phase: None,
        })
    );
}

#[test]
fn round_start_team_buff_type_gate_keeps_its_exact_payload_order() {
    assert_eq!(
        parse(
            514100,
            "SelfTeamHasBuffTypeLayerLessThan",
            &["0".into(), "30650104".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![30650104],
            compare: super::super::super::parse::ConditionCompare::LessThanOrEqual,
            threshold: 0,
        })
    );
    assert_eq!(
        find_key(514100, "SelfTeamHasBuffTypeLayerLessThan").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 100,
        })
    );
    assert!(find_key(514101, "SelfTeamHasBuffTypeLayerLessThan").is_none());
}

#[test]
fn death_team_buff_type_gate_keeps_its_exact_predicate_route() {
    assert_eq!(
        parse(
            513012,
            "SelfTeamHasBuffTypeLayerMoreThan",
            &["1".into(), "7254037".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![7254037],
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    let definition = find_key(513012, "SelfTeamHasBuffTypeLayerMoreThan").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::EntityDied]);
    for invalid in [
        vec![],
        vec!["1".into()],
        vec!["x".into(), "7254037".into()],
        vec!["2".into(), "7254037".into()],
        vec!["1".into(), "0".into()],
        vec!["1".into(), "7254037,7254039".into()],
        vec!["1".into(), "7254037".into(), "1".into()],
    ] {
        assert_eq!(
            parse(513012, "SelfTeamHasBuffTypeLayerMoreThan", &invalid),
            None
        );
    }
}

#[test]
fn death_team_buff_type_absence_keeps_its_exact_predicate_route() {
    assert_eq!(
        parse(
            514012,
            "SelfTeamHasBuffTypeLayerLessThan",
            &["0".into(), "7254037".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![7254037],
            compare: super::super::super::parse::ConditionCompare::LessThanOrEqual,
            threshold: 0,
        })
    );
    let definition = find_key(514012, "SelfTeamHasBuffTypeLayerLessThan").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::EntityDied]);
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["x".into(), "7254037".into()],
        vec!["1".into(), "7254037".into()],
        vec!["0".into(), "0".into()],
        vec!["0".into(), "7254037,7254039".into()],
        vec!["0".into(), "7254037".into(), "0".into()],
    ] {
        assert_eq!(
            parse(514012, "SelfTeamHasBuffTypeLayerLessThan", &invalid),
            None
        );
    }
}

#[test]
fn round_start_power_gate_keeps_its_exact_phase_and_payload_order() {
    assert_eq!(
        parse(
            180100,
            "PowerCompare",
            &["1".into(), "11".into(), "5".into()]
        ),
        Some(ParsedConditionKind::PowerCompare {
            compare_code: 1,
            power_id: 11,
            threshold: 5,
        })
    );
    assert_eq!(
        find_key(180100, "PowerCompare").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 100,
        })
    );
    assert_eq!(
        parse(
            180102,
            "PowerCompare",
            &["1".into(), "11".into(), "2".into()]
        ),
        Some(ParsedConditionKind::PowerCompare {
            compare_code: 1,
            power_id: 11,
            threshold: 2,
        })
    );
    assert_eq!(
        find_key(180102, "PowerCompare").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        })
    );
    assert!(find_key(180101, "PowerCompare").is_none());
}

#[test]
fn active_device_group_gate_keeps_its_exact_after_hit_route() {
    assert_eq!(
        parse(794210, "DeviceSkillIndex", &["1".into()]),
        Some(ParsedConditionKind::ConduitSkillGroup { group: 1 })
    );
    assert_eq!(
        find_key(794210, "DeviceSkillIndex").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
    assert!(find_key(794209, "DeviceSkillIndex").is_none());
}

#[test]
fn entity_died_type_id_buff_count_predicate_keeps_strict_grammar_and_driver_requirement() {
    let definition = find_key(535, "TypeIdBuffCountMoreThan").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.dependencies.is_empty());
    assert!(definition.strict_arguments);
    assert_eq!(
        definition.required_event_driver,
        Some(EventKind::EntityDied)
    );
    assert_eq!(
        parse(
            535,
            "TypeIdBuffCountMoreThan",
            &["105300115".into(), "25".into()],
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![105300115],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 25,
        })
    );
    for invalid in [
        vec![],
        vec!["105300115".into()],
        vec!["0".into(), "25".into()],
        vec!["105300115".into(), "0".into()],
        vec!["105300115,105300116".into(), "25".into()],
        vec!["105300115".into(), "25".into(), "1".into()],
    ] {
        assert_eq!(parse(535, "TypeIdBuffCountMoreThan", &invalid), None);
    }
    assert!(find_key(535, "HasTypeIdBuffMoreThan").is_none());
}

#[test]
fn after_hit_none_trigger_rejects_nested_passive_reactions_without_blocking_own_cast() {
    use crate::engine::skill::action::SkillExecutionMode;

    let definition = find_key(210, "None").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert_eq!(
        definition.skill_action_trigger,
        SkillActionTriggerPolicy::ActionsOnly
    );
    assert!(definition.skill_action_trigger.rejects_action(
        false,
        SkillExecutionMode::Nested,
        PassiveSourceKind::Unknown,
        0,
        false,
    ));
    assert!(!definition.skill_action_trigger.rejects_action(
        false,
        SkillExecutionMode::Nested,
        PassiveSourceKind::Unknown,
        0,
        true,
    ));
    assert!(!definition.skill_action_trigger.rejects_action(
        true,
        SkillExecutionMode::Active,
        PassiveSourceKind::Unknown,
        100,
        false,
    ));
}
