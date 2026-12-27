use super::*;

#[test]
fn power_ratio_keeps_resource_comparison_order_and_small_round_timing() {
    assert_eq!(
        parse(
            749301,
            "PowerRatio",
            &["9".into(), "1".into(), "1000".into()],
        ),
        Some(ParsedConditionKind::PowerRatio {
            power_id: 9,
            compare_code: 1,
            threshold_permille: 1000,
        })
    );
    assert_eq!(
        find_key(749301, "PowerRatio").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        })
    );
}

#[test]
fn entity_settlement_interval_keeps_period_then_start_order() {
    for (period, start) in [(2, 1), (2, 2)] {
        assert_eq!(
            parse(
                45303,
                "HeroRoundInterval",
                &[period.to_string(), start.to_string()],
            ),
            Some(ParsedConditionKind::RoundStartInterval {
                start_round: start,
                period,
            })
        );
    }
    let definition = find_key(45303, "HeroRoundInterval").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndEntitySettlement,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
}

#[test]
fn round_end_interval_keeps_period_then_start_order() {
    for (period, start) in [(2, 1), (2, 2)] {
        assert_eq!(
            parse(
                45302,
                "HeroRoundInterval",
                &[period.to_string(), start.to_string()],
            ),
            Some(ParsedConditionKind::HeroRoundInterval {
                start_round: start,
                period,
            })
        );
    }
    assert_eq!(
        find_key(45302, "HeroRoundInterval").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        })
    );
}

#[test]
fn round_end_after_settlement_interval_45304_keeps_exact_route() {
    for (period, start) in [(2, 1), (2, 2), (3, 3)] {
        assert_eq!(
            parse(
                45304,
                "HeroRoundInterval",
                &[period.to_string(), start.to_string()],
            ),
            Some(ParsedConditionKind::RoundStartInterval {
                start_round: start,
                period,
            })
        );
    }
    assert_eq!(parse(45304, "HeroRoundInterval", &["2".into()]), None);
    let definition = find_key(45304, "HeroRoundInterval").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
}

#[test]
fn round_start_broken_checks_keep_their_exact_priorities() {
    for (opcode, priority) in [(783101, 101), (783102, 102)] {
        assert_eq!(
            parse(opcode, "IsBroken", &[]),
            Some(ParsedConditionKind::EntityBroken)
        );
        assert_eq!(
            find_key(opcode, "IsBroken").map(|definition| definition.role),
            Some(ConditionRole::Setup {
                stage: SetupStage::RoundStartCondition,
                priority,
            })
        );
    }
}

#[test]
fn round_end_teammate_count_keeps_its_exact_scope_and_route() {
    for (opcode, expected_event) in [
        (73301, EventKind::SmallRoundEnd),
        (73302, EventKind::RoundEnd),
    ] {
        assert_eq!(
            parse(opcode, "TeammateAliveNum", &["0".into()]),
            Some(ParsedConditionKind::EntityCount {
                scope: super::super::super::parse::EntityCountScope::AliveOtherTeammates,
                compare: ConditionCompare::Equal,
                count: 0,
            })
        );
        let definition = find_key(opcode, "TeammateAliveNum").unwrap();
        assert_eq!(
            definition.role,
            ConditionRole::Trigger {
                event: expected_event,
                phase: None,
            }
        );
    }
}

#[test]
fn incoming_attack_teammate_alive_keeps_its_exact_modifier_route() {
    assert_eq!(
        parse(24204, "TeammateAlive", &[]),
        Some(ParsedConditionKind::EntityCount {
            scope: super::super::super::parse::EntityCountScope::LivingFieldTeammate,
            compare: ConditionCompare::GreaterThanOrEqual,
            count: 1,
        })
    );
    let definition = find_key(24204, "TeammateAlive").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(
        definition.attack_modifier_side,
        Some(AttackModifierSide::IncomingTarget)
    );
}

