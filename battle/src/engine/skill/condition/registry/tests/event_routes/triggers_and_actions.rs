use super::*;

#[test]
fn round_end_status_check_runs_after_settlement() {
    assert_eq!(
        parse(18304, "HasBuff", &["3,7".into()]),
        Some(ParsedConditionKind::PrimaryStatusPresent(vec![
            crate::engine::manager::buff::BuffStatus::Counter,
            crate::engine::manager::buff::BuffStatus::Shield,
        ]))
    );
    let definition = find_key(18304, "HasBuff").unwrap();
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
fn round_end_indicator_threshold_keeps_its_exact_route() {
    assert_eq!(
        parse(98306, "IndicatorNum", &["3713".into(), "15".into()]),
        Some(ParsedConditionKind::IndicatorAtLeast {
            indicator_id: 3713,
            threshold: 15,
        })
    );
    assert_eq!(
        find_key(98306, "IndicatorNum").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEnd,
            phase: None,
        })
    );
    assert!(find_key(98306, "Other").is_none());
}

#[test]
fn dream_visit_threshold_runs_during_entity_settlement() {
    let definition = find_key(51303, "HasTypeIdBuffMoreThan").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndEntitySettlement,
            phase: None,
        }
    );
}

#[test]
fn dreamscape_active_skill_condition_runs_after_hit() {
    let definition = find_key(502210, "ActiveUseSkill").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
}

#[test]
fn immediate_buff_type_threshold_observes_add_and_update() {
    let definition = find_key(51213999, "HasTypeIdBuffMoreThan").unwrap();
    assert_eq!(
        definition.dependencies,
        &[EventKind::BuffAdded, EventKind::BuffChanged][..]
    );
    assert_eq!(
        definition.reaction_frame_target,
        ReactionFrameTarget::CausingFrame
    );
}

