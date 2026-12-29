use super::*;

#[test]
fn post_settlement_type_buff_total_count_uses_post_settlement_event() {
    assert_eq!(
        parse(
            537305,
            "HasTypeIdBuffTotalCountMoreThan",
            &["304121314".into(), "1".into()],
        ),
        Some(ParsedConditionKind::BuffTypeCount {
            type_ids: vec![304121314],
            compare: crate::engine::skill::condition::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    assert_eq!(
        find_key(537305, "HasTypeIdBuffTotalCountMoreThan").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::RoundEndPostSettlement,
            phase: None,
        })
    );
}

#[test]
fn active_extra_action_kind_keeps_its_exact_after_hit_route() {
    assert_eq!(
        parse(626210, "ActionSkillExtraType", &["1".into()]),
        Some(ParsedConditionKind::ExtraAction {
            mode: super::super::super::extra::ExtraActionConditionMode::ActiveAction,
            kinds: vec![1],
        })
    );
    assert_eq!(
        parse(626210, "ActionSkillExtraType", &["1,2,3".into()]),
        Some(ParsedConditionKind::ExtraAction {
            mode: super::super::super::extra::ExtraActionConditionMode::ActiveAction,
            kinds: vec![1, 2, 3],
        })
    );
    assert_eq!(
        find_key(626210, "ActionSkillExtraType").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["2".into()],
        vec!["4".into()],
        vec!["1,2".into()],
        vec!["1,1".into()],
        vec!["1,,2".into()],
        vec!["1,x".into()],
        vec!["1".into(), "2".into()],
    ] {
        assert_eq!(parse(626210, "ActionSkillExtraType", &invalid), None);
    }
}

#[test]
fn active_extra_action_after_damage_kind_keeps_its_exact_route() {
    assert_eq!(
        parse(
            626208,
            "ActionSkillExtraType",
            &["1".into(), "2".into(), "3".into()],
        ),
        Some(ParsedConditionKind::ExtraAction {
            mode: super::super::super::extra::ExtraActionConditionMode::ActiveAction,
            kinds: vec![1, 2, 3],
        })
    );
    let definition = find_key(626208, "ActionSkillExtraType").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert_eq!(
        definition.behavior_target_source,
        BehaviorTargetSource::HitTargets
    );
    for invalid in [
        vec![],
        vec!["1,2".into()],
        vec!["3".into()],
        vec!["1,2,3".into()],
        vec!["1".into(), "2".into()],
    ] {
        assert_eq!(parse(626208, "ActionSkillExtraType", &invalid), None);
    }
}

#[test]
fn active_extra_action_predicate_kinds_626201_and_626203_parse_and_route() {
    for opcode in [626201, 626203] {
        assert_eq!(
            parse(opcode, "ActionSkillExtraType", &["1,2,3".into()]),
            Some(ParsedConditionKind::ExtraAction {
                mode: super::super::super::extra::ExtraActionConditionMode::ActiveAction,
                kinds: vec![1, 2, 3],
            })
        );
        assert_eq!(
            find_key(opcode, "ActionSkillExtraType").map(|definition| definition.role),
            Some(ConditionRole::Predicate)
        );
    }
}

#[test]
fn after_damage_skill_extra_type_403208_routes_as_after_damage_trigger() {
    use crate::engine::skill::{
        condition::parse_conditions,
        rule::{
            DefinitionKey,
            route::{ConditionDriver, ConditionRoute, ConditionTrigger, RouteError},
        },
    };

    assert_eq!(
        parse(403208, "SkillExtraType", &["1".into()]),
        Some(ParsedConditionKind::ExtraAction {
            mode: super::super::super::extra::ExtraActionConditionMode::ActiveAction,
            kinds: vec![1],
        })
    );
    let definition = find_key(403208, "SkillExtraType").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert!(definition.strict_arguments);
    assert_eq!(
        find_key(403201, "SkillExtraType").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    for invalid in [
        vec![],
        vec!["".into()],
        vec!["1".into(), "".into()],
        vec!["1".into(), "2".into()],
        vec!["1,".into()],
        vec![",1".into()],
        vec!["1,2".into()],
        vec!["3".into()],
    ] {
        assert_eq!(parse(403208, "SkillExtraType", &invalid), None);
    }

    crate::test_support::init_config();
    let db = config::configs::get();
    for (raw, args) in [
        ("403208", vec![]),
        ("403208#", vec![""]),
        ("403208#1#", vec!["1", ""]),
        ("403208#1#2", vec!["1", "2"]),
        ("403208#1,", vec!["1,"]),
        ("403208#1,2", vec!["1,2"]),
        ("403208#3", vec!["3"]),
    ] {
        assert_eq!(
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()),
            Err(RouteError::MalformedConditionArguments {
                condition: AFTER_DAMAGE_EXTRA_ACTION_KEY,
                args: args.into_iter().map(str::to_owned).collect(),
            }),
            "{raw}"
        );
    }

    let compound =
        ConditionRoute::compile(&parse_conditions(db, "30208&403208#1"), Default::default())
            .unwrap();
    assert_eq!(
        compound.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key: DefinitionKey::new(30208, "AttackCrit"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }))
    );
}

