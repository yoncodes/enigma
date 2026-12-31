use super::*;

#[test]
fn resource_change_reactions_use_their_exact_publication_phase() {
    assert_eq!(
        parse(40, "LostExPoint", &["0".into()]),
        Some(ParsedConditionKind::ExPointLost)
    );
    assert_eq!(
        find_key(40, "LostExPoint").map(|definition| definition.publication),
        Some(PublicationPhase::AfterPublish)
    );
    assert_eq!(
        parse(566, "PowerUseAddBuff", &["2".into()]),
        Some(ParsedConditionKind::PowerUseAddBuff { threshold: 2 })
    );
    assert_eq!(
        find_key(566, "PowerUseAddBuff").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::EurekaChanged,
            phase: None,
        })
    );
    assert_eq!(
        find_key(566, "PowerUseAddBuff").map(|definition| definition.publication),
        Some(PublicationPhase::AfterPublish)
    );
    assert_eq!(
        find_key(566, "PowerUseAddBuff")
            .map(|definition| definition.reaction_timing.resolve(Default::default())),
        Some(ReactionTiming::AfterSkill)
    );
    assert_eq!(
        find_key(566, "PowerUseAddBuff").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
    assert_eq!(
        find_key(660008, "PerDecrExPoint").map(|definition| definition.publication),
        Some(PublicationPhase::BeforePublish)
    );
    assert_eq!(
        find_key(579018, "ExPointIncrChange").map(|definition| definition.publication),
        Some(PublicationPhase::BeforePublish)
    );
    assert_eq!(
        find_key(579023, "ExPointIncrChange").map(|definition| definition.publication),
        Some(PublicationPhase::BeforePublish)
    );
    for opcode in [579018, 579023] {
        assert_eq!(
            find_key(opcode, "ExPointIncrChange")
                .map(|definition| definition.reaction_frame_target),
            Some(ReactionFrameTarget::Owner)
        );
    }
    assert_eq!(
        parse(579018, "ExPointIncrChange", &["1".into(), "0".into()]),
        Some(ParsedConditionKind::ExPointIncrChange {
            threshold: 1,
            kind: 0,
            scope: crate::engine::skill::condition::parse::ExPointIncreaseScope::SelfOnly,
        })
    );
    assert_eq!(
        parse(579023, "ExPointIncrChange", &["1".into(), "0".into()]),
        Some(ParsedConditionKind::ExPointIncrChange {
            threshold: 1,
            kind: 0,
            scope: crate::engine::skill::condition::parse::ExPointIncreaseScope::OtherAlly,
        })
    );
}

#[test]
fn conduit_cost_uses_its_exact_activation_subscription() {
    for (opcode, scope, role, observer, frame_scope, frame_target) in [
        (
            788210,
            crate::engine::skill::condition::parse::ConduitActivationScope::Owner,
            ConditionRole::Trigger {
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::AfterHit),
            },
            SkillActionObserver::Team,
            ReactionFrameScope::Causing,
            ReactionFrameTarget::Owner,
        ),
        (
            788212,
            crate::engine::skill::condition::parse::ConduitActivationScope::Team,
            ConditionRole::Trigger {
                event: EventKind::AllyAction,
                phase: None,
            },
            SkillActionObserver::Actor,
            ReactionFrameScope::Subscriber,
            ReactionFrameTarget::CausingFrame,
        ),
    ] {
        assert_eq!(
            parse(opcode, "PerDeviceCurrCost", &["1".into()]),
            Some(ParsedConditionKind::PerConduitCurrentCost {
                threshold: 1,
                scope,
            })
        );
        let definition = find_key(opcode, "PerDeviceCurrCost").unwrap();
        assert_eq!(definition.role, role);
        assert_eq!(definition.skill_action_observer, observer);
        assert_eq!(definition.publication, PublicationPhase::AfterPublish);
        assert_eq!(
            definition.reaction_timing.resolve(Default::default()),
            ReactionTiming::Immediate
        );
        assert_eq!(definition.reaction_frame_target, frame_target);
        assert_eq!(definition.reaction_frame_scope, frame_scope);
    }
    assert_eq!(parse(788212, "PerDeviceCurrCost", &[]), None);
    assert!(find_key(788211, "PerDeviceCurrCost").is_none());
}