#[test]
fn late_ally_action_buff_type_threshold_uses_exact_key_and_metadata() {
    let definition = find_key(51212999, "HasTypeIdBuffMoreThan").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        }
    );
    assert_eq!(
        definition.reaction_timing,
        ReactionTimingPolicy::Fixed(ReactionTiming::LateAllyAction)
    );
    assert_eq!(definition.skill_action_observer, SkillActionObserver::Team);
    assert_eq!(
        definition.reaction_frame_target,
        ReactionFrameTarget::CausingFrame
    );
    assert!(definition.dependencies.is_empty());
    assert_eq!(
        parse(
            51212999,
            "HasTypeIdBuffMoreThan",
            &["303052011".into(), "3".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![303052011],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
    assert!(find_key(51212999, "HasBuffId").is_none());
}

#[test]
fn buff_presence_action_opcodes_keep_their_exact_phases() {
    for (opcode, type_name, phase) in [
        (19203, "HasBuffId", SkillPhase::Immediate),
        (19901, "HasBuffId", SkillPhase::Immediate),
        (19208, "HasBuffId", SkillPhase::AfterDamage),
        (57208, "NoBuffId", SkillPhase::AfterDamage),
    ] {
        let definition = find_key(opcode, type_name).unwrap();
        assert_eq!(
            definition.role,
            ConditionRole::Trigger {
                event: EventKind::SkillAction,
                phase: Some(phase),
            }
        );
        assert!(definition.dependencies.is_empty());
        assert_eq!(
            definition.behavior_target_order,
            BehaviorTargetOrder::EntityIdentityMap
        );
    }
}

#[test]
fn post_hit_buff_presence_conditions_are_filters_with_event_dependencies() {
    for (opcode, type_name, expected_phase) in [
        (19210, "HasBuffId", Some(SkillPhase::AfterHit)),
        (56210, "NoBuff", None),
        (57210, "NoBuffId", None),
    ] {
        let definition = find_key(opcode, type_name).unwrap();
        assert_eq!(definition.role, ConditionRole::Predicate);
        assert_eq!(definition.dependencies, &[EventKind::SkillAction]);
        assert_eq!(definition.dependency_phase, expected_phase);
        assert!(definition.filters_behavior_targets);
    }
    assert_eq!(
        parse(56210, "NoBuff", &["7".into()]),
        Some(ParsedConditionKind::PrimaryStatusAbsent(vec![
            crate::engine::manager::buff::BuffStatus::Shield
        ]))
    );
    assert!(parse(56210, "NoBuff", &["99".into()]).is_none());
}

#[test]
fn per_ex_point_reads_the_action_start_resource() {
    assert_eq!(
        find_key(58201, "PerExPoint").unwrap().read_timing,
        ConditionReadTiming::ActionStart
    );
}

#[test]
fn genesis_critical_branch_uses_exact_static_buff_predicates() {
    for (opcode, type_name) in [(192081, "HasBuffId"), (572081, "NoBuffId")] {
        let definition = find_key(opcode, type_name).unwrap();
        assert_eq!(definition.role, ConditionRole::Predicate);
        assert_eq!(definition.dependencies, &[EventKind::SkillAction]);
        assert_eq!(
            definition.dependency_phase,
            Some(SkillPhase::AdditionalDamage)
        );
        assert!(definition.filters_behavior_targets);
    }
}

#[test]
fn lethal_injury_skill_rate_gate_has_its_own_immediate_route() {
    let definition = find_key(51201, "HasTypeIdBuffMoreThan").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert_eq!(definition.read_timing, ConditionReadTiming::ActionStart);
    assert_eq!(
        find_key(51203, "HasTypeIdBuffMoreThan")
            .unwrap()
            .read_timing,
        ConditionReadTiming::Current
    );
    assert!(find_key(51201, "HasBuffId").is_none());

    let less_than = find_key(82201, "HasTypeIdBuffLessThan").unwrap();
    assert_eq!(
        less_than.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert_eq!(less_than.read_timing, ConditionReadTiming::ActionStart);
    assert!(find_key(82201, "HasTypeIdBuffMoreThan").is_none());
}

#[test]
fn conduit_attack_count_threshold_runs_after_hit() {
    let definition = find_key(51210, "HasTypeIdBuffMoreThan").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert_eq!(
        parse(
            51210,
            "HasTypeIdBuffMoreThan",
            &["31490008".into(), "3".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![31490008],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
}

#[test]
fn maximum_buff_layer_gate_is_an_exact_inline_predicate() {
    let definition = find_key(51212, "HasTypeIdBuffMoreThan").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.dependencies.is_empty());
    assert_eq!(
        parse(
            51212,
            "HasTypeIdBuffMoreThan",
            &["30830161".into(), "12".into()]
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![30830161],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 12,
        })
    );
    assert!(find_key(51212, "TypeIdBuffCountMoreThan").is_none());
}

#[test]
fn own_ultimate_use_fires_before_the_ultimate_damages() {
    assert_eq!(
        parse(25201, "UseExSkill", &[]),
        Some(ParsedConditionKind::ActionUltimate)
    );
    assert_eq!(
        find_key(25201, "UseExSkill").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        })
    );
}

#[test]
fn paper_heron_ultimate_slot_uses_the_existing_immediate_route() {
    assert_eq!(
        parse(25203, "UseExSkill", &[]),
        Some(ParsedConditionKind::UseExSkill { slot: 0 })
    );
    assert_eq!(
        parse(25203, "UseExSkill", &["3".into()]),
        Some(ParsedConditionKind::UseExSkill { slot: 3 })
    );
    assert_eq!(
        parse(25203, "UseExSkill", &["2".into()]),
        Some(ParsedConditionKind::UseExSkill { slot: 2 })
    );
    assert!(parse(25203, "UseExSkill", &["3".into(), "4".into()]).is_none());
    assert_eq!(
        find_key(25203, "UseExSkill").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        })
    );
    assert!(parse(25201, "UseExSkill", &["3".into()]).is_none());
}

