use super::*;
use crate::engine::{
    event::kind::EventKind,
    skill::{
        action::SkillPhase,
        behavior::classify::{BehaviorKind, BehaviorSpec},
    },
};

#[test]
fn consumed_buff_rate_keeps_its_exact_nonnegative_count_grammar() {
    let definition = find_key(60034, "ConsumeBuffUpSkillDamageRate").unwrap();
    let supports = definition.supports.unwrap();

    for args in [vec![90071, 0, 600], vec![90071, 5, 1500]] {
        assert!(supports(&ParsedBehavior::new(
            60034,
            "ConsumeBuffUpSkillDamageRate",
            args,
        )));
    }
    for args in [
        vec![],
        vec![0, 5, 600],
        vec![90071, -1, 600],
        vec![90071, 5, 0],
        vec![90071, 5, 600, 1],
    ] {
        assert!(!supports(&ParsedBehavior::new(
            60034,
            "ConsumeBuffUpSkillDamageRate",
            args,
        )));
    }
    assert!(find_key(60034, "ConsumeBuffChangeTargets").is_none());
}

#[test]
fn direct_use_big_skill_is_argumentless() {
    let definition = find_key(60175, "DirectUseBigSkill").unwrap();
    let supports = definition.supports.unwrap();

    assert!(supports(&ParsedBehavior::new(
        60175,
        "DirectUseBigSkill",
        Vec::new()
    )));
    assert!(!supports(&ParsedBehavior::new(
        60175,
        "DirectUseBigSkill",
        vec![1]
    )));
}

#[test]
fn consume_buff_use_skill_two_keeps_group_and_rank_shape() {
    let valid = ParsedBehavior::new(60128, "ConsumeBuffUseSkill2", vec![30470171, 1, 2, 1]);
    let definition = find(&valid).expect("exact consume-and-cast behavior must be registered");

    assert_eq!(definition.kind, BehaviorKind::ConsumeBuffUseSkill2);
    assert!(definition.supports.unwrap()(&valid));
    assert_eq!((definition.references)(&valid).buffs, vec![30470171]);
    assert!(!definition.supports.unwrap()(&ParsedBehavior::new(
        60128,
        "ConsumeBuffUseSkill2",
        vec![30470171, 1, 3, 1],
    )));
    assert!(find_key(60128, "ConsumeBuffUseSkill").is_none());
}

#[test]
fn destination_readiness_belongs_to_the_exact_registry_row() {
    let root_add =
        ParsedBehavior::from_spec(BehaviorSpec::new(1, "AddBuff"), vec![100, 1], Vec::new());
    let specialized_add = ParsedBehavior::from_spec(
        BehaviorSpec::new(20005, "AddBuffRound"),
        vec![100, 1],
        Vec::new(),
    );

    assert!(find(&root_add).unwrap().destination);
    assert_eq!(
        find(&root_add).unwrap().fire_count_mode,
        FireCountMode::Transfer
    );
    assert!(find(&specialized_add).unwrap().destination);
    assert_eq!(
        find(&specialized_add).unwrap().fire_count_mode,
        FireCountMode::Transfer
    );

    for (opcode, type_name) in [
        (20010, "Bloodlust"),
        (60242, "CrystalReuse"),
        (60243, "CrystalAddSkillRate"),
        (60244, "CrystalAddCardRank"),
    ] {
        assert!(find_key(opcode, type_name).unwrap().destination);
    }
}

#[test]
fn noncritical_healing_transfers_the_configured_occurrence_count() {
    let heal = find_key(20016, "HealCantCrit").unwrap();
    assert_eq!(heal.fire_count_mode, FireCountMode::Transfer);
}