#[test]
fn use_device_skill_runs_after_device_cast_damage() {
    assert_eq!(
        parse(792208, "UseDeviceSkill", &[]),
        Some(ParsedConditionKind::DeviceCast)
    );
    assert_eq!(parse(792208, "UseDeviceSkill", &["1".into()]), None);
    let definition = find_key(792208, "UseDeviceSkill").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert_eq!(
        definition.reaction_frame_target,
        ReactionFrameTarget::CausingFrame
    );
    assert!(find_key(792208, "PerDeviceCurrCost").is_none());
}

#[test]
fn conduit_counter_uses_its_exact_routes() {
    assert_eq!(
        parse(
            786203,
            "PerDeviceCounter",
            &["1".into(), "1".into(), "20".into()],
        ),
        Some(ParsedConditionKind::PerConduitCounter {
            kind: ConduitCounterKind::EnergyAccumulation,
            divisor: 1,
            max_count: 20,
        })
    );
    assert_eq!(
        parse(
            786203,
            "PerDeviceCounter",
            &["2".into(), "1".into(), "20".into()],
        ),
        Some(ParsedConditionKind::PerConduitCounter {
            kind: ConduitCounterKind::Activation,
            divisor: 1,
            max_count: 20,
        })
    );
    for args in [
        vec![],
        vec!["1".into(), "1".into()],
        vec!["3".into(), "1".into(), "20".into()],
        vec!["1".into(), "0".into(), "20".into()],
        vec!["1".into(), "1".into(), "0".into()],
    ] {
        assert_eq!(parse(786203, "PerDeviceCounter", &args), None);
    }
    let definition = find_key(786203, "PerDeviceCounter").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::ConduitActivated]);
    let definition = find_key(786303, "PerDeviceCounter").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        }
    );
    assert!(definition.dependencies.is_empty());
    assert!(find_key(786203, "PerDeviceCurrCost").is_none());
}

#[test]
fn conduit_meter_and_group_conditions_keep_their_setup_stages() {
    assert_eq!(
        parse(787105, "DeviceExPoint", &["1".into(), "100".into()]),
        Some(ParsedConditionKind::ConduitExPoint {
            compare_code: 1,
            threshold: 100,
        })
    );
    assert_eq!(
        parse(794103, "DeviceSkillIndex", &["3".into()]),
        Some(ParsedConditionKind::ConduitSkillGroup { group: 3 })
    );
    assert_eq!(
        find_key(787105, "DeviceExPoint").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::AfterRoundStart,
            priority: 0,
        })
    );
    for key in [(787103, "DeviceExPoint"), (794103, "DeviceSkillIndex")] {
        assert_eq!(
            find_key(key.0, key.1).map(|definition| definition.role),
            Some(ConditionRole::Setup {
                stage: SetupStage::RoundStart,
                priority: 1,
            })
        );
    }
}

#[test]
fn actor_post_hit_filter_runs_after_the_source_skill() {
    let definition = find_key(34210, "UseSkillEffectTag").unwrap();

    assert_eq!(
        parse(34210, "UseSkillEffectTag", &["1".into(), "2".into()]),
        Some(ParsedConditionKind::ActiveSkillEffectTag(vec![1, 2]))
    );
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::HitPassives),
        }
    );
    assert_eq!(definition.publication, PublicationPhase::BeforePublish);
    assert_eq!(
        definition.reaction_timing.resolve(Default::default()),
        ReactionTiming::AfterSkill
    );
    assert_eq!(
        definition.reaction_frame_target,
        ReactionFrameTarget::CausingFrame
    );
}

#[test]
fn incantation_rank_keeps_the_actor_post_hit_lane() {
    for rank in [2, 3] {
        assert_eq!(
            parse(6210, "UseSkillStar", &[rank.to_string()]),
            Some(ParsedConditionKind::UseSkillRank(vec![rank]))
        );
    }
    for args in [
        vec![],
        vec!["1".into()],
        vec!["4".into()],
        vec!["2,3".into()],
        vec!["2".into(), "3".into()],
    ] {
        assert_eq!(parse(6210, "UseSkillStar", &args), None);
    }
    let definition = find_key(6210, "UseSkillStar").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::HitPassives),
        }
    );
    assert_eq!(definition.publication, PublicationPhase::BeforePublish);
    assert_eq!(
        definition.reaction_timing.resolve(Default::default()),
        ReactionTiming::AfterSkill
    );
    assert_eq!(
        definition.reaction_frame_target,
        ReactionFrameTarget::CausingFrame
    );
}