#[test]
fn active_skill_buff_count_keeps_its_exact_modifier_route() {
    assert_eq!(
        parse(61201, "PerBuffIdCount", &["109360002".into()]),
        Some(ParsedConditionKind::BuffIdCount {
            buff_ids: vec![109360002],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    let definition = find_key(61201, "PerBuffIdCount").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert_eq!(
        definition.behavior_target_source,
        BehaviorTargetSource::ActiveSkillTargets
    );
}

#[test]
fn round_start_buff_count_keeps_its_exact_setup_route() {
    assert_eq!(
        parse(61102, "PerBuffIdCount", &["109360002".into()]),
        Some(ParsedConditionKind::BuffIdCount {
            buff_ids: vec![109360002],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    assert_eq!(
        find_key(61102, "PerBuffIdCount").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        })
    );
}

#[test]
fn player_buff_gate_keeps_side_presence_and_exact_buff_identity() {
    assert_eq!(
        parse(
            750101,
            "PlayerHasBuff",
            &["2".into(), "0".into(), "109320002".into()],
        ),
        Some(ParsedConditionKind::PlayerBuffPresence {
            present: false,
            buff_id: 109320002,
        })
    );
    assert_eq!(
        parse(
            750101,
            "PlayerHasBuff",
            &["1".into(), "0".into(), "109320002".into()],
        ),
        None
    );
    assert_eq!(
        find_key(750101, "PlayerHasBuff").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        })
    );
}

#[test]
fn hopscotch_kill_count_uses_the_captured_hit_passives_route() {
    assert_eq!(
        parse(992101, "PerKillNum", &["1".into()]),
        Some(ParsedConditionKind::PerKillCount { divisor: 1 })
    );
    let definition = find_key(992101, "PerKillNum").expect("992101 PerKillNum registered");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::HitPassives),
        }
    );
    assert_eq!(
        definition.reaction_timing,
        ReactionTimingPolicy::Fixed(ReactionTiming::AfterSettlement)
    );
}

#[test]
fn hand_skill_presence_keeps_exact_card_identity_and_round_timing() {
    assert_eq!(
        parse(
            708203,
            "HandCardHasSkillId",
            &["31560181".into(), "1".into(), "1".into()],
        ),
        Some(ParsedConditionKind::HandSkillPresence(vec![31560181]))
    );
    let hedone = find_key(708203, "HandCardHasSkillId").unwrap();
    assert_eq!(hedone.role, ConditionRole::Predicate);
    assert_eq!(hedone.read_timing, ConditionReadTiming::ActionStart);
    for args in [
        vec![],
        vec!["31560181".into(), "1".into()],
        vec!["31560181".into(), "2".into(), "1".into()],
        vec!["31560181".into(), "1".into(), "2".into()],
        vec!["invalid".into(), "1".into(), "1".into()],
        vec!["0".into(), "1".into(), "1".into()],
        vec!["-1".into(), "1".into(), "1".into()],
    ] {
        assert_eq!(parse(708203, "HandCardHasSkillId", &args), None);
    }
    assert_eq!(
        parse(710301, "PerHandCardHasSkillId", &["118353040".into()],),
        Some(ParsedConditionKind::HandSkillPresence(vec![118353040]))
    );
    assert_eq!(
        find_key(710301, "PerHandCardHasSkillId").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        })
    );
}

