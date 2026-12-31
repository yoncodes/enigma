use super::*;

#[test]
fn card_anchor_order_keeps_its_exact_predicates() {
    use crate::engine::skill::condition::card::AnchorOrder;

    assert_eq!(
        parse(790203, "UnnamedCardAnchor", &["1".into()]),
        Some(ParsedConditionKind::CardAnchor(AnchorOrder::Later))
    );
    assert_eq!(
        parse(790210, "UnnamedCardAnchor", &["2".into()]),
        Some(ParsedConditionKind::CardAnchor(AnchorOrder::Earlier))
    );
    assert!(parse(790203, "UnnamedCardAnchor", &["2".into()]).is_none());
    assert!(parse(790210, "UnnamedCardAnchor", &["1".into()]).is_none());
    assert_eq!(
        find_key(790203, "UnnamedCardAnchor").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        find_key(790210, "UnnamedCardAnchor").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
}

#[test]
fn enemy_effect_tag_keeps_its_exact_action_route() {
    for tag in 1..=6 {
        assert_eq!(
            parse(551213, "BeAttackedByEffectTag", &[tag.to_string()]),
            Some(ParsedConditionKind::ActiveSkillEffectTag(vec![tag]))
        );
    }
    let definition = find_key(551213, "BeAttackedByEffectTag").unwrap();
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
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["7".into()],
        vec!["1,2".into()],
        vec!["1".into(), "2".into()],
    ] {
        assert_eq!(parse(551213, "BeAttackedByEffectTag", &invalid), None);
    }
}

#[test]
fn effect_entity_keeps_its_exact_actor_predicate() {
    assert_eq!(
        parse(25212, "UseExSkill", &[]),
        Some(ParsedConditionKind::ActionUltimate)
    );
    assert_eq!(parse(25212, "UseExSkill", &["1".into()]), None);
    assert_eq!(
        parse(737212, "IsEffectEntity", &[]),
        Some(ParsedConditionKind::ActiveSkillSourceIsTarget)
    );
    assert_eq!(
        find_key(737212, "IsEffectEntity").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        find_key(737212, "IsEffectEntity").map(|definition| definition.dependencies),
        Some([EventKind::AllyAction].as_slice())
    );
    assert_eq!(
        find_key(737212, "IsEffectEntity").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::CausingFrame)
    );
    assert_eq!(parse(737212, "IsEffectEntity", &["1".into()]), None);
}

#[test]
fn skill_extra_type_keeps_its_exact_route() {
    assert_eq!(
        parse(403212, "SkillExtraType", &["1".into()]),
        Some(ParsedConditionKind::ExtraAction {
            mode: super::super::super::extra::ExtraActionConditionMode::OtherAllyAction,
            kinds: vec![1],
        })
    );
    assert_eq!(
        find_key(403212, "SkillExtraType").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        })
    );
    assert_eq!(
        find_key(403212, "SkillExtraType").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::CausingFrame)
    );
    assert!(find_key(403212, "UseSkill").is_none());
    assert!(parse(403212, "SkillExtraType", &["3".into()]).is_some());
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["1,2".into()],
        vec!["3".into(), "junk".into()],
    ] {
        assert!(parse(403212, "SkillExtraType", &invalid).is_none());
    }
}

#[test]
fn action_skill_extra_type_keeps_its_exact_route() {
    assert_eq!(
        parse(626212, "ActionSkillExtraType", &["1,2,3".into()]),
        Some(ParsedConditionKind::ExtraAction {
            mode: super::super::super::extra::ExtraActionConditionMode::TargetedActor,
            kinds: vec![1, 2, 3],
        })
    );
    assert_eq!(
        find_key(626212, "ActionSkillExtraType").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        })
    );
    assert!(find_key(626212, "SkillExtraType").is_none());
    assert!(parse(626212, "ActionSkillExtraType", &["1,2".into()]).is_some());
    assert!(parse(626212, "ActionSkillExtraType", &["3".into()]).is_some());
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["1".into()],
        vec!["3".into(), "junk".into()],
    ] {
        assert!(parse(626212, "ActionSkillExtraType", &invalid).is_none());
    }
}

#[test]
fn bound_ally_buff_types_keep_their_exact_route() {
    assert_eq!(
        parse(
            656212,
            "SelfBuffTypeTargetBuffTypes",
            &["31000201".into(), "31000171,31000181".into()],
        ),
        Some(ParsedConditionKind::SelfBuffTypeTargetBuffTypes {
            self_type_id: 31000201,
            target_type_ids: vec![31000171, 31000181],
        })
    );
    assert_eq!(
        find_key(656212, "SelfBuffTypeTargetBuffTypes").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        })
    );
    assert!(find_key(656212, "FromBuffAndToBuff").is_none());
}

