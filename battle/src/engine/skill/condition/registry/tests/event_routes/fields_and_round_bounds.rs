use super::*;

#[test]
fn rejected_buff_gate_is_an_exact_transaction_trigger() {
    let definition = find_key(64208, "HasRejectBuffId").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::BuffRejected,
            phase: None,
        }
    );
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        parse(64208, "HasRejectBuffId", &["4007".into()]),
        Some(ParsedConditionKind::RejectedBuffIdOrType(4007))
    );
    assert!(parse(64208, "HasRejectBuffId", &[]).is_none());
    assert!(parse(64208, "HasRejectBuffId", &["0".into()]).is_none());
    assert!(parse(64208, "HasRejectBuffId", &["4007".into(), "1".into()]).is_none());
    assert!(find_key(64208, "HasBuffId").is_none());
}

#[test]
fn regeneration_period_absence_gate_filters_the_source() {
    let definition = find_key(57012, "NoBuffId").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.dependencies.is_empty());
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        parse(57012, "NoBuffId", &["11410091".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![11410091],
        })
    );
}

#[test]
fn riposte_buff_gate_is_an_exact_predicate() {
    let definition = find_key(19205, "HasBuffId").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.dependencies.is_empty());
    assert_eq!(
        definition.behavior_target_order,
        BehaviorTargetOrder::EntityIdentityMap
    );
    assert_eq!(
        parse(19205, "HasBuffId", &["5022".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::ExactPresent,
            buff_ids: vec![5022],
        })
    );
}

#[test]
fn missing_hp_multiplier_is_an_exact_predicate() {
    let definition = find_key(12203, "LostLifePer").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::HpLost]);
    assert_eq!(
        parse(12203, "LostLifePer", &["100".into()]),
        Some(ParsedConditionKind::PerLostHp {
            interval_permille: 100,
        })
    );
}

#[test]
fn hp_lost_ratio_keeps_its_exact_identity() {
    for opcode in [623203, 623204] {
        let definition = find_key(opcode, "HpLostRatio").unwrap();

        assert_eq!(definition.role, ConditionRole::Predicate);
        assert_eq!(definition.dependencies, &[EventKind::HpLost]);
        assert_eq!(
            parse(opcode, "HpLostRatio", &["100".into()]),
            Some(ParsedConditionKind::PerLostHp {
                interval_permille: 100,
            })
        );
        assert_eq!(parse(opcode, "LostLifePer", &["100".into()]), None);
        assert_eq!(parse(opcode, "HpLostRatio", &["0".into()]), None);
        assert_eq!(parse(opcode, "HpLostRatio", &["-100".into()]), None);
        assert_eq!(
            parse(opcode, "HpLostRatio", &["100".into(), "1".into()]),
            None
        );
    }
    assert_eq!(
        find_key(623203, "HpLostRatio").and_then(|definition| definition.attack_modifier_side),
        None
    );
    assert_eq!(
        find_key(623204, "HpLostRatio").and_then(|definition| definition.attack_modifier_side),
        Some(AttackModifierSide::IncomingTarget)
    );
}

#[test]
fn before_ap_resolution_keeps_its_exact_event_and_queue_preparation_roles() {
    let definition = find_key(107, "None").unwrap();

    assert_eq!(
        parse(107, "None", &[]),
        Some(ParsedConditionKind::None(NoneMode::BeforeApResolve))
    );
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::ActionQueueCommitted,
            phase: None,
        }
    );
    assert_eq!(
        definition.companion_setup,
        &[(SetupStage::GeneratedCard, 0)]
    );
    assert_eq!(
        parse(1061, "None", &[]),
        Some(ParsedConditionKind::None(NoneMode::ActionQueueCommitted))
    );
    assert_eq!(
        find_key(1061, "None").map(|definition| definition.reaction_frame_scope),
        Some(ReactionFrameScope::Independent)
    );
}

#[test]
fn conduit_group_selection_conditions_run_when_the_action_queue_is_committed() {
    for (opcode, type_name, args, expected) in [
        (
            19107,
            "HasBuffId",
            vec!["31450121".into()],
            ParsedConditionKind::BuffId {
                mode: crate::engine::skill::condition::buff::BuffConditionMode::Present,
                buff_ids: vec![31450121],
            },
        ),
        (
            794107,
            "DeviceSkillIndex",
            vec!["2".into()],
            ParsedConditionKind::ConduitSkillGroup { group: 2 },
        ),
    ] {
        let definition = find_key(opcode, type_name).unwrap();

        assert_eq!(parse(opcode, type_name, &args), Some(expected));
        assert_eq!(
            definition.role,
            ConditionRole::Trigger {
                event: EventKind::ActionQueueCommitted,
                phase: None,
            }
        );
    }
}