#[test]
fn trigger_families_reject_unconfigured_ids_and_wrong_types() {
    assert_eq!(
        parse(741402, "TriggerTypeBullet", &[]),
        Some(ParsedConditionKind::BuffFeatureTriggered { act_id: 827 })
    );
    assert!(parse(741999, "TriggerTypeBullet", &[]).is_none());
    assert!(parse(25210, "BeAttacked", &[]).is_none());
    assert_eq!(
        find_key(25210, "UseExSkill").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
    assert_eq!(
        find_key(22213, "BeAttacked").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
    assert_eq!(
        find_key(22213, "BeAttacked").map(|definition| (
            definition.skill_action_observer,
            definition.skill_action_trigger,
        )),
        Some((
            SkillActionObserver::OpposingTeam,
            SkillActionTriggerPolicy::AttackOnly,
        ))
    );
    assert_eq!(
        find_key(22213, "BeAttacked").map(|definition| definition.publication),
        Some(PublicationPhase::AfterPublish)
    );
    assert_eq!(
        find_key(22213, "BeAttacked")
            .map(|definition| definition.reaction_timing.resolve(Default::default())),
        Some(ReactionTiming::AfterHitObservers)
    );
    assert_eq!(
        find_key(1001212, "Assassinate").map(|definition| {
            (
                definition.role,
                definition.skill_action_observer,
                definition.reaction_frame_target,
            )
        }),
        Some((
            ConditionRole::Trigger {
                event: EventKind::AllyAction,
                phase: None,
            },
            SkillActionObserver::Team,
            ReactionFrameTarget::CausingFrame,
        ))
    );
    assert_eq!(
        find_key(1000212, "TeamContainHero").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
}

#[test]
fn unregistered_family_parsers_do_not_bypass_exact_lookup() {
    for (opcode, type_name, args) in [
        (45, "HeroRoundInterval", vec!["1".into()]),
        (19999, "HasBuffId", vec!["101".into()]),
        (51, "HasTypeIdBuffMoreThan", vec!["101".into(), "1".into()]),
        (6201, "UseSkillStar", vec!["2".into()]),
        (616208, "TeammateAliveNumNoSp", vec!["2".into()]),
    ] {
        assert!(parse(opcode, type_name, &args).is_none());
    }
    assert_eq!(
        parse(45102, "HeroRoundInterval", &["2".into(), "3".into()]),
        Some(ParsedConditionKind::HeroRoundInterval {
            start_round: 3,
            period: 2,
        })
    );
    assert_eq!(parse(45102, "HeroRoundInterval", &["1".into()]), None);
}

#[test]
fn emitter_skill_condition_keeps_its_filtered_action_trigger() {
    assert_eq!(
        parse(903, "None", &[]),
        Some(ParsedConditionKind::None(NoneMode::EmitterSkillAction))
    );
    let definition = find_key(903, "None").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }
    );
}

#[test]
fn teammate_count_keeps_its_after_damage_route() {
    assert_eq!(
        parse(73208, "TeammateAliveNum", &["3".into()]),
        Some(ParsedConditionKind::EntityCount {
            scope: super::super::super::parse::EntityCountScope::AliveOtherTeammates,
            compare: ConditionCompare::Equal,
            count: 3,
        })
    );
    assert_eq!(
        find_key(73208, "TeammateAliveNum").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        })
    );
}