#[test]
fn crystal_skill_rate_validates_its_halo_payload() {
    let definition = find_key(60243, "CrystalAddSkillRate").unwrap();
    let valid = ParsedBehavior::new(
        60243,
        "CrystalAddSkillRate",
        vec![4, 1_000_000, 4, 31_340_001, 2],
    );

    assert!(definition.supports.is_some_and(|supports| supports(&valid)));
    assert!(find_key(60243, "CrystalAddCardRank").is_none());
    for args in [
        vec![4, 1_000_000, 4, 31_340_001],
        vec![4, 1_000_000, 4, 31_340_001, 0],
        vec![4, 1_000_000, 4, 31_340_001, 2, 1],
    ] {
        let unsupported = ParsedBehavior::new(60243, "CrystalAddSkillRate", args);
        assert!(
            !definition
                .supports
                .is_some_and(|supports| supports(&unsupported))
        );
    }
}

#[test]
fn crystal_reuse_validates_chance_skill_and_lane() {
    let definition = find_key(60242, "CrystalReuse").unwrap();
    for lane in [1, 10] {
        let valid = ParsedBehavior::new(60242, "CrystalReuse", vec![334, 31340152, lane]);
        assert!(definition.supports.is_some_and(|supports| supports(&valid)));
        assert!(crate::engine::skill::behavior::is_supported(&valid));
    }
    for args in [
        vec![],
        vec![334, 31340152],
        vec![0, 31340152, 1],
        vec![1001, 31340152, 1],
        vec![334, 0, 1],
        vec![334, 31340152, 0],
        vec![334, 31340152, 4],
        vec![334, 31340152, 1, 0],
    ] {
        let unsupported = ParsedBehavior::new(60242, "CrystalReuse", args);
        assert!(
            !definition
                .supports
                .is_some_and(|supports| supports(&unsupported))
        );
        assert!(!crate::engine::skill::behavior::is_supported(&unsupported));
    }
}

#[test]
fn powerful_poison_conversion_keeps_exact_identity_and_positive_shape() {
    let definition = find_key(60284, "PoisonConvertToPowerfulPoisonBuff").unwrap();
    let valid = ParsedBehavior::new(
        60284,
        "PoisonConvertToPowerfulPoisonBuff",
        vec![6, 31420003],
    );

    assert_eq!(
        definition.kind,
        BehaviorKind::PoisonConvertToPowerfulPoisonBuff
    );
    assert_eq!(definition.phase, BehaviorPhase::AfterDamage);
    assert!(definition.destination);
    assert!(definition.supports.is_some_and(|supports| supports(&valid)));
    assert!(crate::engine::skill::behavior::is_supported(&valid));
    assert_eq!((definition.references)(&valid).buffs, vec![31420003]);
    for args in [
        Vec::new(),
        vec![6],
        vec![0, 31420003],
        vec![6, 0],
        vec![6, 31420003, 1],
    ] {
        let unsupported = ParsedBehavior::new(60284, "PoisonConvertToPowerfulPoisonBuff", args);
        assert!(
            !definition
                .supports
                .is_some_and(|supports| supports(&unsupported))
        );
        assert!(!crate::engine::skill::behavior::is_supported(&unsupported));
    }
    assert!(find_key(60284, "PoisonConvertToTargetBuff").is_none());
    assert!(find_key(60110, "PoisonConvertToPowerfulPoisonBuff").is_none());
}