#[test]
fn buff_type_totals_keep_their_exact_routes() {
    let expected = ParsedConditionKind::BuffTypeCount {
        type_ids: vec![31100201],
        compare: ConditionCompare::GreaterThanOrEqual,
        threshold: 4,
    };
    assert_eq!(
        parse(
            537201,
            "HasTypeIdBuffTotalCountMoreThan",
            &["31100201".into(), "4".into()],
        ),
        Some(expected)
    );
    assert_eq!(
        find_key(537201, "HasTypeIdBuffTotalCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        })
    );
    assert_eq!(
        find_key(537203, "HasTypeIdBuffTotalCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        parse(
            537208,
            "HasTypeIdBuffTotalCountMoreThan",
            &["109390005".into(), "5".into()],
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![109390005],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 5,
        })
    );
    assert_eq!(
        find_key(537208, "HasTypeIdBuffTotalCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        })
    );
    assert_eq!(
        parse(
            537103,
            "HasTypeIdBuffTotalCountMoreThan",
            &["31210125".into(), "10".into()],
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![31210125],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 10,
        })
    );
    assert_eq!(
        find_key(537103, "HasTypeIdBuffTotalCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        })
    );
    assert!(
        parse(
            537201,
            "HasTypeIdBuffTotalCountMoreThan",
            &["0".into(), "4".into()]
        )
        .is_none()
    );
    assert!(
        parse(
            537203,
            "HasTypeIdBuffTotalCountMoreThan",
            &["31100201".into(), "0".into()]
        )
        .is_none()
    );
    assert!(
        parse(
            537103,
            "HasTypeIdBuffTotalCountMoreThan",
            &["31100201".into(), "8".into(), "1".into()]
        )
        .is_none()
    );
    assert!(find_key(537201, "TypeIdBuffCountMoreThan").is_none());
}

#[test]
fn ultimate_level_keeps_its_exact_round_start_route() {
    assert_eq!(
        parse(751104, "ExSkillLevel", &["0".into()]),
        Some(ParsedConditionKind::ExSkillLevel(0))
    );
    assert_eq!(
        find_key(751104, "ExSkillLevel").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartLate,
            priority: 0,
        })
    );
    assert!(parse(751104, "ExSkillLevel", &["-1".into()]).is_none());
    assert!(parse(751104, "ExSkillLevel", &["6".into()]).is_none());
    assert!(parse(751104, "ExSkillLevel", &["0".into(), "1".into()]).is_none());
    assert!(find_key(751104, "SkillLevel").is_none());
}

#[test]
fn after_hit_ultimate_level_condition_is_a_membership_predicate() {
    assert_eq!(
        parse(751210, "ExSkillLevel", &["0,1,2,3,4".into()]),
        Some(ParsedConditionKind::ExSkillLevels(vec![0, 1, 2, 3, 4]))
    );
    assert_eq!(
        find_key(751210, "ExSkillLevel").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    for raw in ["0,5", "4,3,2,1,0", "0,1,2,3,4,4", " 5 ", "0，1，2，3，4"] {
        assert!(parse(751210, "ExSkillLevel", &[raw.into()]).is_none());
    }
    for opcode in [751209, 751211, 751212] {
        assert!(find_key(opcode, "ExSkillLevel").is_none());
    }
}

#[test]
fn matilda_euphoria_condition_routes_are_registered() {
    let battle_start_hero = find_key(595021, "TargetIncludeHero").unwrap();
    assert_eq!(
        battle_start_hero.role,
        ConditionRole::Setup {
            stage: SetupStage::BattleStart,
            priority: 0,
        }
    );
    assert!(battle_start_hero.filters_behavior_targets);
    assert_eq!(
        crate::engine::skill::behavior::registry::find_key(1, "AddBuff")
            .and_then(|definition| definition.active_completion_key()),
        Some(DefinitionKey::new(212, "None"))
    );
    assert_eq!(
        find_key(751002, "ExSkillLevel").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::EnterFight,
            priority: 0,
        })
    );
    assert_eq!(
        parse(751002, "ExSkillLevel", &["3,4".into()]),
        Some(ParsedConditionKind::ExSkillLevels(vec![3, 4]))
    );
    let ally_skill = find_key(662212, "ActiveUseSkillId").unwrap();
    assert_eq!(
        ally_skill.role,
        ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        }
    );
    assert_eq!(
        ally_skill.reaction_frame_target,
        ReactionFrameTarget::CausingFrame
    );
    let after_hit_type_count = find_key(537210, "HasTypeIdBuffTotalCountMoreThan").unwrap();
    assert_eq!(
        after_hit_type_count.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert!(
        parse(
            537210,
            "HasTypeIdBuffTotalCountMoreThan",
            &["31340001".into(), "5".into()]
        )
        .is_some()
    );
    assert_eq!(
        find_key(30321, "None").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
}
