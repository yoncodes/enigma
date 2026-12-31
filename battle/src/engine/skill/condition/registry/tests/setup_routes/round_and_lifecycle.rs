use super::*;

#[test]
fn player_level_gate_keeps_its_configured_enter_fight_lane() {
    assert_eq!(
        parse(793002, "Level", &["1".into(), "20".into()]),
        Some(ParsedConditionKind::PlayerLevel {
            compare: crate::engine::skill::condition::parse::ConditionCompare::GreaterThan,
            threshold: 20,
        })
    );
    assert_eq!(
        parse(793002, "Level", &["2".into(), "41".into()]),
        Some(ParsedConditionKind::PlayerLevel {
            compare: crate::engine::skill::condition::parse::ConditionCompare::LessThan,
            threshold: 41,
        })
    );
    assert_eq!(
        find_key(793002, "Level").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::EnterFight,
            priority: 0,
        })
    );
    for invalid in [
        vec![],
        vec!["1".into()],
        vec!["0".into(), "20".into()],
        vec!["3".into(), "20".into()],
        vec!["1".into(), "0".into()],
        vec!["1".into(), "20".into(), "30".into()],
    ] {
        assert_eq!(parse(793002, "Level", &invalid), None);
    }
}

#[test]
fn hero_round_interval_keeps_its_exact_setup_routes() {
    assert_eq!(
        parse(45102, "HeroRoundInterval", &["2".into(), "3".into()]),
        Some(ParsedConditionKind::HeroRoundInterval {
            start_round: 3,
            period: 2,
        })
    );
    assert_eq!(parse(45102, "HeroRoundInterval", &["2".into()]), None);
    assert_eq!(
        parse(45104, "HeroRoundInterval", &["2".into(), "1".into()]),
        Some(ParsedConditionKind::HeroRoundInterval {
            start_round: 1,
            period: 2,
        })
    );
    assert_eq!(
        parse(45104, "HeroRoundInterval", &["2".into(), "2".into()]),
        Some(ParsedConditionKind::HeroRoundInterval {
            start_round: 2,
            period: 2,
        })
    );
    assert_eq!(parse(45104, "HeroRoundInterval", &["2".into()]), None);
    assert_eq!(
        find_key(45102, "HeroRoundInterval").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundTransitionStart,
            priority: 0,
        })
    );
    assert_eq!(
        find_key(45104, "HeroRoundInterval")
            .map(|definition| (definition.role, definition.defender_setup_after_power_clear,)),
        Some((
            ConditionRole::Setup {
                stage: SetupStage::RoundStartLate,
                priority: crate::engine::skill::rule::setup_priority::ROUND_START_INTERVAL,
            },
            true,
        ))
    );
    assert_eq!(
        find_key(2104, "LifeMore")
            .map(|definition| (definition.role, definition.defender_setup_after_power_clear)),
        Some((
            ConditionRole::Setup {
                stage: SetupStage::RoundStartLate,
                priority: 0,
            },
            true,
        ))
    );
}

#[test]
fn progress_value_1010101_and_1010307_keep_exact_round_routes() {
    assert_eq!(
        parse(
            1010101,
            "ProgressValue",
            &["1".into(), "1".into(), "8".into()]
        ),
        Some(ParsedConditionKind::FightProgressValue {
            progress_id: 1,
            compare_code: 1,
            threshold: 8,
        })
    );
    assert_eq!(
        find_key(1010101, "ProgressValue").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        })
    );
    assert_eq!(
        parse(
            1010307,
            "ProgressValue",
            &["12".into(), "2".into(), "99".into()],
        ),
        Some(ParsedConditionKind::FightProgressValue {
            progress_id: 12,
            compare_code: 2,
            threshold: 99,
        })
    );
    let settlement = find_key(1010307, "ProgressValue").expect("1010307 is registered");
    assert_eq!(
        settlement.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndFinalSettlement,
            phase: None,
        }
    );
    assert_eq!(settlement.reaction_frame_target, ReactionFrameTarget::Owner);
    assert_eq!(
        parse(
            1010307,
            "ProgressValue",
            &["12".into(), "4".into(), "99".into()],
        ),
        None
    );
}