#[test]
fn expoint_more_than_89301_routes_to_small_round_end_targeting_owner() {
    assert_eq!(
        parse(89301, "ExpointMoreThan", &["5".into()]),
        Some(ParsedConditionKind::ExPoint {
            compare: super::super::super::parse::ConditionCompare::GreaterThanOrEqual,
            threshold: 5,
        })
    );
    let definition = find_key(89301, "ExpointMoreThan").expect("89301 is registered");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
}

#[test]
fn life_less_1208_routes_to_after_damage_with_strict_permille_args() {
    assert_eq!(
        parse(1208, "LifeLess", &["500".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 500,
        })
    );
    assert_eq!(
        parse(1208, "LifeLess", &["300".into()]),
        Some(ParsedConditionKind::HpPermille {
            compare: super::super::super::parse::ConditionCompare::LessThan,
            threshold: 300,
        })
    );
    for invalid in [
        vec![],
        vec!["-1".into()],
        vec!["1001".into()],
        vec!["500".into(), "300".into()],
    ] {
        assert_eq!(parse(1208, "LifeLess", &invalid), None);
    }
    let definition = find_key(1208, "LifeLess").expect("1208 is registered");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert!(definition.strict_arguments);
}

#[test]
fn is_broken_783301_routes_to_small_round_end_and_supports_negation() {
    use crate::engine::skill::condition::parse_conditions;

    crate::test_support::init_config();

    assert_eq!(
        parse(783301, "IsBroken", &[]),
        Some(ParsedConditionKind::EntityBroken)
    );
    assert_eq!(parse(783301, "IsBroken", &["1".into()]), None);
    let definition = find_key(783301, "IsBroken").expect("783301 is registered");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SmallRoundEnd,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    let negated = parse_conditions(config::configs::get(), "783301!");
    assert_eq!(negated.len(), 1);
    assert_eq!(
        negated[0].kind,
        ParsedConditionKind::Not(Box::new(ParsedConditionKind::EntityBroken))
    );
}

#[test]
fn zero_hurt_54304_tracks_round_damage_at_round_end_after_settlement() {
    use crate::engine::{
        manager::{
            BattleManagers,
            hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
        },
        skill::{
            condition::{conditions_match, parse_conditions},
            rule::{CommandOrigin, DefinitionKey, RuleDomain},
            target::{TargetContext, TargetPool},
        },
    };
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();

    assert_eq!(
        parse(54304, "ZeroHurt", &[]),
        Some(ParsedConditionKind::ZeroHurt)
    );
    assert_eq!(parse(54304, "ZeroHurt", &["1".into()]), None);
    let definition = find_key(54304, "ZeroHurt").expect("54304 is registered");
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        }
    );

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let conditions = parse_conditions(config::configs::get(), "54304");

    assert!(conditions_match(
        &conditions,
        -1,
        &[-1],
        Some(&managers),
        &pool,
        TargetContext::default(),
    ));

    managers
        .execute_hp(HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(10001, "Damage"),
            },
            source_uid: 10,
            target_uid: -1,
            amount: 120,
            config_effect: 0,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: 10,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            },
            leech: None,
        }))
        .unwrap();
    assert!(!conditions_match(
        &conditions,
        -1,
        &[-1],
        Some(&managers),
        &pool,
        TargetContext::default(),
    ));

    managers.hp.begin_round();
    assert!(conditions_match(
        &conditions,
        -1,
        &[-1],
        Some(&managers),
        &pool,
        TargetContext::default(),
    ));
}