#[test]
fn owner_incantation_rank_keeps_its_exact_route() {
    assert_eq!(
        parse(659212, "UseSkill", &["1".into()]),
        Some(ParsedConditionKind::UseSkillRank(vec![1]))
    );
    assert_eq!(
        find_key(659212, "UseSkill").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        })
    );
    assert!(find_key(659212, "ActiveUseSkill").is_none());
}

#[test]
fn eureka_threshold_keeps_same_and_opposing_action_routes_distinct() {
    let expected = ParsedConditionKind::PowerCompare {
        compare_code: 1,
        power_id: 1,
        threshold: 5,
    };
    for opcode in [180212999, 180213999] {
        assert_eq!(
            parse(
                opcode,
                "PowerCompare",
                &["1".into(), "1".into(), "5".into()]
            ),
            Some(expected.clone())
        );
        assert_eq!(
            find_key(opcode, "PowerCompare").map(|definition| definition.role),
            Some(ConditionRole::Trigger {
                event: EventKind::AllyAction,
                phase: None,
            })
        );
        assert_eq!(
            find_key(opcode, "PowerCompare").map(|definition| definition.reaction_timing),
            Some(ReactionTimingPolicy::Fixed(ReactionTiming::LateAllyAction))
        );
    }
    assert_eq!(
        find_key(180212999, "PowerCompare").map(|definition| definition.skill_action_observer),
        Some(SkillActionObserver::Team)
    );
    assert_eq!(
        find_key(180213999, "PowerCompare").map(|definition| definition.skill_action_observer),
        Some(SkillActionObserver::OpposingTeam)
    );
    assert!(find_key(180212999, "PowerCompareOther").is_none());
}

#[test]
fn enemy_action_power_check_keeps_its_exact_grammar() {
    for args in [
        ["1".into(), "1".into(), "3".into()],
        ["2".into(), "3".into(), "99".into()],
        ["3".into(), "3".into(), "100".into()],
    ] {
        assert!(matches!(
            parse(180213, "PowerCompare", &args),
            Some(ParsedConditionKind::PowerCompare { .. })
        ));
    }
    for args in [
        vec!["1".into(), "1".into()],
        vec!["0".into(), "1".into(), "3".into()],
        vec!["1".into(), "0".into(), "3".into()],
        vec!["1".into(), "1".into(), "-1".into()],
        vec!["1".into(), "1".into(), "3".into(), "extra".into()],
    ] {
        assert_eq!(parse(180213, "PowerCompare", &args), None);
    }
    let definition = find_key(180213, "PowerCompare").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        }
    );
    assert_eq!(
        definition.skill_action_observer,
        SkillActionObserver::OpposingTeam
    );
}

#[test]
fn enter_fight_team_career_threshold_keeps_its_exact_key() {
    assert_eq!(
        parse(562002, "CareerGroupHeroCountGE", &["3".into(), "3".into()]),
        Some(ParsedConditionKind::TeamCareerCount {
            careers: vec![3],
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
    assert_eq!(
        find_key(562002, "CareerGroupHeroCountGE").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::EnterFight,
            priority: 0,
        })
    );
    assert_eq!(
        parse(
            562101,
            "CareerGroupHeroCountGE",
            &["3,5,6".into(), "3".into()],
        ),
        Some(ParsedConditionKind::TeamCareerCount {
            careers: vec![3, 5, 6],
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
    assert_eq!(
        find_key(562101, "CareerGroupHeroCountGE").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        })
    );
    assert_eq!(
        parse(
            560100,
            "CareerGroupHeroCountLE",
            &["3,5,6".into(), "2".into()],
        ),
        Some(ParsedConditionKind::TeamCareerCount {
            careers: vec![3, 5, 6],
            compare: super::super::super::parse::ConditionCompare::LessThanOrEqual,
            threshold: 2,
        })
    );
    assert_eq!(
        find_key(560100, "CareerGroupHeroCountLE").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 100,
        })
    );
    assert!(find_key(562003, "CareerGroupHeroCountGE").is_none());
}

#[test]
fn enter_fight_team_career_multiplier_keeps_its_exact_key() {
    assert_eq!(
        parse(
            517010,
            "PerHasTargetCareer",
            &["2".into(), "1".into(), "1".into()],
        ),
        Some(ParsedConditionKind::PerTeamCareerCount {
            career: 2,
            divisor: 1,
            opposing_team: false,
        })
    );
    assert_eq!(
        find_key(517010, "PerHasTargetCareer").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::OpeningSync,
            priority: 0,
        })
    );
    assert!(find_key(517, "PerHasTargetCareer").is_none());
}