#[test]
fn progress_full_678102_routes_to_round_start_condition_102() {
    assert_eq!(
        parse(678102, "ProgressFull", &[]),
        Some(ParsedConditionKind::LegacyProgressFull)
    );
    assert_eq!(parse(678102, "ProgressFull", &["1".into()]), None);
    assert_eq!(
        find_key(678102, "ProgressFull").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        })
    );
}

#[test]
fn after_round_start_interval_keeps_its_exact_lane() {
    assert_eq!(
        parse(45105, "HeroRoundInterval", &["2".into(), "2".into()]),
        Some(ParsedConditionKind::HeroRoundInterval {
            start_round: 2,
            period: 2,
        })
    );
    assert_eq!(
        parse(45105, "HeroRoundInterval", &["1".into(), "17".into()]),
        Some(ParsedConditionKind::HeroRoundInterval {
            start_round: 17,
            period: 1,
        })
    );
    assert_eq!(parse(45105, "HeroRoundInterval", &["2".into()]), None);
    let definition = find_key(45105, "HeroRoundInterval").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::AfterRoundStart,
            priority: 0,
        }
    );
    assert!(definition.runs_after_card_reactions(
        &crate::engine::skill::behavior::classify::BehaviorKey::new(50031, "AddSpTempCard")
    ));
    assert!(!definition.runs_after_card_reactions(
        &crate::engine::skill::behavior::classify::BehaviorKey::new(1, "AddBuff")
    ));
}

#[test]
fn card_setup_interval_keeps_its_exact_lane() {
    assert_eq!(
        parse(45106, "HeroRoundInterval", &["4".into(), "2".into()]),
        Some(ParsedConditionKind::HeroRoundInterval {
            start_round: 2,
            period: 4,
        })
    );
    assert_eq!(
        find_key(45106, "HeroRoundInterval").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::CardSetup,
            priority: 0,
        })
    );
}

#[test]
fn round_start_interval_keeps_its_exact_lane() {
    assert_eq!(
        parse(45100, "HeroRoundInterval", &["1".into(), "5".into()]),
        Some(ParsedConditionKind::HeroRoundInterval {
            start_round: 5,
            period: 1,
        })
    );
    assert_eq!(
        find_key(45100, "HeroRoundInterval").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: -1,
        })
    );
    assert!(parse(45100, "Other", &["1".into(), "5".into()]).is_none());
}

#[test]
fn summoned_count_keeps_its_round_start_condition_lane() {
    assert_eq!(
        parse(
            525102,
            "SummonedNumEqual",
            &["15001".into(), "4".into(), "2".into()],
        ),
        Some(ParsedConditionKind::SummonedCount {
            summoned_id: 15001,
            required_level: 4,
            compare: ConditionCompare::Equal,
            count: 2,
        })
    );
    assert_eq!(
        parse(525102, "SummonedNumEqual", &["15001".into(), "4".into()],),
        None
    );
    for args in [
        ["-1".into(), "4".into(), "1".into()],
        ["15001".into(), "3".into(), "1".into()],
        ["15001".into(), "4".into(), "3".into()],
    ] {
        assert_eq!(parse(525102, "SummonedNumEqual", &args), None);
    }
    let definition = find_key(525102, "SummonedNumEqual").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        }
    );
    assert_eq!(definition.dependencies, &[EventKind::SummonChanged]);
}

#[test]
fn teammate_count_keeps_its_exact_round_start_condition_lane() {
    assert_eq!(
        parse(73102, "TeammateAliveNum", &["4".into()]),
        Some(ParsedConditionKind::EntityCount {
            scope: super::super::super::parse::EntityCountScope::AliveOtherTeammates,
            compare: ConditionCompare::Equal,
            count: 4,
        })
    );
    assert_eq!(
        find_key(73102, "TeammateAliveNum").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        })
    );
}