#[test]
fn post_hit_specific_skill_is_a_filter_with_an_event_dependency() {
    let definition = find_key(66210, "UseSpecificSkill").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::SkillAction]);
}

#[test]
fn received_hit_skill_rank_is_an_exact_target_attacked_filter() {
    let definition = find_key(66209, "UseSpecificSkill").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::TargetAttacked]);
    assert_eq!(
        parse(66209, "UseSpecificSkill", &["5".into(), "3".into()]),
        Some(ParsedConditionKind::ReceivedSpecificSkill { group: 5, rank: 3 })
    );
}

#[test]
fn round_start_condition_buff_type_threshold_keeps_its_exact_route() {
    assert_eq!(
        parse(
            535102,
            "TypeIdBuffCountMoreThan",
            &["7253502".into(), "4".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![7_253_502],
            compare: crate::engine::skill::condition::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 4,
        })
    );
    assert_eq!(
        find_key(535102, "TypeIdBuffCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        })
    );
    assert!(find_key(535102, "HasTypeIdBuffMoreThan").is_none());
}

#[test]
fn round_start_buff_type_thresholds_keep_their_exact_late_lanes() {
    assert_eq!(
        parse(
            535104,
            "TypeIdBuffCountMoreThan",
            &["4150001".into(), "30".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![4_150_001],
            compare: crate::engine::skill::condition::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 30,
        })
    );
    assert_eq!(
        find_key(535104, "TypeIdBuffCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartLate,
            priority: 0,
        })
    );
    assert_eq!(
        parse(
            537104,
            "HasTypeIdBuffTotalCountMoreThan",
            &["109390001".into(), "6".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![109_390_001],
            compare: crate::engine::skill::condition::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 6,
        })
    );
    assert_eq!(
        find_key(537104, "HasTypeIdBuffTotalCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartLate,
            priority: 0,
        })
    );
    assert_eq!(
        find_key(537104, "HasTypeIdBuffTotalCountMoreThan")
            .map(|definition| definition.defender_setup_after_power_clear),
        Some(true)
    );
}

#[test]
fn round_start_allies_buff_type_gate_keeps_its_exact_lane() {
    assert_eq!(
        parse(
            550102,
            "AllInBuffByTypeId",
            &["117373041".into(), "1".into()]
        ),
        Some(ParsedConditionKind::AllTargetBuffTypeCount {
            type_ids: vec![117373041],
            threshold: 1,
        })
    );
    assert_eq!(
        find_key(550102, "AllInBuffByTypeId").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        })
    );
}

#[test]
fn round_start_team_buff_layers_keep_their_exact_payload_order() {
    for (opcode, stage, priority) in [
        (513101, SetupStage::RoundStartCondition, 101),
        (513102, SetupStage::RoundStartCondition, 102),
        (513106, SetupStage::CardSetup, 0),
    ] {
        assert_eq!(
            parse(
                opcode,
                "SelfTeamHasBuffTypeLayerMoreThan",
                &["6".into(), "117373041".into()]
            ),
            Some(ParsedConditionKind::BuffTypeCount {
                type_ids: vec![117373041],
                compare:
                    crate::engine::skill::condition::parse::ConditionCompare::GreaterThanOrEqual,
                threshold: 6,
            })
        );
        assert_eq!(
            find_key(opcode, "SelfTeamHasBuffTypeLayerMoreThan").map(|definition| definition.role),
            Some(ConditionRole::Setup { stage, priority })
        );
    }
}

#[test]
fn late_round_start_team_buff_ceiling_keeps_its_exact_lane() {
    assert_eq!(
        parse(
            514104,
            "SelfTeamHasBuffTypeLayerLessThan",
            &["180".into(), "900005101".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![900005101],
            compare: crate::engine::skill::condition::parse::ConditionCompare::LessThanOrEqual,
            threshold: 180,
        })
    );
    assert_eq!(
        find_key(514104, "SelfTeamHasBuffTypeLayerLessThan").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartLate,
            priority: 0,
        })
    );
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["x".into(), "900005101".into()],
        vec!["-1".into(), "900005101".into()],
        vec!["0".into(), "0".into()],
        vec!["0".into(), "2190002,6200524".into()],
        vec!["0".into(), "2190002".into(), "1".into()],
    ] {
        assert_eq!(
            parse(514104, "SelfTeamHasBuffTypeLayerLessThan", &invalid),
            None
        );
    }
}
