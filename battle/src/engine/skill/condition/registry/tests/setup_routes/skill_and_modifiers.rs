use super::*;

#[test]
fn skill_target_count_is_a_filter_with_an_event_dependency() {
    let definition = find_key(500210, "SkillType").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::SkillAction]);
}

#[test]
fn immediate_skill_type_gate_keeps_its_exact_identity() {
    let definition = find_key(500203, "SkillType").unwrap();

    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::SkillAction]);
    assert_eq!(
        parse(500203, "SkillType", &["1".into()]),
        Some(ParsedConditionKind::ActiveSkillType(1))
    );
    assert!(find_key(500203, "UseSkillEffectTag").is_none());
}

#[test]
fn completed_skill_id_uses_the_authored_cast_list_after_hits() {
    let definition = find_key(662210, "ActiveUseSkillId").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        }
    );
    assert_eq!(
        parse(
            662210,
            "ActiveUseSkillId",
            &["12310012，12310022，12310032".into()]
        ),
        Some(ParsedConditionKind::ActiveSkillId(vec![
            12310012, 12310022, 12310032
        ]))
    );
}

#[test]
fn active_skill_id_grants_use_the_configured_uid_lane() {
    assert_eq!(
        find_key(662208, "ActiveUseSkillId").map(|definition| definition.consequence),
        Some(ConsequencePolicy::Default)
    );
    assert_eq!(
        find_key(502208, "ActiveUseSkill").map(|definition| definition.consequence),
        Some(ConsequencePolicy::Default)
    );
    assert_eq!(
        find_key(502212, "ActiveUseSkill").map(|definition| definition.consequence),
        Some(ConsequencePolicy::AllyActionBuffGrant)
    );
    assert_eq!(
        find_key(662208, "ActiveUseSkillId").map(|definition| definition.behavior_target_source),
        Some(BehaviorTargetSource::ActiveSkillTargets)
    );
}

#[test]
fn active_ally_reactions_inherit_the_causing_frame_target() {
    let definition = find_key(502212, "ActiveUseSkill").unwrap();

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
    assert_eq!(
        definition.consequence,
        ConsequencePolicy::AllyActionBuffGrant
    );
}

#[test]
fn hurt_kind_opcodes_keep_exact_attacker_type_predicates() {
    assert_eq!(
        parse(20202, "HurtReal", &[]),
        Some(ParsedConditionKind::AttackerDamageType(
            crate::engine::skill::target::EntityDamageType::Reality,
        ))
    );
    assert_eq!(
        find_key(20202, "HurtReal").and_then(|definition| definition.attack_modifier_side),
        Some(AttackModifierSide::IncomingTarget)
    );
    assert_eq!(
        parse(20204, "HurtReal", &[]),
        Some(ParsedConditionKind::IncomingRealityAttack)
    );
    assert_eq!(
        find_key(20204, "HurtReal").and_then(|definition| definition.attack_modifier_side),
        Some(AttackModifierSide::IncomingTarget)
    );
    assert_eq!(
        parse(20209, "HurtReal", &[]),
        Some(ParsedConditionKind::ReceivedDamageType(
            crate::engine::skill::target::EntityDamageType::Reality,
        ))
    );
    assert_eq!(
        parse(21209, "HurtMagic", &[]),
        Some(ParsedConditionKind::ReceivedDamageType(
            crate::engine::skill::target::EntityDamageType::Mental,
        ))
    );
    assert_eq!(
        parse(21202, "HurtMagic", &[]),
        Some(ParsedConditionKind::AttackerDamageType(
            crate::engine::skill::target::EntityDamageType::Mental,
        ))
    );
    assert!(parse(21202, "HurtMagic", &["1".into()]).is_none());
    assert_eq!(
        find_key(21202, "HurtMagic").and_then(|definition| definition.attack_modifier_side),
        Some(AttackModifierSide::IncomingTarget)
    );
    assert_eq!(
        parse(21204, "HurtMagic", &[]),
        Some(ParsedConditionKind::AttackerDamageType(
            crate::engine::skill::target::EntityDamageType::Mental,
        ))
    );
    assert_eq!(
        find_key(21204, "HurtMagic").and_then(|definition| definition.attack_modifier_side),
        Some(AttackModifierSide::IncomingTarget)
    );
    assert_eq!(
        parse(538203, "EntityHurtMagic", &[]),
        Some(ParsedConditionKind::AttackerDamageType(
            crate::engine::skill::target::EntityDamageType::Mental,
        ))
    );
    assert_eq!(
        parse(540201, "EntityHurtReal", &[]),
        Some(ParsedConditionKind::AttackerDamageType(
            crate::engine::skill::target::EntityDamageType::Reality,
        ))
    );
    assert!(parse(540201, "EntityHurtReal", &["1".into()]).is_none());
    assert_eq!(
        parse(540203, "EntityHurtReal", &[]),
        Some(ParsedConditionKind::AttackerDamageType(
            crate::engine::skill::target::EntityDamageType::Reality,
        ))
    );
    assert!(find_key(20210, "HurtReal").is_none());
    assert!(find_key(20201, "HurtReal").is_none());
    assert!(find_key(21210, "HurtMagic").is_none());
    assert!(find_key(538204, "EntityHurtMagic").is_none());
    assert!(find_key(540204, "EntityHurtReal").is_none());
}