#[test]
fn teammate_count_keeps_its_late_round_start_lane() {
    for count in 0..=3 {
        assert_eq!(
            parse(73104, "TeammateAliveNum", &[count.to_string()]),
            Some(ParsedConditionKind::EntityCount {
                scope: super::super::super::parse::EntityCountScope::AliveOtherTeammates,
                compare: ConditionCompare::Equal,
                count,
            })
        );
    }
    for args in [
        vec![],
        vec!["-1".into()],
        vec!["4".into()],
        vec!["3".into(), "junk".into()],
    ] {
        assert_eq!(parse(73104, "TeammateAliveNum", &args), None);
    }
    let definition = find_key(73104, "TeammateAliveNum").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartLate,
            priority: 0,
        }
    );
    assert_eq!(definition.dependencies, &[EventKind::EntityDied]);
}

#[test]
fn none_round_start_opcodes_keep_their_exact_lanes() {
    assert_eq!(
        find_key(100, "None").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: -1,
        })
    );
    for opcode in [101, 102] {
        assert_eq!(
            find_key(opcode, "None").map(|definition| definition.role),
            Some(ConditionRole::Setup {
                stage: SetupStage::RoundStartCondition,
                priority: opcode,
            })
        );
    }
    assert_eq!(
        find_key(103, "None").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        })
    );
    assert_eq!(
        find_key(104, "None").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartLate,
            priority: 0,
        })
    );
}

#[test]
fn missing_buff_round_end_gate_keeps_the_actor_target() {
    assert_eq!(
        parse(57301, "NoBuffId", &["90171".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![90171],
        })
    );
    let definition = find_key(57301, "NoBuffId").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        }
    );
    assert!(definition.filters_behavior_targets);
}

#[test]
fn missing_buff_shares_the_final_settlement_trigger() {
    assert_eq!(
        parse(57307, "NoBuffId", &["303020011".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![303020011],
        })
    );
    let definition = find_key(57307, "NoBuffId").unwrap();
    assert_eq!(definition.role, find_key(307, "None").unwrap().role);
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndFinalSettlement,
            phase: None,
        }
    );
    assert!(definition.filters_behavior_targets);
}

#[test]
fn conditional_round_start_interval_preserves_period_then_start_order() {
    assert_eq!(
        parse(45101, "HeroRoundInterval", &["99".into(), "15".into()]),
        Some(ParsedConditionKind::RoundStartInterval {
            start_round: 15,
            period: 99,
        })
    );
    assert_eq!(
        find_key(45101, "HeroRoundInterval").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        })
    );
}

#[test]
fn round_after_uses_an_inclusive_round_start_threshold() {
    assert_eq!(
        parse(727100, "RoundAfter", &["4".into()]),
        Some(ParsedConditionKind::RoundInterval {
            start_round: 4,
            period: 1,
        })
    );
    assert_eq!(parse(727100, "RoundAfter", &[]), None);
    let definition = find_key(727100, "RoundAfter").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 100,
        }
    );
    assert_eq!(
        definition.opening_owner_eligibility,
        OpeningOwnerEligibility::BothSides
    );
    assert_eq!(
        opening_owner_eligibility(727100, "RoundAfter"),
        Some(OpeningOwnerEligibility::BothSides)
    );
    for (opcode, type_name) in [
        (100, "None"),
        (45100, "HeroRoundInterval"),
        (57100, "NoBuffId"),
    ] {
        assert_eq!(
            opening_owner_eligibility(opcode, type_name),
            Some(OpeningOwnerEligibility::BothSides)
        );
    }
    assert_eq!(
        find_key(101, "None").map(|definition| definition.opening_owner_eligibility),
        Some(OpeningOwnerEligibility::PlayerSide)
    );
    assert_eq!(
        find_key(19100, "HasBuffId").map(|definition| definition.opening_owner_eligibility),
        Some(OpeningOwnerEligibility::BuffMaintenance)
    );
    assert_eq!(
        opening_owner_eligibility(101, "None"),
        Some(OpeningOwnerEligibility::PlayerSide)
    );
    assert!(find_key(727100, "None").is_none());
    assert_eq!(opening_owner_eligibility(727100, "None"), None);
}