#[test]
fn lethal_injury_add_buff_condition_owns_the_pre_damage_skill_phase() {
    assert_eq!(
        parse(205, "None", &[]),
        Some(ParsedConditionKind::None(NoneMode::SkillActionStart))
    );
    assert_eq!(
        find_key(205, "None").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Damage),
        })
    );
    assert!(find_key(205, "HasBuffId").is_none());
}

#[test]
fn after_attack_opcode_uses_the_skills_own_after_hit_phase() {
    assert_eq!(
        find_key(402, "None").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
}

#[test]
fn burn_overflow_keys_keep_their_exact_skill_phases() {
    for (opcode, phase) in [
        (564203, SkillPhase::Immediate),
        (564210, SkillPhase::AfterHit),
    ] {
        assert_eq!(
            find_key(opcode, "BurnOverflow").map(|definition| definition.role),
            Some(ConditionRole::Trigger {
                event: EventKind::SkillAction,
                phase: Some(phase),
            })
        );
    }
}

#[test]
fn static_buff_gate_opcodes_have_distinct_setup_stages() {
    for (opcode, stage) in [(19103, SetupStage::BuffGate), (19104, SetupStage::BuffSync)] {
        let definition = find_key(opcode, "HasBuffId").unwrap();
        assert_eq!(definition.role, ConditionRole::Setup { stage, priority: 0 });
        assert!(definition.dependencies.is_empty());
    }
    assert_eq!(
        find_key(19104, "HasBuffId").map(|definition| definition.setup_frame_scope),
        Some(SetupFrameScope::Entity)
    );
    assert_eq!(
        find_key(19104, "HasBuffId").map(|definition| definition.defender_setup_after_power_clear),
        Some(true)
    );
}

#[test]
fn round_start_field_presence_keeps_its_exact_key_and_route() {
    let definition = find_key(542103, "InMagicCircleId").unwrap();

    assert_eq!(
        parse(542103, "InMagicCircleId", &["30003".into()]),
        Some(ParsedConditionKind::InMagicCircleId(vec![30003]))
    );
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        }
    );
    assert!(find_key(542103, "NotInMagicCircleId").is_none());
}

#[test]
fn post_ultimate_field_absence_uses_the_immediate_skill_action_route() {
    let definition = find_key(544203, "NotInMagicCircleId").unwrap();

    assert_eq!(
        parse(544203, "NotInMagicCircleId", &["42001".into()]),
        Some(ParsedConditionKind::NotInMagicCircleId(vec![42001]))
    );
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert!(find_key(544203, "InMagicCircleId").is_none());
}

#[test]
fn field_presence_modifier_keeps_its_exact_immediate_route() {
    let definition = find_key(542903, "InMagicCircleId").unwrap();

    assert_eq!(
        parse(542903, "InMagicCircleId", &["40002".into()]),
        Some(ParsedConditionKind::InMagicCircleId(vec![40002]))
    );
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert!(find_key(542903, "NotInMagicCircleId").is_none());
}

#[test]
fn after_damage_field_presence_uses_the_after_damage_skill_action_route() {
    let definition = find_key(542208, "InMagicCircleId").unwrap();

    assert_eq!(
        parse(542208, "InMagicCircleId", &["100031".into()]),
        Some(ParsedConditionKind::InMagicCircleId(vec![100031]))
    );
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert!(find_key(542208, "NotInMagicCircleId").is_none());
}

#[test]
fn allied_action_field_presence_is_a_single_array_predicate() {
    let definition = find_key(542212, "InMagicCircleId").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::AllyAction]);
    assert_eq!(
        parse(542212, "InMagicCircleId", &["30003".into()]),
        Some(ParsedConditionKind::InActiveMagicCircle(30003))
    );
    for args in [
        vec![],
        vec!["0".into()],
        vec!["30003,30004".into()],
        vec!["30003".into(), "30004".into()],
    ] {
        assert_eq!(parse(542212, "InMagicCircleId", &args), None);
    }
}