#[test]
fn planet_removal_keeps_its_exact_behavior_identity() {
    let definition = find_key(60252, "DisperseForce3").unwrap();
    let valid = ParsedBehavior::from_spec(
        BehaviorSpec::new(60252, "DisperseForce3"),
        vec![307002112, 307002212, 307001312],
        vec!["307002112".into(), "307002212".into(), "307001312".into()],
    );

    assert_eq!(definition.kind, BehaviorKind::DisperseForce3);
    assert_eq!(definition.phase, BehaviorPhase::Immediate);
    assert!(definition.destination);
    assert!(definition.supports.is_some_and(|supports| supports(&valid)));
    for args in [
        Vec::new(),
        vec![307002112],
        vec![307002112, 307002212],
        vec![307002112, 307002212, 0],
        vec![307002112, 307002212, -1],
        vec![307002112, 307002212, 307001312, 307001412],
    ] {
        let unsupported = ParsedBehavior::new(60252, "DisperseForce3", args);
        assert!(
            !definition
                .supports
                .is_some_and(|supports| supports(&unsupported))
        );
    }
    let grouped = ParsedBehavior::from_spec(
        BehaviorSpec::new(60252, "DisperseForce3"),
        vec![307001312],
        vec!["307002112,307002212".into(), "307001312".into()],
    );
    assert!(
        !definition
            .supports
            .is_some_and(|supports| supports(&grouped))
    );
    assert!(find_key(60252, "DisperseForce2").is_none());
    assert!(find_key(60010, "DisperseForce3").is_none());
}

#[test]
fn contract_offer_keeps_its_exact_argumentless_key() {
    let definition = find_key(60092, "NotifyHeroContract").unwrap();
    let supports = definition.supports.unwrap();

    assert_eq!(definition.kind, BehaviorKind::NotifyHeroContract);
    assert!(definition.destination);
    assert!(supports(&ParsedBehavior::new(
        60092,
        "NotifyHeroContract",
        Vec::new()
    )));
    assert!(!supports(&ParsedBehavior::new(
        60092,
        "NotifyHeroContract",
        vec![1]
    )));
    assert!(find_key(60092, "ContractEndClearBuff").is_none());
}

#[test]
fn contract_cleanup_keeps_its_exact_paired_buff_lists() {
    let definition = find_key(60093, "ContractEndClearBuff").unwrap();
    let supports = definition.supports.unwrap();
    let valid = ParsedBehavior::from_spec(
        BehaviorSpec::new(60093, "ContractEndClearBuff"),
        Vec::new(),
        vec!["11,12".into(), "21,22".into()],
    );

    assert_eq!(definition.kind, BehaviorKind::ContractEndClearBuff);
    assert!(definition.destination);
    assert!(supports(&valid));
    assert!(!supports(&ParsedBehavior::from_spec(
        BehaviorSpec::new(60093, "ContractEndClearBuff"),
        Vec::new(),
        vec!["11,12".into()],
    )));
    assert!(!supports(&ParsedBehavior::from_spec(
        BehaviorSpec::new(60093, "ContractEndClearBuff"),
        Vec::new(),
        vec!["11,12".into(), "21,22".into(), "31".into()],
    )));
    assert!(find_key(60093, "NotifyHeroContract").is_none());
}

#[test]
fn random_buff_type_pool_keeps_its_exact_identity() {
    let definition = find_key(20022, "AddBuffRanTypeId").unwrap();

    assert_eq!(definition.kind, BehaviorKind::AddBuffRanTypeId);
    assert!(definition.destination);
    assert!(find_key(20022, "AddBuffRanId").is_none());

    let group_def = find_key(20023, "AddBuffRanTypeGroup").unwrap();
    assert_eq!(group_def.kind, BehaviorKind::AddBuffRanTypeGroup);
    assert!(group_def.destination);
    assert!(find_key(20023, "AddBuffRanTypeId").is_none());
}

#[test]
fn remove_buff_use_skill_keeps_its_exact_identity_and_phase() {
    let definition = find_key(50018, "RemoveBuffUseSkill").unwrap();

    assert_eq!(definition.kind, BehaviorKind::RemoveBuffUseSkill);
    assert_eq!(definition.phase, BehaviorPhase::AfterDamage);
    assert!(find_key(50018, "ConsumeBuffUseSkill").is_none());
}