#[test]
fn opening_side_buff_maintenance_requires_explicit_targets() {
    crate::test_support::init_config();
    let catalog = crate::engine::skill::effect::SkillEffectCatalog::from_roots(
        config::configs::get(),
        [116320000],
        std::iter::empty(),
    );
    let mut slot = catalog.get(116320000).unwrap().slots[3].clone();
    let rule = OpeningOwnerEligibility::BuffMaintenance;
    assert!(rule.includes_defender(&slot));

    slot.target_from_condition = true;
    assert!(!rule.includes_defender(&slot));

    slot.target_from_condition = false;
    slot.condition_target.raw.push(1);
    slot.target.raw.push(1);
    assert!(!rule.includes_defender(&slot));
}

#[test]
fn magic_circle_enter_fight_key_keeps_its_setup_lane() {
    assert_eq!(
        parse(542005, "InMagicCircleId", &["30003".into()]),
        Some(ParsedConditionKind::InMagicCircleId(vec![30003]))
    );
    assert_eq!(
        find_key(542005, "InMagicCircleId").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::EnterFight,
            priority: 0,
        })
    );
    assert!(parse(542005, "Other", &["30003".into()]).is_none());
}

#[test]
fn magic_circle_round_start_key_keeps_its_setup_lane() {
    assert_eq!(
        parse(542103, "InMagicCircleId", &["30003".into()]),
        Some(ParsedConditionKind::InMagicCircleId(vec![30003]))
    );
    assert_eq!(
        find_key(542103, "InMagicCircleId").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        })
    );
    assert!(parse(542103, "Other", &["30003".into()]).is_none());
}

#[test]
fn exact_dead_alias_subscribes_to_entity_death() {
    assert_eq!(
        parse(812, "Dead", &[]),
        Some(ParsedConditionKind::EntityDead)
    );
    assert_eq!(
        find_key(812, "Dead").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::EntityDied,
            phase: None,
        })
    );
    assert_eq!(
        find_key(812, "Dead").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
    assert_eq!(
        find_key(812, "Dead").map(|definition| definition.reaction_observer_scope),
        Some(ReactionObserverScope::ConditionTarget)
    );

    let death = find_key(8, "Dead").unwrap();
    assert_eq!(
        death.reaction_observer_scope,
        ReactionObserverScope::ConditionTarget
    );
    assert_eq!(death.reaction_frame_source, ReactionFrameSource::Side);
    assert_eq!(
        death.reaction_frame_target,
        ReactionFrameTarget::EventTarget
    );
    assert_eq!(
        death.reaction_timing.resolve(Default::default()),
        ReactionTiming::Immediate
    );
}

#[test]
fn exact_self_exit_aliases_follow_the_exiting_owner() {
    for opcode in [648003, 648009] {
        assert_eq!(
            parse(opcode, "SelfExit", &[]),
            Some(ParsedConditionKind::EntityDead)
        );
        let definition = find_key(opcode, "SelfExit").unwrap();
        assert_eq!(
            definition.role,
            ConditionRole::Trigger {
                event: EventKind::EntityDied,
                phase: None,
            }
        );
        assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
        assert_eq!(
            definition.reaction_observer_scope,
            ReactionObserverScope::EventTarget
        );
        assert!(parse(opcode, "Dead", &[]).is_none());
        assert!(parse(opcode, "SelfExit", &["1".into()]).is_none());
    }
}

#[test]
fn exact_alive_team_count_rechecks_on_entity_death() {
    assert!(matches!(
        parse(616012, "TeammateAliveNumNoSp", &["0".into()]),
        Some(ParsedConditionKind::EntityCount {
            scope: super::super::super::parse::EntityCountScope::AliveTeammatesNoSp,
            compare: super::super::super::parse::ConditionCompare::Equal,
            count: 0,
        })
    ));
    assert_eq!(
        find_key(616012, "TeammateAliveNumNoSp").map(|definition| definition.dependencies),
        Some(&[EventKind::EntityDied][..])
    );
    assert!(find_key(616208, "TeammateAliveNumNoSp").is_none());
}