#[test]
fn hero_damage_type_opcodes_keep_exact_battle_start_source_predicates() {
    assert_eq!(
        parse(36021, "HeroReal", &[]),
        Some(ParsedConditionKind::SourceDamageType(
            crate::engine::skill::target::EntityDamageType::Reality,
        ))
    );
    assert_eq!(
        parse(37021, "HeroMagic", &[]),
        Some(ParsedConditionKind::SourceDamageType(
            crate::engine::skill::target::EntityDamageType::Mental,
        ))
    );
    for key in [
        DefinitionKey::new(36021, "HeroReal"),
        DefinitionKey::new(37021, "HeroMagic"),
    ] {
        assert!(matches!(
            find_key(key.opcode, key.type_name).map(|definition| definition.role),
            Some(ConditionRole::Setup {
                stage: SetupStage::BattleStart,
                priority: 0,
            })
        ));
    }
}

#[test]
fn other_ally_damage_type_condition_keeps_its_configured_cap() {
    assert_eq!(
        parse(
            573002,
            "PerTeamOtherEntityDmgType",
            &["2".into(), "2".into()],
        ),
        Some(ParsedConditionKind::OtherAllyDamageTypeCount {
            damage_type: crate::engine::skill::target::EntityDamageType::Mental,
            max_count: 2,
        })
    );
}

#[test]
fn force_field_condition_keeps_its_exact_psychube_route() {
    assert_eq!(
        parse(701210, "HasMasterHalo", &[]),
        Some(ParsedConditionKind::MasterHalo)
    );
    assert_eq!(
        parse(701212, "HasMasterHalo", &[]),
        Some(ParsedConditionKind::MasterHalo)
    );
    assert_eq!(parse(701212, "HasMasterHalo", &["1".into()]), None);
    let definition = find_key(701212, "HasMasterHalo").unwrap();
    assert_eq!(definition.role, ConditionRole::Predicate);
    assert_eq!(definition.dependencies, &[EventKind::BuffChanged]);
    assert!(find_key(701211, "HasMasterHalo").is_none());
}

#[test]
fn loop_chain_thresholds_keep_their_three_exact_events() {
    for (opcode, event) in [
        (535214, EventKind::AllyAction),
        (535215, EventKind::AllyAction),
        (535303, EventKind::RoundEndEntitySettlement),
    ] {
        assert_eq!(
            find_key(opcode, "TypeIdBuffCountMoreThan").map(|definition| definition.role),
            Some(ConditionRole::Trigger { event, phase: None })
        );
    }
    assert_eq!(
        find_key(535214, "TypeIdBuffCountMoreThan")
            .map(|definition| definition.skill_action_observer),
        Some(SkillActionObserver::OpposingTeam)
    );
    assert_eq!(
        find_key(535214, "TypeIdBuffCountMoreThan").map(|definition| definition.reaction_timing),
        Some(ReactionTimingPolicy::Fixed(ReactionTiming::Immediate))
    );
    assert_eq!(
        find_key(535215, "TypeIdBuffCountMoreThan").map(|definition| definition.reaction_timing),
        Some(ReactionTimingPolicy::Fixed(ReactionTiming::AfterAction))
    );
    assert_eq!(
        find_key(535303, "TypeIdBuffCountMoreThan").map(|definition| definition.reaction_timing),
        Some(ReactionTimingPolicy::Fixed(ReactionTiming::Immediate))
    );
    assert!(find_key(535216, "TypeIdBuffCountMoreThan").is_none());
}

