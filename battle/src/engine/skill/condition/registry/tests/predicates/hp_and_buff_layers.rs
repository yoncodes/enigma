use super::*;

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
        find_key(302081, "AttackCrit").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AdditionalDamage),
        })
    );
    assert_eq!(
        find_key(302081, "AttackCrit").map(|definition| definition.skill_action_trigger),
        Some(SkillActionTriggerPolicy::Default)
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
        Some(SkillActionTriggerPolicy::AttackOnly)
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
    assert!(find_key(2205, "LifeMore").is_none());
}

#[test]
fn incoming_life_more_gate_keeps_its_exact_modifier_route() {
    let definition = find_key(2204, "LifeMore").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(
        definition.attack_modifier_side,
        Some(super::super::AttackModifierSide::IncomingTarget)
    );
    assert_eq!(
        parse(2204, "LifeMore", &["800".into()]),
        Some(ParsedConditionKind::HpRatioAbove {
            threshold_permille: 800,
        })
    );
    assert!(parse(2204, "LifeMore", &[]).is_none());
    assert!(parse(2204, "LifeMore", &["1001".into()]).is_none());
    assert!(find_key(2204, "LifeLess").is_none());
}

#[test]
fn incoming_status_type_count_gate_keeps_its_exact_modifier_route() {
    let definition = find_key(42204, "HasTypeBuffMoreThan").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(
        definition.attack_modifier_side,
        Some(super::super::AttackModifierSide::IncomingTarget)
    );
    assert_eq!(
        parse(42204, "HasTypeBuffMoreThan", &["3".into(), "6".into()]),
        Some(ParsedConditionKind::VisibleStackedStatusTypeCount {
            status_ids: vec![6],
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
    assert_eq!(
        parse(42204, "HasTypeBuffMoreThan", &["4".into(), "1".into()]),
        Some(ParsedConditionKind::VisibleStackedStatusTypeCount {
            status_ids: vec![1],
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 4,
        })
    );
    assert!(parse(42204, "HasTypeBuffMoreThan", &[]).is_none());
    assert!(find_key(42204, "HasTypeBuffLessThan").is_none());
}

#[test]
fn incoming_lost_life_per_gate_keeps_its_strict_attr_fix_route() {
    let definition = find_key(12204, "LostLifePer").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(
        definition.attack_modifier_side,
        Some(super::super::AttackModifierSide::IncomingTarget)
    );
    assert!(definition.strict_arguments);
    assert_eq!(
        definition.required_behaviors,
        &[crate::engine::skill::behavior::registry::ATTR_FIX_KEY]
    );
    assert_eq!(
        parse(12204, "LostLifePer", &["100".into()]),
        Some(ParsedConditionKind::PerLostHp {
            interval_permille: 100,
        })
    );
    assert_eq!(
        parse(12204, "LostLifePer", &["200".into()]),
        Some(ParsedConditionKind::PerLostHp {
            interval_permille: 200,
        })
    );
    for invalid in [vec![], vec!["0".into()], vec!["900045411".into()]] {
        assert!(parse(12204, "LostLifePer", &invalid).is_none());
    }
    assert!(find_key(12204, "HpLostRatio").is_none());
}

#[test]
fn action_start_lost_life_per_12201_keeps_its_strict_attr_fix_route_and_reads_opening_hp() {
    let definition = find_key(12201, "LostLifePer").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.attack_modifier_side, None);
    assert_eq!(
        definition.read_timing,
        crate::engine::skill::condition::registry::ConditionReadTiming::ActionStart
    );
    assert!(definition.strict_arguments);
    assert_eq!(
        definition.required_behaviors,
        &[crate::engine::skill::behavior::registry::ATTR_FIX_KEY]
    );
    assert_eq!(
        parse(12201, "LostLifePer", &["50".into()]),
        Some(ParsedConditionKind::ActionStartPerLostHp {
            interval_permille: 50,
        })
    );
    assert_eq!(
        parse(12201, "LostLifePer", &["100".into()]),
        Some(ParsedConditionKind::ActionStartPerLostHp {
            interval_permille: 100,
        })
    );
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["1001".into()],
        vec!["50".into(), "1".into()],
    ] {
        assert!(parse(12201, "LostLifePer", &invalid).is_none());
    }
    assert!(find_key(12201, "HpLostRatio").is_none());

    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(7_296),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(12_865),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let condition = crate::engine::skill::condition::ParsedCondition {
        opcode: 12201,
        type_name: "LostLifePer".into(),
        kind: ParsedConditionKind::ActionStartPerLostHp {
            interval_permille: 50,
        },
        raw_args: vec!["50".into()],
    };
    // Current HP (7296/12865 = 43.3% missing) would be 8 stacks, while action-start HP
    // (8106/12865 = 37.0% missing) before an Immediate self-HP-loss yields 7 stacks.
    assert_eq!(
        crate::engine::skill::condition::conditions_fire_count(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(&managers),
            &pool,
            crate::engine::skill::target::TargetContext {
                action_start_hp: Some((8_106, 12_865)),
                ..Default::default()
            },
        ),
        7
    );
    assert_eq!(
        crate::engine::skill::condition::conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&managers),
            &pool,
            crate::engine::skill::target::TargetContext::default(),
        ),
        8
    );
}