#[test]
fn received_incantation_rank_6209_predicates_target_attacked_rank() {
    use crate::engine::skill::{
        condition::{conditions_match, parse_conditions},
        target::{TargetContext, TargetPool},
    };
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();

    for rank in 1..=3 {
        assert_eq!(
            parse(6209, "UseSkillStar", &[rank.to_string()]),
            Some(ParsedConditionKind::ReceivedSkillRank(vec![rank]))
        );
    }
    for invalid in [
        vec![],
        vec!["0".into()],
        vec!["4".into()],
        vec!["2,3".into()],
        vec!["2".into(), "3".into()],
    ] {
        assert_eq!(parse(6209, "UseSkillStar", &invalid), None);
    }

    let definition = find_key(6209, "UseSkillStar").expect("6209 is registered");
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::TargetAttacked]);
    assert_eq!(
        definition.reaction_timing,
        ReactionTimingPolicy::Fixed(ReactionTiming::AttackedSkills)
    );

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let conditions = parse_conditions(config::configs::get(), "22209&6209#2");
    let rank2_hit = TargetContext {
        active_skill_source_uid: 10,
        active_skill_rank: 2,
        hit_target_uid: -1,
        runtime_target_uid: -1,
        ..Default::default()
    };
    assert!(conditions_match(
        &conditions,
        -1,
        &[-1],
        None,
        &pool,
        rank2_hit
    ));
    let rank1_hit = TargetContext {
        active_skill_rank: 1,
        ..rank2_hit
    };
    assert!(!conditions_match(
        &conditions,
        -1,
        &[-1],
        None,
        &pool,
        rank1_hit
    ));
}

#[test]
fn after_damage_incantation_rank_6208_routes_as_after_damage_trigger() {
    use crate::engine::skill::{
        condition::parse_conditions,
        rule::{
            DefinitionKey,
            route::{ConditionDriver, ConditionRoute, ConditionTrigger, RouteError},
        },
    };

    for rank in 1..=3 {
        assert_eq!(
            parse(6208, "UseSkillStar", &[rank.to_string()]),
            Some(ParsedConditionKind::UseSkillRank(vec![rank]))
        );
    }
    for invalid in [
        vec![],
        vec!["".into()],
        vec!["0".into()],
        vec!["4".into()],
        vec!["2,3".into()],
        vec!["2".into(), "".into()],
        vec!["2".into(), "3".into()],
    ] {
        assert_eq!(parse(6208, "UseSkillStar", &invalid), None);
    }

    let definition = find_key(6208, "UseSkillStar").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }
    );
    assert!(definition.strict_arguments);
    assert_eq!(
        definition.behavior_target_source,
        BehaviorTargetSource::InheritedSkillTargets
    );

    crate::test_support::init_config();
    let db = config::configs::get();
    let key = DefinitionKey::new(6208, "UseSkillStar");
    for (raw, args) in [
        ("6208", vec![]),
        ("6208#", vec![""]),
        ("6208#0", vec!["0"]),
        ("6208#4", vec!["4"]),
        ("6208#2#", vec!["2", ""]),
        ("6208#2#3", vec!["2", "3"]),
        ("6208#2,3", vec!["2,3"]),
    ] {
        assert_eq!(
            ConditionRoute::compile(&parse_conditions(db, raw), Default::default()),
            Err(RouteError::MalformedConditionArguments {
                condition: key,
                args: args.into_iter().map(str::to_owned).collect(),
            }),
            "{raw}"
        );
    }

    let compound = ConditionRoute::compile(
        &parse_conditions(db, "6208#3&34208#1#2#3"),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        compound.branches[0].driver,
        Some(ConditionDriver::Trigger(ConditionTrigger {
            key,
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterDamage),
        }))
    );
}

#[test]
fn exact_life_less_uses_the_default_hp_lost_reaction_lane() {
    let definition = find_key(1, "LifeLess").unwrap();

    assert_eq!(definition.dependencies, &[EventKind::HpLost]);
    assert_eq!(
        definition.reaction_timing.resolve(Default::default()),
        ReactionTiming::Immediate
    );
}

#[test]
fn shared_damage_reacts_once_per_event_batch() {
    assert_eq!(
        find_key(695213, "ShareDamage").map(|definition| definition.reaction_multiplicity),
        Some(ReactionMultiplicity::OncePerEventBatch)
    );
}

#[test]
fn life_more_at_round_end_does_not_subscribe_to_hp_lost() {
    let definition = find_key(2304, "LifeMore").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        }
    );
    assert!(definition.dependencies.is_empty());
}

#[test]
fn damage_hp_threshold_reactions_keep_their_owned_phase() {
    let definition = find_key(1209, "LifeLess").unwrap();
    assert_eq!(
        definition.reaction_timing.resolve(Default::default()),
        ReactionTiming::HpThresholds
    );
    assert_eq!(
        definition.reaction_multiplicity,
        ReactionMultiplicity::OncePerAction
    );

    let round_end = find_key(1304, "LifeLess").unwrap();
    assert_eq!(
        round_end.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        }
    );
    assert_eq!(round_end.reaction_frame_target, ReactionFrameTarget::Owner);
}