#[test]
fn exact_target_team_career_count_keeps_its_round_start_route() {
    assert_eq!(
        parse(
            516101,
            "HasTargetCareerNum",
            &["4".into(), "1".into(), "3".into(), "1".into()],
        ),
        Some(ParsedConditionKind::TeamCareerCount {
            careers: vec![4],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 3,
        })
    );
    assert_eq!(
        find_key(516101, "HasTargetCareerNum").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        })
    );
    for opcode in [516, 516010, 516203, 516208, 516212] {
        assert!(find_key(opcode, "HasTargetCareerNum").is_none());
    }
}

#[test]
fn enter_fight_reactivates_for_the_entered_or_transformed_owner() {
    assert_eq!(
        find_key(5, "EnterFight").unwrap().reactivation_events,
        &[EventKind::EntityEntered, EventKind::EntityTransformed]
    );
    assert!(
        find_key(595002, "TargetIncludeHero")
            .unwrap()
            .reactivation_events
            .is_empty()
    );
}

#[test]
fn exact_target_model_round_start_key_keeps_its_own_route() {
    assert_eq!(
        find_key(595101, "TargetIncludeHero").map(|definition| definition.role),
        Some(ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        })
    );
    assert!(matches!(
        parse(595101, "TargetIncludeHero", &["3102".into()]),
        Some(ParsedConditionKind::TargetIdentity {
            mode: super::super::super::parse::TargetIdentityMode::TargetModelId,
            value: 3102,
        })
    ));
    assert_eq!(
        find_key(595210, "TargetIncludeHero").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert!(matches!(
        parse(595210, "TargetIncludeHero", &["3102".into()]),
        Some(ParsedConditionKind::TargetIdentity {
            mode: super::super::super::parse::TargetIdentityMode::ActiveSkillSourceModelId,
            value: 3102,
        })
    ));
}

#[test]
fn target_model_reacts_to_the_owners_attack_before_damage() {
    use crate::engine::skill::condition::registry::{
        SkillActionObserver, SkillActionTriggerPolicy,
    };

    let definition = find_key(595203, "TargetIncludeHero").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillEffectsPrepared,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert_eq!(definition.skill_action_observer, SkillActionObserver::Actor);
    assert_eq!(
        definition.skill_action_trigger,
        SkillActionTriggerPolicy::AttackOnly
    );
    assert!(matches!(
        parse(595203, "TargetIncludeHero", &["3102".into()]),
        Some(ParsedConditionKind::TargetIdentity {
            mode: super::super::super::parse::TargetIdentityMode::ConditionTargetModelId,
            value: 3102,
        })
    ));
}

#[test]
fn condition_6622032_active_use_skill_id_runs_on_skill_effects_prepared() {
    let definition = find_key(6622032, "ActiveUseSkillId").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillEffectsPrepared,
            phase: Some(SkillPhase::Immediate),
        }
    );
}

#[test]
fn round_start_target_career_keeps_its_exact_key_without_filtering_targets() {
    assert_eq!(
        parse(
            16101,
            "TargetCareer",
            &["1".into(), "2".into(), "3".into(), "4".into()],
        ),
        Some(ParsedConditionKind::TargetCareer(vec![1, 2, 3, 4]))
    );
    let definition = find_key(16101, "TargetCareer").expect("16101 is registered");
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStartCondition,
            priority: 101,
        }
    );
    assert!(!definition.filters_behavior_targets);
}

#[test]
fn target_career_selects_matching_behavior_targets() {
    let condition = ParsedCondition {
        opcode: 16210,
        type_name: "TargetCareer".into(),
        kind: ParsedConditionKind::TargetCareer(vec![3]),
        raw_args: vec!["3".into()],
    };

    assert_eq!(
        behavior_target_order(&[condition]),
        Some(BehaviorTargetOrder::EntityIdentityMap)
    );
    assert_eq!(
        find_key(16210, "TargetCareer").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    for opcode in [16002, 16210] {
        assert_eq!(
            behavior_target_order(&[ParsedCondition {
                opcode,
                type_name: "TargetCareer".into(),
                kind: ParsedConditionKind::TargetCareer(vec![3]),
                raw_args: vec!["3".into()],
            }]),
            Some(BehaviorTargetOrder::EntityIdentityMap)
        );
    }
    assert!(
        !find_key(16203, "TargetCareer")
            .is_some_and(|definition| definition.filters_behavior_targets)
    );
}