#[test]
fn after_hit_life_less_gate_keeps_its_strict_skill_action_route() {
    let definition = find_key(1402, "LifeLess").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert!(definition.strict_arguments);
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        definition.behavior_target_source,
        super::super::BehaviorTargetSource::HitTargets
    );
    assert_eq!(
        definition.skill_action_trigger,
        super::super::SkillActionTriggerPolicy::AttackOnly
    );
    assert_eq!(
        parse(1402, "LifeLess", &["800".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 800,
        })
    );
    assert_eq!(
        parse(1402, "LifeLess", &["300".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 300,
        })
    );
    for invalid in [vec![], vec!["0".into()], vec!["1001".into()]] {
        assert!(parse(1402, "LifeLess", &invalid).is_none());
    }
    assert!(find_key(1402, "LifeMore").is_none());
}

#[test]
fn round_start_condition_life_less_gate_keeps_its_strict_target_filtered_setup_route() {
    let definition = find_key(1100, "LifeLess").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 100,
        }
    );
    assert!(definition.strict_arguments);
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        parse(1100, "LifeLess", &["900".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 900,
        })
    );
    assert_eq!(
        parse(1100, "LifeLess", &["100".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 100,
        })
    );
    for invalid in [vec![], vec!["0".into()], vec!["1001".into()]] {
        assert!(parse(1100, "LifeLess", &invalid).is_none());
    }
    assert!(find_key(1100, "LifeMore").is_none());
}

#[test]
fn target_attacked_no_crit_gate_keeps_its_exact_predicate_route() {
    let definition = find_key(29209, "NoCrit").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::TargetAttacked]);
    assert!(definition.strict_arguments);
    assert_eq!(
        parse(29209, "NoCrit", &[]),
        Some(ParsedConditionKind::NoCrit)
    );
    assert!(parse(29209, "NoCrit", &["1".into()]).is_none());
    assert!(find_key(29209, "AttackCrit").is_none());
}

#[test]
fn source_opening_target_career_gate_keeps_its_exact_predicate_route() {
    let definition = find_key(16201, "TargetCareer").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.dependencies.is_empty());
    assert_eq!(
        parse(16201, "TargetCareer", &["5".into()]),
        Some(ParsedConditionKind::TargetCareer(vec![5]))
    );
    assert_eq!(
        parse(
            16201,
            "TargetCareer",
            &["1".into(), "2".into(), "3".into(), "4".into()]
        ),
        Some(ParsedConditionKind::TargetCareer(vec![1, 2, 3, 4]))
    );
    assert!(parse(16201, "TargetCareer", &[]).is_none());
    assert!(find_key(16201, "CareerCheck").is_none());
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
        find_key(1, "LifeLess").map(|definition| definition.publication),
        Some(crate::engine::event::subscription::PublicationPhase::AfterEachHit)
    );
    assert_eq!(
        find_key(1209, "LifeLess").map(|definition| definition.publication),
        Some(crate::engine::event::subscription::PublicationPhase::AfterPublish)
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
fn small_round_end_life_less_gate_uses_strict_permille_threshold() {
    assert_eq!(
        parse(1301, "LifeLess", &["400".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 400,
        })
    );
    assert_eq!(parse(1301, "LifeLess", &[]), None);
    assert_eq!(parse(1301, "LifeLess", &["0".into()]), None);
    assert_eq!(parse(1301, "LifeLess", &["1000".into()]), None);
    assert_eq!(parse(1301, "LifeLess", &["400".into(), "1".into()]), None);
    let definition = find_key(1301, "LifeLess").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    assert!(definition.strict_arguments);
}

#[test]
fn round_start_hp_gates_keep_their_exact_setup_stages() {
    for (opcode, type_name, stage) in [
        (1104, "LifeLess", SetupStage::RoundStartLate),
        (1105, "LifeLess", SetupStage::AfterRoundStart),
        (2104, "LifeMore", SetupStage::RoundStartLate),
    ] {
        assert_eq!(
            find_key(opcode, type_name)
                .map(|definition| (definition.role, definition.defender_setup_after_power_clear)),
            Some((ConditionRole::Setup { stage, priority: 0 }, true))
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
fn buff_type_equality_504102_and_504301_keep_exact_round_routes() {
    let name = "HasTypeIdBuffEqual";
    assert_eq!(
        parse(504102, name, &["104331113".into(), "1".into()]),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![104331113],
            compare: super::super::super::parse::ConditionCompare::Equal,
            threshold: 1,
        })
    );
    assert_eq!(
        find_key(504102, name).map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        })
    );
    assert_eq!(
        parse(504301, name, &["104331113".into(), "4".into()]),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![104331113],
            compare: super::super::super::parse::ConditionCompare::Equal,
            threshold: 4,
        })
    );
    assert_eq!(
        find_key(504301, name).map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        })
    );
    assert!(parse(504102, name, &["104331113".into(), "0".into()]).is_none());
    assert!(parse(504301, name, &["104331113".into()]).is_none());
}