#[test]
fn generic_round_end_keys_keep_their_exact_timing() {
    assert_eq!(
        parse(301, "None", &[]),
        Some(ParsedConditionKind::None(NoneMode::SmallRoundEnd))
    );
    assert_eq!(
        parse(302, "None", &[]),
        Some(ParsedConditionKind::None(NoneMode::RoundEnd))
    );
    assert_eq!(
        parse(305, "None", &[]),
        Some(ParsedConditionKind::None(NoneMode::RoundEndAfterSettlement))
    );
}

#[test]
fn entity_entry_reactions_are_siblings_of_the_causing_event_skill() {
    assert_eq!(
        find_key(5, "EnterFight").map(|definition| definition.reaction_frame_scope),
        Some(ReactionFrameScope::EventSibling)
    );
}

#[test]
fn battle_start_condition_has_distinct_reserve_and_wave_routes() {
    use crate::engine::skill::{
        condition::parse_conditions,
        effect::{ParsedBehavior, SkillEffectSlot},
        rule::route::ConditionRoute,
        target::TargetRequest,
    };

    crate::test_support::init_config();
    for (raw, transforms) in [("45101#3#3|5", false), ("5", true)] {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![4130045]),
            TargetRequest::self_only(),
        );
        slot.conditions = parse_conditions(config::configs::get(), raw);
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        let keys = slot.compiled_subscriptions().unwrap();
        assert!(keys.iter().any(|key| key.event == EventKind::EntityEntered));
        assert_eq!(
            keys.iter()
                .any(|key| key.event == EventKind::EntityTransformed),
            transforms
        );
    }
    assert_eq!(
        find_key(5021, "EnterFight").map(|definition| definition.reactivation_events),
        Some(
            &[
                EventKind::ReserveEntry,
                EventKind::WaveEntry,
                EventKind::EntityTransformed,
            ][..]
        )
    );
    assert_eq!(
        find_key(5021, "EnterFight").map(|definition| definition.reaction_frame_scope),
        Some(ReactionFrameScope::EventSibling)
    );
}

#[test]
fn round_end_frames_target_the_passive_owner() {
    assert_eq!(
        find_key(302, "None").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
}

#[test]
fn replacement_round_end_reactions_own_an_independent_frame() {
    let definition = find_key(305, "None").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndAfterOwnerSettlement,
            phase: None,
        }
    );
    assert_eq!(
        definition.reaction_frame_scope,
        ReactionFrameScope::Independent
    );
    assert_eq!(
        find_key(306, "None").map(|definition| definition.reaction_frame_scope),
        Some(ReactionFrameScope::Subscriber)
    );
}

#[test]
fn entity_settlement_frames_target_the_settled_owner() {
    assert_eq!(
        find_key(303, "None").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
}

#[test]
fn shell_change_reactions_target_the_causing_frame() {
    for opcode in [214, 215] {
        assert_eq!(
            find_key(opcode, "None").map(|definition| definition.reaction_frame_target),
            Some(ReactionFrameTarget::CausingFrame)
        );
    }
}

#[test]
fn post_settlement_frames_target_the_passive_owner() {
    assert_eq!(
        find_key(304, "None").map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
}

#[test]
fn accumulated_team_buff_frames_target_the_passive_owner() {
    assert_eq!(
        find_key(583004, "AccTeamAddBuffCountByBuffId")
            .map(|definition| definition.reaction_frame_target),
        Some(ReactionFrameTarget::Owner)
    );
}

#[test]
fn cast_time_effect_tag_uses_the_pre_effect_event() {
    assert_eq!(
        find_key(34203, "UseSkillEffectTag").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillEffectStarted,
            phase: Some(SkillPhase::Immediate),
        })
    );
}

#[test]
fn source_opening_uses_its_own_pre_reaction_phase() {
    assert_eq!(
        find_key(201, "None").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::SourceOpening),
        })
    );
    assert_eq!(
        find_key(203, "None").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        })
    );
}