#[test]
fn static_team_battle_tag_threshold_runs_on_enter_fight() {
    assert_eq!(
        find_key(762005, "BattleTagNum").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::EnterFight,
            priority: 0,
        })
    );
    assert_eq!(
        parse(
            762005,
            "BattleTagNum",
            &["113".into(), "3".into(), "1".into()]
        ),
        Some(ParsedConditionKind::BattleTagCount {
            tag_id: 113,
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
    assert!(parse(762005, "Other", &["113".into(), "3".into(), "1".into()]).is_none());
    assert_eq!(
        find_key(762103, "BattleTagNum").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        })
    );
}

#[test]
fn opening_battle_tag_threshold_runs_at_battle_start() {
    let definition = find_key(762021, "BattleTagNum").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::BattleStart,
            priority: 0,
        }
    );
}

#[test]
fn queue_battle_tag_reaction_shows_its_cast_under_a_shared_root() {
    let definition = find_key(10211061, "BattleTagCheck").unwrap();

    assert!(definition.shows_empty_cast);
    assert_eq!(
        definition.reaction_frame_scope,
        ReactionFrameScope::SharedIndependent
    );
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::ActionQueueSubmitted,
            phase: None,
        }
    );
}

#[test]
fn action_queue_committed_none_runs_under_a_shared_independent_root() {
    let definition = find_key(107, "None").unwrap();

    assert_eq!(
        definition.reaction_frame_scope,
        ReactionFrameScope::SharedIndependent
    );
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::ActionQueueCommitted,
            phase: None,
        }
    );
}

#[test]
fn received_hit_battle_tag_gate_checks_the_attacker_after_the_shared_hit() {
    let definition = find_key(1021209, "BattleTagCheck").unwrap();

    assert_eq!(
        parse(1021209, "BattleTagCheck", &["131".into()]),
        Some(ParsedConditionKind::TargetBattleTag(131))
    );
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::TargetAttacked]);
    assert_eq!(
        definition.reaction_timing.resolve(Default::default()),
        ReactionTiming::AfterSharedHit
    );
}

#[test]
fn next_round_buff_gate_runs_after_round_start() {
    let definition = find_key(19105, "HasBuffId").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::AfterRoundStart,
            priority: 0,
        }
    );
    assert_eq!(
        parse(19105, "HasBuffId", &["31490004".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![31490004],
        })
    );
}

#[test]
fn round_start_buff_type_threshold_runs_after_duration() {
    let definition = find_key(51104, "HasTypeIdBuffMoreThan").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 4,
        }
    );
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
}

#[test]
fn round_start_condition_buff_type_threshold_keeps_its_exact_lane() {
    assert_eq!(
        parse(
            51102,
            "HasTypeIdBuffMoreThan",
            &["30530102".into(), "5".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![30530102],
            compare: super::super::super::super::ConditionCompare::GreaterThanOrEqual,
            threshold: 5,
        })
    );
    assert_eq!(
        find_key(51102, "HasTypeIdBuffMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        })
    );
    assert!(find_key(51102, "TypeIdBuffCountMoreThan").is_none());
}

#[test]
fn round_start_buff_type_threshold_keeps_its_entity_lane() {
    assert_eq!(
        parse(
            51103,
            "HasTypeIdBuffMoreThan",
            &["30530102".into(), "5".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![30530102],
            compare: super::super::super::super::ConditionCompare::GreaterThanOrEqual,
            threshold: 5,
        })
    );
    let definition = find_key(51103, "HasTypeIdBuffMoreThan").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        }
    );
    assert_eq!(definition.setup_frame_scope, SetupFrameScope::Entity);
    assert!(find_key(51103, "TypeIdBuffCountMoreThan").is_none());
}

#[test]
fn round_start_unconditional_condition_keeps_its_entity_frame() {
    let definition = find_key(103, "None").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 1,
        }
    );
    assert_eq!(definition.setup_frame_scope, SetupFrameScope::Entity);
}

#[test]
fn small_round_end_buff_type_threshold_keeps_its_exact_route() {
    assert_eq!(
        parse(
            51301,
            "HasTypeIdBuffMoreThan",
            &["116330004".into(), "3".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![116330004],
            compare: super::super::super::super::ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
    assert_eq!(
        find_key(51301, "HasTypeIdBuffMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        })
    );
}

#[test]
fn round_end_buff_type_threshold_keeps_its_exact_route() {
    let definition = find_key(51302, "HasTypeIdBuffMoreThan").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        }
    );
}