#[test]
fn teammate_count_keeps_its_after_hit_route() {
    for count in 0..=3 {
        assert!(matches!(
            parse(73210, "TeammateAliveNum", &[count.to_string()]),
            Some(ParsedConditionKind::EntityCount {
                scope: super::super::super::parse::EntityCountScope::AliveOtherTeammates,
                compare: ConditionCompare::Equal,
                count: parsed,
            }) if parsed == count
        ));
    }
    assert_eq!(
        find_key(73210, "TeammateAliveNum").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
}

#[test]
fn enemy_active_use_marks_the_acting_enemy_as_its_latest_holder() {
    let definition = find_key(502213, "ActiveUseSkill").unwrap();

    assert_eq!(
        parse(502213, "ActiveUseSkill", &["0".into()]),
        Some(ParsedConditionKind::ActiveUseSkillBySource { slot: 0 })
    );
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::HitPassives),
        }
    );
    assert_eq!(
        definition.skill_action_observer,
        SkillActionObserver::OpposingTeam
    );
    assert!(definition.filters_behavior_targets);
    assert_eq!(definition.consequence, ConsequencePolicy::LatestHolderGrant);
    assert_eq!(
        definition.reaction_frame_target,
        ReactionFrameTarget::EventSource
    );
    assert_eq!(
        definition.reaction_timing.resolve(Default::default()),
        ReactionTiming::AfterSkill
    );
}

#[test]
fn after_hit_active_attack_conditions_501402_and_502402_keep_exact_routes() {
    let hurt = find_key(501402, "UseHurtSkill").unwrap();
    let active = find_key(502402, "ActiveUseSkill").unwrap();

    assert_eq!(
        parse(501402, "UseHurtSkill", &[]),
        Some(ParsedConditionKind::UseHurtSkill)
    );
    assert_eq!(
        parse(502402, "ActiveUseSkill", &["0".into()]),
        Some(ParsedConditionKind::ActiveUseSkill {
            slot: 0,
            scope: crate::engine::skill::condition::parse::ActiveUseScope::Action,
        })
    );
    assert_eq!(
        hurt.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert_eq!(
        active.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
}

#[test]
fn conduit_group_condition_publishes_its_cast_in_its_own_frame() {
    let definition = find_key(794107, "DeviceSkillIndex").unwrap();

    assert_eq!(
        definition.reaction_frame_scope,
        ReactionFrameScope::Independent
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
fn attacked_reactions_count_only_skill_hits() {
    for opcode in [209, 211] {
        let definition = find_key(opcode, "None").unwrap();
        assert_eq!(
            definition.role,
            ConditionRole::Trigger {
                event: EventKind::TargetAttacked,
                phase: None,
            }
        );
        assert_eq!(
            definition.reaction_observer_scope,
            ReactionObserverScope::EventTarget
        );
    }
}

#[test]
fn career_check_after_damage_uses_exact_skill_action_phase() {
    let definition = find_key(508208, "CareerCheck").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert!(definition.dependencies.is_empty());
    assert!(!definition.filters_behavior_targets);
    assert!(find_key(508208, "TargetCareer").is_none());
}

#[test]
fn after_hit_status_presence_uses_exact_skill_action_phase() {
    assert_eq!(
        parse(18210, "HasBuff", &["6".into()]),
        Some(ParsedConditionKind::BuffStatusCount {
            status_ids: vec![6],
            compare: super::super::super::super::ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    let definition = find_key(18210, "HasBuff").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert!(definition.filters_behavior_targets);
    assert!(find_key(18210, "HasBuffId").is_none());
}

#[test]
fn after_hit_none_trigger_inherits_originating_skill_targets() {
    let definition = find_key(210, "None").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert_eq!(
        definition.behavior_target_source,
        BehaviorTargetSource::InheritedSkillTargets
    );
}

#[test]
fn act_order_conditions_preserve_their_exact_phases() {
    for (opcode, phase) in [
        (35201, SkillPhase::SourceOpening),
        (35203, SkillPhase::Immediate),
        (35208, SkillPhase::AfterDamage),
        (35210, SkillPhase::AfterHit),
    ] {
        let definition = find_key(opcode, "ActOrder").unwrap();
        assert_eq!(
            definition.role,
            ConditionRole::Trigger {
                event: EventKind::SkillAction,
                phase: Some(phase),
            }
        );
        assert!(find_key(opcode, "ActOrderRange").is_none());
    }
    let range = find_key(718212, "ActOrderRange").unwrap();
    assert_eq!(
        range.role,
        ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        }
    );
    assert!(find_key(718212, "ActOrder").is_none());
}