#[test]
fn type_id_buff_count_535209_routes_to_attacked_skills_on_target_attacked() {
    assert_eq!(
        parse(
            535209,
            "TypeIdBuffCountMoreThan",
            &["119401141".into(), "4".into()],
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![119401141],
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 4,
        })
    );
    let definition = find_key(535209, "TypeIdBuffCountMoreThan").expect("535209 is registered");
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
    assert_eq!(
        definition.reaction_timing,
        ReactionTimingPolicy::Fixed(ReactionTiming::AttackedSkills)
    );
}

#[test]
fn type_id_buff_count_535307_routes_to_round_end_final_settlement() {
    assert_eq!(
        parse(
            535307,
            "TypeIdBuffCountMoreThan",
            &["119401204".into(), "3".into()],
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![119401204],
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
    let definition = find_key(535307, "TypeIdBuffCountMoreThan").expect("535307 is registered");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndFinalSettlement,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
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
    let incoming = find_key(519204, "PerSelfTeamHasBuffTypeLayer").expect("519204 registered");
    assert_eq!(incoming.role, ConditionRole::Predicate);
    assert_eq!(
        incoming.attack_modifier_side,
        Some(crate::engine::skill::condition::registry::AttackModifierSide::IncomingTarget)
    );
    assert_eq!(
        incoming.required_behaviors,
        &[crate::engine::skill::behavior::registry::ATTR_FIX_KEY]
    );
    assert_eq!(
        parse(
            519204,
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
fn attack_modifier_power_compare_keeps_exact_strict_predicate_route() {
    assert_eq!(
        parse(
            180201,
            "PowerCompare",
            &["1".into(), "1".into(), "6".into()]
        ),
        Some(ParsedConditionKind::PowerCompare {
            compare_code: 1,
            power_id: 1,
            threshold: 6,
        })
    );
    assert_eq!(
        parse(
            180201,
            "PowerCompare",
            &["1".into(), "2".into(), "500".into()]
        ),
        Some(ParsedConditionKind::PowerCompare {
            compare_code: 1,
            power_id: 2,
            threshold: 500,
        })
    );
    assert_eq!(
        parse(
            180201,
            "PowerCompare",
            &["2".into(), "6".into(), "2".into()]
        ),
        Some(ParsedConditionKind::PowerCompare {
            compare_code: 2,
            power_id: 6,
            threshold: 2,
        })
    );
    assert_eq!(parse(180201, "PowerCompare", &[]), None);
    assert_eq!(
        parse(
            180201,
            "PowerCompare",
            &["4".into(), "1".into(), "6".into()]
        ),
        None
    );
    assert_eq!(
        parse(
            180201,
            "PowerCompare",
            &["1".into(), "0".into(), "6".into()]
        ),
        None
    );
    assert_eq!(
        parse(
            180201,
            "PowerCompare",
            &["1".into(), "1".into(), "-1".into()]
        ),
        None
    );
    let definition = find_key(180201, "PowerCompare").expect("180201 PowerCompare registered");
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.dependencies.is_empty());
    assert!(definition.strict_arguments);
    assert!(find_key(180201, "PowerCompareOther").is_none());
}

#[test]
fn round_end_has_type_buff_ids_more_than_511301_keeps_exact_strict_route() {
    assert_eq!(
        parse(
            511301,
            "HasTypeBuffIdsMoreThan",
            &["4".into(), "1,3,5".into()]
        ),
        Some(ParsedConditionKind::VisibleBuffStatusTypeCount {
            status_ids: vec![1, 3, 5],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 4,
        })
    );
    assert_eq!(
        parse(
            511301,
            "HasTypeBuffIdsMoreThan",
            &["2".into(), "2,6".into()]
        ),
        Some(ParsedConditionKind::VisibleBuffStatusTypeCount {
            status_ids: vec![2, 6],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 2,
        })
    );
    for invalid in [
        vec![],
        vec!["4".into()],
        vec!["0".into(), "1,3,5".into()],
        vec!["4".into(), "99".into()],
        vec!["4".into(), "1,3,5".into(), "1".into()],
    ] {
        assert_eq!(parse(511301, "HasTypeBuffIdsMoreThan", &invalid), None);
    }
    let definition =
        find_key(511301, "HasTypeBuffIdsMoreThan").expect("511301 HasTypeBuffIdsMoreThan");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        }
    );
    assert!(definition.strict_arguments);
    assert!(find_key(511301, "HasTypeBuffMoreThan").is_none());
}

#[test]
fn round_start_has_type_buff_more_than_42102_keeps_exact_strict_route() {
    assert_eq!(
        parse(42102, "HasTypeBuffMoreThan", &["3".into(), "2,4,6".into()]),
        Some(ParsedConditionKind::VisibleStackedStatusTypeCount {
            status_ids: vec![2, 4, 6],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
    assert_eq!(
        parse(42102, "HasTypeBuffMoreThan", &["6".into(), "6".into()]),
        Some(ParsedConditionKind::VisibleStackedStatusTypeCount {
            status_ids: vec![6],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 6,
        })
    );
    for invalid in [
        vec![],
        vec!["3".into()],
        vec!["0".into(), "2,4,6".into()],
        vec!["3".into(), "99".into()],
        vec!["3".into(), "2,4,6".into(), "1".into()],
    ] {
        assert_eq!(parse(42102, "HasTypeBuffMoreThan", &invalid), None);
    }
    let definition =
        find_key(42102, "HasTypeBuffMoreThan").expect("42102 HasTypeBuffMoreThan registered");
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 102,
        }
    );
    assert_eq!(
        definition.qualified_drivers,
        &[crate::engine::skill::rule::DefinitionKey::new(
            45102,
            "HeroRoundInterval",
        )]
    );
    assert!(definition.strict_arguments);
    assert!(find_key(42102, "HasTypeBuffIdsMoreThan").is_none());
}

#[test]
fn round_end_after_settlement_teammate_alive_num_73304_keeps_exact_strict_route() {
    for count in 0..=3 {
        let raw = count.to_string();
        assert_eq!(
            parse(73304, "TeammateAliveNum", &[raw]),
            Some(ParsedConditionKind::EntityCount {
                scope: crate::engine::skill::condition::EntityCountScope::AliveOtherTeammates,
                compare: crate::engine::skill::condition::ConditionCompare::Equal,
                count,
            })
        );
    }
    for invalid in [
        vec![],
        vec!["-1".into()],
        vec!["4".into()],
        vec!["0".into(), "1".into()],
    ] {
        assert_eq!(parse(73304, "TeammateAliveNum", &invalid), None);
    }
    let definition =
        find_key(73304, "TeammateAliveNum").expect("73304 TeammateAliveNum registered");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        }
    );
    assert_eq!(
        definition.reaction_frame_target,
        crate::engine::skill::condition::registry::ReactionFrameTarget::Owner
    );
    assert!(definition.strict_arguments);
    assert!(find_key(73304, "EnemyAliveNum").is_none());
}

#[test]
fn skill_action_immediate_teammate_alive_num_73201_keeps_exact_strict_route() {
    for count in 0..=3 {
        let raw = count.to_string();
        assert_eq!(
            parse(73201, "TeammateAliveNum", &[raw]),
            Some(ParsedConditionKind::EntityCount {
                scope: crate::engine::skill::condition::EntityCountScope::AliveOtherTeammates,
                compare: crate::engine::skill::condition::ConditionCompare::Equal,
                count,
            })
        );
    }
    for invalid in [
        vec![],
        vec!["-1".into()],
        vec!["4".into()],
        vec!["0".into(), "1".into()],
    ] {
        assert_eq!(parse(73201, "TeammateAliveNum", &invalid), None);
    }
    let definition =
        find_key(73201, "TeammateAliveNum").expect("73201 TeammateAliveNum registered");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert!(definition.strict_arguments);
    assert!(find_key(73201, "EnemyAliveNum").is_none());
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
fn hit_passives_life_less_1213_route_is_exact() {
    let definition = find_key(1213, "LifeLess").unwrap();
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
    assert!(definition.strict_arguments);
    assert_eq!(
        parse(1213, "LifeLess", &["700".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: ConditionCompare::LessThan,
            threshold: 700,
        })
    );
    assert_eq!(
        parse(1213, "LifeLess", &["701".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: ConditionCompare::LessThan,
            threshold: 701,
        })
    );
    assert_eq!(parse(1213, "LifeLess", &["0".into()]), None);
    assert_eq!(parse(1213, "LifeLess", &["1000".into()]), None);
    assert_eq!(parse(1213, "LifeLess", &[]), None);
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