#[test]
fn incoming_attack_modifier_conditions_keep_their_exact_side() {
    for (opcode, type_name) in [
        (204, "None"),
        (18202, "HasBuff"),
        (19202, "HasBuffId"),
        (19204, "HasBuffId"),
        (1007204, "FromBuffAndToBuff"),
        (57202, "NoBuffId"),
        (57204, "NoBuffId"),
        (25204, "UseExSkill"),
        (33204, "HurtRestraint"),
        (47204, "HurtNotRestraint"),
        (21202, "HurtMagic"),
        (53204, "HurtNumType"),
        (1204, "LifeLess"),
    ] {
        assert_eq!(
            find_key(opcode, type_name).and_then(|definition| definition.attack_modifier_side),
            Some(AttackModifierSide::IncomingTarget)
        );
    }
    assert_eq!(
        find_key(202, "None").and_then(|definition| definition.attack_modifier_side),
        None
    );
    assert_eq!(
        find_key(33201, "HurtRestraint").and_then(|definition| definition.attack_modifier_side),
        None
    );
    assert_eq!(
        find_key(18203, "HasBuff").and_then(|definition| definition.attack_modifier_side),
        None
    );
    let has_buff_203 = find_key(18203, "HasBuff").unwrap();
    assert_eq!(
        has_buff_203.role,
        ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        }
    );
    assert!(has_buff_203.filters_behavior_targets);
    assert_eq!(
        find_key(19201, "HasBuffId").and_then(|definition| definition.attack_modifier_side),
        None
    );
    let nested = ParsedCondition {
        opcode: 0,
        type_name: "Any".into(),
        kind: ParsedConditionKind::Any(vec![vec![ParsedCondition {
            opcode: 18202,
            type_name: "HasBuff".into(),
            ..ParsedCondition::always()
        }]]),
        raw_args: Vec::new(),
    };
    assert_eq!(
        attack_modifier_side(&[nested]),
        Some(AttackModifierSide::IncomingTarget)
    );
}

#[test]
fn per_team_entity_exit_count_batches_after_settlement_and_targets_owner() {
    for opcode in [613026, 613403] {
        let definition = find_key(opcode, "PerTeamEntityExitCount").unwrap();
        assert_eq!(
            definition.role,
            ConditionRole::Trigger {
                event: EventKind::EntityDied,
                phase: None,
            }
        );
        assert_eq!(
            definition.reaction_timing,
            ReactionTimingPolicy::Fixed(ReactionTiming::AfterSettlement)
        );
        assert_eq!(
            definition.reaction_multiplicity,
            ReactionMultiplicity::OncePerEventBatch
        );
        assert_eq!(definition.reaction_frame_target, ReactionFrameTarget::Owner);
    }
}

#[test]
fn round_start_post_sync_has_buff_id_keeps_its_stage_and_evaluates() {
    use crate::engine::skill::condition::{buff::BuffConditionMode, parse_conditions};

    crate::test_support::init_config();
    let definition = find_key(191041, "HasBuffId").unwrap();
    assert_eq!(
        definition.role,
        ConditionRole::Setup {
            stage: SetupStage::RoundStart,
            priority: 5,
        }
    );
    assert!(definition.filters_behavior_targets);
    assert_eq!(
        parse(191041, "HasBuffId", &["31550002".into()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![31550002],
        })
    );
    let expr = parse_conditions(config::configs::get(), "191041#31550002&191041#31550006!");
    assert_eq!(expr.len(), 2);
    assert_eq!(
        expr[1].kind,
        ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![31550006],
        }
    );
}