#[test]
fn exact_enter_battle_none_alias_waits_for_an_entity_entry() {
    assert_eq!(
        parse(55, "None", &[]),
        Some(ParsedConditionKind::None(NoneMode::EnterBattle))
    );
    assert_eq!(
        find_key(55, "None").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::EntityEntered,
            phase: None,
        })
    );
}

#[test]
fn multi_hp_segment_is_a_predicate_not_a_second_trigger() {
    assert_eq!(
        parse(510, "MultiHpXIn", &["2".into()]),
        Some(ParsedConditionKind::MultiHpSegment(2))
    );
    assert_eq!(
        find_key(510, "MultiHpXIn").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
}

#[test]
fn round_start_has_buff_18101_routes_at_priority_101_and_compiles_119401131() {
    use crate::engine::manager::buff::BuffStatus;

    assert_eq!(
        parse(18101, "HasBuff", &["7".into()]),
        Some(ParsedConditionKind::PrimaryStatusPresent(vec![
            BuffStatus::Shield
        ]))
    );
    assert_eq!(
        parse(18101, "HasBuff", &["1".into(), "5".into()]),
        Some(ParsedConditionKind::PrimaryStatusPresent(vec![
            BuffStatus::StatsUp,
            BuffStatus::PositiveStatus,
        ]))
    );
    assert_eq!(
        parse(18101, "HasBuff", &["1,3,5".into()]),
        Some(ParsedConditionKind::PrimaryStatusPresent(vec![
            BuffStatus::StatsUp,
            BuffStatus::Counter,
            BuffStatus::PositiveStatus,
        ]))
    );
    assert_eq!(parse(18101, "HasBuff", &[]), None);
    assert_eq!(parse(18101, "HasBuff", &["0".into()]), None);
    assert_eq!(parse(18101, "HasBuff", &["99".into()]), None);

    let definition = find_key(18101, "HasBuff").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        }
    );
    assert!(definition.strict_arguments);
    assert!(find_key(18101, "HasBuffId").is_none());

    crate::test_support::init_config();
    let catalog = crate::engine::skill::effect::SkillEffectCatalog::from_roots(
        config::configs::get(),
        [119401131],
        std::iter::empty(),
    );
    assert!(catalog.issues(119401131).is_empty());
    assert_eq!(catalog.get(119401131).unwrap().slots.len(), 1);
}

#[test]
fn round_start_ex_skill_level_expoint_and_buff_type_cap_routes_are_exact() {
    for (opcode, type_name) in [
        (751103, "ExSkillLevel"),
        (89103, "ExpointMoreThan"),
        (536103, "TypeIdBuffCountLessThan"),
    ] {
        let definition = find_key(opcode, type_name).unwrap();
        assert_eq!(
            definition.role,
            ConditionRole::Setup {
                stage: SetupStage::RoundStart,
                priority: 1,
            },
            "opcode {opcode}"
        );
    }

    assert_eq!(
        parse(751103, "ExSkillLevel", &["0".into()]),
        Some(ParsedConditionKind::ExSkillLevels(vec![0]))
    );
    assert_eq!(
        parse(751103, "ExSkillLevel", &["3,4,5".into()]),
        Some(ParsedConditionKind::ExSkillLevels(vec![3, 4, 5]))
    );
    assert_eq!(parse(751103, "ExSkillLevel", &["6".into()]), None);
    assert!(parse(89103, "ExpointMoreThan", &["5".into()]).is_some());
    assert_eq!(
        parse(89103, "ExpointMoreThan", &["5".into()]),
        parse(89210, "ExpointMoreThan", &["5".into()])
    );
    assert!(
        parse(
            536103,
            "TypeIdBuffCountLessThan",
            &["31110201".into(), "3".into()]
        )
        .is_some()
    );
    assert_eq!(
        parse(
            536103,
            "TypeIdBuffCountLessThan",
            &["31110201".into(), "3".into()]
        ),
        parse(
            536208,
            "TypeIdBuffCountLessThan",
            &["31110201".into(), "3".into()]
        )
    );
}