#[test]
fn post_damage_and_buff_id_conditions_keep_exact_route_roles() {
    assert_eq!(
        parse(208, "None", &[]),
        Some(ParsedConditionKind::None(NoneMode::SkillActionAfterDamage))
    );
    assert_eq!(
        find_key(208, "None").map(|definition| definition.behavior_target_source),
        Some(BehaviorTargetSource::HitTargets)
    );
    assert_eq!(
        find_key(208, "None").map(|definition| definition.behavior_target_order),
        Some(BehaviorTargetOrder::EntityIdentityMap)
    );
    assert_eq!(
        find_key(208, "None").map(|definition| definition.filters_behavior_targets),
        Some(false)
    );
    let after_damage = ParsedCondition {
        opcode: 208,
        type_name: "None".into(),
        kind: ParsedConditionKind::None(NoneMode::SkillActionAfterDamage),
        raw_args: Vec::new(),
    };
    assert_eq!(
        behavior_target_order(std::slice::from_ref(&after_damage)),
        Some(BehaviorTargetOrder::EntityIdentityMap)
    );
    assert!(!conditions_filter_behavior_targets(&[after_damage]));
    assert_eq!(
        find_key(210, "None").map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
    assert_eq!(
        parse(19004, "HasBuffId", &["30631".into()]),
        Some(ParsedConditionKind::DirectBuffAdded {
            buff_ids: vec![30631],
        })
    );
    assert_eq!(
        find_key(19004, "HasBuffId").map(|definition| definition.role),
        Some(ConditionRole::Predicate)
    );
    assert_eq!(
        find_key(19004, "HasBuffId").map(|definition| definition.dependencies),
        Some(&[EventKind::BuffAdded, EventKind::BuffChanged][..])
    );
    assert!(parse(210, "HasBuffId", &[]).is_none());
}

#[test]
fn static_buff_id_conditions_keep_their_exact_dependencies() {
    for opcode in [19002, 19003] {
        assert_eq!(
            parse(opcode, "HasBuffId", &["1163852061".into()]),
            Some(ParsedConditionKind::BuffId {
                mode: BuffConditionMode::Present,
                buff_ids: vec![1163852061],
            })
        );
        assert_eq!(
            find_key(opcode, "HasBuffId").map(|definition| definition.role),
            Some(ConditionRole::Predicate)
        );
    }
    assert_eq!(
        find_key(19002, "HasBuffId").map(|definition| definition.dependencies),
        Some(&[][..])
    );
    assert_eq!(
        find_key(19003, "HasBuffId").map(|definition| definition.dependencies),
        Some(&[EventKind::BuffAdded, EventKind::BuffChanged][..])
    );
}

#[test]
fn regeneration_period_presence_gate_filters_the_source() {
    let definition = find_key(19012, "HasBuffId").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert!(definition.dependencies.is_empty());
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        parse(19012, "HasBuffId", &["11410091".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![11410091],
        })
    );
}

#[test]
fn round_incantation_rank_count_keeps_its_exact_post_settlement_route() {
    assert_eq!(
        parse(622304, "RoundUseSkillLevel", &["2".into(), "2".into()],),
        Some(ParsedConditionKind::RoundUsedMinimumRank {
            minimum_rank: 2,
            threshold: 2,
        })
    );
    let definition = find_key(622304, "RoundUseSkillLevel").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    assert!(find_key(622304, "ExPointMax").is_none());
}

#[test]
fn team_career_thresholds_keep_their_exact_after_settlement_routes() {
    for (opcode, type_name, compare, threshold) in [
        (
            562304,
            "CareerGroupHeroCountGE",
            ConditionCompare::GreaterThanOrEqual,
            2,
        ),
        (
            560304,
            "CareerGroupHeroCountLE",
            ConditionCompare::LessThanOrEqual,
            1,
        ),
    ] {
        assert_eq!(
            parse(opcode, type_name, &["4".into(), threshold.to_string()]),
            Some(ParsedConditionKind::TeamCareerCount {
                careers: vec![4],
                compare,
                threshold,
            })
        );
        let definition = find_key(opcode, type_name).unwrap();
        assert_eq!(
            definition.role,
            ConditionRole::Trigger {
                event: EventKind::RoundEndAfterSettlement,
                phase: None,
            }
        );
        assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    }
}

#[test]
fn full_moxie_keeps_its_exact_post_settlement_route() {
    assert_eq!(
        parse(745304, "ExPointMax", &[]),
        Some(ParsedConditionKind::ExPointFull)
    );
    assert!(parse(745304, "ExPointMax", &["1".into()]).is_none());
    let definition = find_key(745304, "ExPointMax").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::RoundEndAfterSettlement,
            phase: None,
        }
    );
    assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    assert!(find_key(745304, "ExPointFull").is_none());
}

#[test]
fn follow_up_buff_gate_routes_at_after_hit() {
    let definition = find_key(19402, "HasBuffId").unwrap();

    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert!(definition.dependencies.is_empty());
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        parse(19402, "HasBuffId", &["30830111".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![30830111],
        })
    );
    assert!(find_key(19402, "NoBuffId").is_none());
}