#[test]
fn remove_buff_to_enchant_keeps_its_exact_configured_shape() {
    let definition = find_key(60285, "RemoveBuffToEnchant").unwrap();
    let supports = definition.supports.unwrap();

    assert_eq!(definition.kind, BehaviorKind::RemoveBuffToEnchant);
    assert_eq!(definition.phase, BehaviorPhase::Immediate);
    assert!(definition.destination);
    assert!(supports(&ParsedBehavior::new(
        60285,
        "RemoveBuffToEnchant",
        vec![31420001, 10011, 1],
    )));
    assert!(!supports(&ParsedBehavior::new(
        60285,
        "RemoveBuffToEnchant",
        vec![31420001, 10002, 1],
    )));
    assert!(!supports(&ParsedBehavior::new(
        60285,
        "RemoveBuffToEnchant",
        vec![31420001, 10011, 3],
    )));
    assert!(find_key(60285, "Enchant").is_none());
}

#[test]
fn special_temporary_card_keeps_its_exact_identity_and_arguments() {
    let definition = find_key(60300, "AddSpTempCard2").unwrap();
    let supports = definition.supports.unwrap();

    assert_eq!(definition.kind, BehaviorKind::AddSpTempCard2);
    assert_eq!(definition.phase, BehaviorPhase::Immediate);
    assert!(definition.destination);
    assert!(supports(&ParsedBehavior::new(
        60300,
        "AddSpTempCard2",
        vec![31446013]
    )));
    assert!(!supports(&ParsedBehavior::new(
        60300,
        "AddSpTempCard2",
        vec![0]
    )));
    assert!(!supports(&ParsedBehavior::new(
        60300,
        "AddSpTempCard2",
        vec![31446013, 1],
    )));
    assert!(find_key(60300, "AddSpTempCard").is_none());
}

#[test]
fn generic_temporary_card_keeps_its_exact_identity_and_arguments() {
    let definition = find_key(50031, "AddSpTempCard").unwrap();
    let supports = definition.supports.unwrap();

    assert_eq!(definition.kind, BehaviorKind::AddSpTempCard);
    assert_eq!(definition.phase, BehaviorPhase::Immediate);
    assert!(definition.destination);
    assert_eq!(
        definition.condition_route_override,
        Some(ConditionRouteOverride::Trigger {
            key: DefinitionKey::new(19106, "HasBuffId"),
            event: EventKind::RoundStartCard,
            phase: None,
        })
    );
    assert!(supports(&ParsedBehavior::new(
        50031,
        "AddSpTempCard",
        vec![31446013]
    )));
    assert!(!supports(&ParsedBehavior::new(
        50031,
        "AddSpTempCard",
        vec![0]
    )));
    assert!(!supports(&ParsedBehavior::new(
        50031,
        "AddSpTempCard",
        vec![31446013, 1],
    )));
    assert!(find_key(50031, "AddSpTempCard2").is_none());
}

#[test]
fn conduit_group_change_uses_its_buff_gate_as_an_after_hit_driver() {
    let definition = find_key(60293, "SetDeviceSkillIndex").unwrap();

    assert_eq!(
        definition.condition_route_override,
        Some(ConditionRouteOverride::Trigger {
            key: DefinitionKey::new(19210, "HasBuffId"),
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::AfterHit),
        })
    );
}

#[test]
fn power_change_uses_its_buff_gate_as_a_pre_effect_driver() {
    crate::test_support::init_config();
    let conditions = crate::engine::skill::condition::parse_conditions(
        config::configs::get(),
        "19201#109320109|19201#109320110",
    );
    let route = crate::engine::skill::rule::route::ConditionRoute::compile_for_behavior(
        &conditions,
        &BehaviorSpec::new(50017, "ChangePower"),
    )
    .unwrap();

    assert_eq!(route.branches.len(), 2);
    for branch in route.branches {
        assert_eq!(
            branch.subscriptions(),
            vec![crate::engine::skill::rule::route::ConditionTrigger {
                key: DefinitionKey::new(19201, "HasBuffId"),
                event: EventKind::SkillEffectStarted,
                phase: Some(SkillPhase::Immediate),
            }]
        );
    }
}
