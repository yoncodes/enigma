use super::*;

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
    assert!(find_key(1010102, "ProgressValue").is_none());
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
fn blood_pool_after_hit_trigger_qualifies_use_ex_skill_driver() {
    let definition = find_key(726210, "BloodPoolValue").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert!(definition.dependencies.is_empty());
    assert_eq!(
        definition.qualifies_driver,
        Some(DefinitionKey::new(25210, "UseExSkill"))
    );
    assert!(find_key(726211, "BloodPoolValue").is_none());
}
