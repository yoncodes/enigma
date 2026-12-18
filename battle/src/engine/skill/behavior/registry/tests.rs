use std::collections::HashSet;

use super::*;
use crate::engine::{
    event::kind::EventKind,
    skill::{
        action::SkillPhase,
        behavior::classify::{BehaviorKey, BehaviorKind, BehaviorSpec},
    },
};

#[test]
fn registry_has_unique_exact_keys() {
    let mut keys = HashSet::new();
    for definition in definitions() {
        assert!(keys.insert((definition.key.opcode, definition.key.type_name)));
        assert_eq!(
            super::super::classify::classify(definition.key.opcode, definition.key.type_name,),
            definition.kind
        );
    }
}

#[test]
fn lookup_requires_the_exact_opcode_type_pair() {
    let exact =
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new());
    let wrong_type = ParsedBehavior::from_spec(
        BehaviorSpec {
            key: BehaviorKey::new(20002, "DelExPoint"),
            kind: BehaviorKind::AddExPoint,
        },
        vec![1],
        Vec::new(),
    );

    assert_eq!(
        find(&exact).map(|definition| definition.phase),
        Some(BehaviorPhase::AfterDamage)
    );
    assert!(find(&wrong_type).is_none());
}

#[test]
fn hedone_stored_damage_settles_after_the_active_hit() {
    let definition = find_key(60332, "HedoneHurt").unwrap();

    assert_eq!(definition.kind, BehaviorKind::HedoneHurt);
    assert_eq!(definition.phase, BehaviorPhase::AfterDamage);
}

#[test]
fn consume_ex_point_validates_its_semantic_argument_shape() {
    let definition = find_key(60174, "ConsumeExPointAddAttr").unwrap();
    let supports = definition.supports.unwrap();

    assert!(supports(&ParsedBehavior::new(
        60174,
        "ConsumeExPointAddAttr",
        vec![211, 60, 1, 5, 221, 1000],
    )));
    assert!(!supports(&ParsedBehavior::new(
        60174,
        "ConsumeExPointAddAttr",
        vec![211, 60, 1, 5, 221],
    )));
    assert!(!supports(&ParsedBehavior::new(
        60174,
        "ConsumeExPointAddAttr",
        vec![205, 60, 1, 5, 221, 1000],
    )));
}

#[test]
fn unnamed_client_effect_emits_configured_strengthen_layers() {
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = crate::engine::skill::target::TargetPool::default();
    let definition = find_key(60304, "UnnamedClientEffect").expect("effect must be registered");
    let supports = definition.supports.expect("arguments must stay exact");

    assert_eq!(definition.phase, BehaviorPhase::Immediate);
    assert!(definition.destination);

    for layers in [2, 3, 4] {
        let behavior = ParsedBehavior::new(60304, "UnnamedClientEffect", vec![1, layers]);
        assert!(supports(&behavior));

        let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        let mut target = crate::engine::skill::target::TargetContext {
            runtime_target_uid: -4,
            ..Default::default()
        };
        let ops = crate::engine::skill::behavior::rule_ops(
            crate::engine::skill::behavior::BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 0,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();

        assert!(matches!(
            ops.as_slice(),
            [crate::engine::skill::rule::output::RuleOp::EffectMarker(
                crate::engine::skill::rule::output::EffectMarker {
                    target_uid: -4,
                    effect_type,
                    effect_num: 1,
                    effect_num1: Some(actual_layers),
                    config_effect: 0,
                    reserve_id: None,
                    reserve_str: None,
                },
            )] if *effect_type
                == sonettobuf::effect_type_enum::EffectType::Unnamedstrengthen as i32
                && *actual_layers == layers
        ));
    }

    for args in [vec![1], vec![1, 1], vec![1, 5], vec![2, 4], vec![1, 4, 0]] {
        assert!(!supports(&ParsedBehavior::new(
            60304,
            "UnnamedClientEffect",
            args
        )));
    }
}

#[test]
fn consumed_buff_target_expansion_runs_before_source_opening_markers() {
    let definition = find_key(60036, "ConsumeBuffChangeTargets").unwrap();
    let supports = definition.supports.unwrap();

    assert_eq!(definition.phase, BehaviorPhase::SourceOpening);
    assert!(supports(&ParsedBehavior::new(
        60036,
        "ConsumeBuffChangeTargets",
        vec![31470005, 1, 4],
    )));
    for args in [
        vec![31470005, 1],
        vec![0, 1, 4],
        vec![31470005, -1, 4],
        vec![31470005, 1, 0],
    ] {
        assert!(!supports(&ParsedBehavior::new(
            60036,
            "ConsumeBuffChangeTargets",
            args,
        )));
    }
}

#[test]
fn moxie_absorption_accepts_exact_aliases() {
    for opcode in [30002, 30011] {
        let definition = find_key(opcode, "AbsorbExPoint").unwrap();
        let supports = definition.supports.unwrap();

        assert_eq!(definition.kind, BehaviorKind::AbsorbExPoint);
        assert!(definition.destination);
        assert!(supports(&ParsedBehavior::new(
            opcode,
            "AbsorbExPoint",
            vec![1, 0]
        )));
        assert!(!supports(&ParsedBehavior::new(
            opcode,
            "AbsorbExPoint",
            vec![1]
        )));
        assert!(!supports(&ParsedBehavior::new(
            opcode,
            "AbsorbExPoint",
            vec![0, 0]
        )));
    }

    assert!(find_key(30002, "DelExPoint").is_none());
}

#[test]
fn consume_buff_reset_device_listens_to_allies_and_targets_its_owner() {
    let definition = find_key(60308, "ConsumeBuffResetDevice").unwrap();

    assert_eq!(definition.required_event, Some(EventKind::AllyAction));
    assert_eq!(definition.target_emission_mode, TargetEmissionMode::Owner);
    assert!(definition.destination);
}

#[test]
fn lethal_lost_life_settles_death_immediately() {
    assert_eq!(
        find_key(30006, "LostLife").map(|definition| definition.death_settlement),
        Some(DeathSettlement::Immediate)
    );
    assert_eq!(
        find_key(30005, "LostLife").map(|definition| definition.death_settlement),
        Some(DeathSettlement::ActionBoundary)
    );
}

#[test]
fn ezio_behaviors_accept_only_their_configured_shapes() {
    let behavior = |opcode, type_name, raw_args: &[&str]| {
        ParsedBehavior::from_spec(
            BehaviorSpec::new(opcode, type_name),
            raw_args.iter().filter_map(|raw| raw.parse().ok()).collect(),
            raw_args.iter().map(|raw| (*raw).to_owned()).collect(),
        )
    };
    let supports = |behavior: &ParsedBehavior| find(behavior).unwrap().supports.unwrap()(behavior);
    for (opcode, type_name, valid, invalid) in [
        (
            100000,
            "EzioProps",
            vec!["312301323", "312301333", "312301343", "4", "100"],
            vec!["312301323", "4", "100"],
        ),
        (
            100001,
            "EzioBigSkillTyp1",
            vec!["1400", "500", "500"],
            vec!["1400", "500"],
        ),
        (
            100002,
            "EzioBigSkillTyp2",
            vec!["1000", "500", "500"],
            vec!["0", "500", "500"],
        ),
        (100003, "EzioBigSkillEnd", vec!["9000"], vec!["9000", "1"]),
        (100014, "EzioAddSynchronization", vec!["10"], vec!["0"]),
        (100022, "EzioBigSkillCheckTimes", vec![], vec!["1"]),
        (
            100006,
            "AddBuffByHeroId",
            vec!["3122,3124", "2295033", "2295043"],
            vec!["3122,3124", "2295033"],
        ),
    ] {
        assert!(
            supports(&behavior(opcode, type_name, &valid)),
            "{type_name} {valid:?}"
        );
        assert!(
            !supports(&behavior(opcode, type_name, &invalid)),
            "{type_name} {invalid:?}"
        );
    }
}

#[test]
fn per_type_buff_team_energy_keeps_exact_shape_and_setup_parent_owner() {
    let behavior = |raw_args: &[&str]| {
        ParsedBehavior::from_spec(
            BehaviorSpec::new(60264, "PerTypeBuffAddEnergyToTeam"),
            Vec::new(),
            raw_args.iter().map(|raw| (*raw).to_owned()).collect(),
        )
    };
    let valid = behavior(&["303901411", "1", "1"]);
    let definition = find(&valid).expect("exact team-energy behavior must be registered");

    assert_eq!(definition.kind, BehaviorKind::PerTypeBuffAddEnergyToTeam);
    assert_eq!(definition.output_owner, OutputOwner::SetupParent);
    assert!(definition.destination);
    assert!(definition.supports.unwrap()(&valid));
    assert_eq!((definition.references)(&valid).buffs, vec![303901411]);

    for raw_args in [
        vec!["303901411", "1"],
        vec!["303901411", "1", "1", "0"],
        vec!["0", "1", "1"],
        vec!["303901411", "0", "1"],
        vec!["303901411", "1", "0"],
        vec!["303901411", "1", "2"],
    ] {
        assert!(!definition.supports.unwrap()(&behavior(&raw_args)));
    }

    assert!(find_key(60264, "AddTeamEnergy").is_none());
    assert!(find_key(60153, "PerTypeBuffAddEnergyToTeam").is_none());
}

#[test]
fn per_type_buff_emitter_energy_keeps_exact_positive_shape_and_destination() {
    let behavior = |raw_args: &[&str]| {
        ParsedBehavior::from_spec(
            BehaviorSpec::new(60266, "PerTypeBuffAddEnergyToEmitter"),
            Vec::new(),
            raw_args.iter().map(|raw| (*raw).to_owned()).collect(),
        )
    };
    let valid = behavior(&["303901411", "2"]);
    let definition = find(&valid).expect("exact emitter-energy behavior must be registered");

    assert_eq!(definition.kind, BehaviorKind::PerTypeBuffAddEnergyToEmitter);
    assert!(definition.destination);
    assert!(definition.supports.unwrap()(&valid));
    assert_eq!((definition.references)(&valid).buffs, vec![303901411]);

    for raw_args in [
        vec!["303901411"],
        vec!["303901411", "2", "1"],
        vec!["0", "2"],
        vec!["303901411", "0"],
        vec!["303901411", "-1"],
        vec!["-1", "2"],
    ] {
        assert!(!definition.supports.unwrap()(&behavior(&raw_args)));
    }

    assert!(find_key(60266, "PerTypeBuffAddEnergyToTeam").is_none());
    assert!(find_key(60264, "PerTypeBuffAddEnergyToEmitter").is_none());
}

#[test]
fn hero_action_point_bonus_keeps_its_exact_registry_key() {
    let definition = find_key(50006, "AddActHero").unwrap();

    assert_eq!(definition.kind, BehaviorKind::AddActHero);
    assert!(definition.round_modifier_only);
    assert!(find_key(50006, "AddAct").is_none());
    assert!(find_key(40003, "AddActHero").is_none());
}

#[test]
fn resource_spend_buff_grant_keeps_its_exact_behavior_key() {
    let definition = find_key(2, "AddBuffPowerUse").unwrap();

    assert_eq!(definition.kind, BehaviorKind::AddBuffPowerUse);
    assert_eq!(definition.phase, BehaviorPhase::AfterDamage);
    assert!(definition.destination);
    assert!(find_key(2, "AddBuff").is_none());
    assert!(find_key(1, "AddBuffPowerUse").is_none());
}

#[test]
fn ignore_beat_back_is_an_exact_argumentless_modifier() {
    let definition = find_key(60054, "IgnoreBeatBack").unwrap();
    let supports = definition.supports.unwrap();

    assert_eq!(definition.kind, BehaviorKind::IgnoreBeatBack);
    assert!(supports(&ParsedBehavior::new(
        60054,
        "IgnoreBeatBack",
        Vec::new()
    )));
    assert!(!supports(&ParsedBehavior::new(
        60054,
        "IgnoreBeatBack",
        vec![1]
    )));
    assert!(find_key(60054, "IgnoreRebound").is_none());
}

#[test]
fn set_extra_type_keeps_its_exact_current_action_destination() {
    let definition = find_key(60271, "SetExtraType").unwrap();
    let supports = definition.supports.unwrap();

    assert_eq!(definition.kind, BehaviorKind::SetExtraType);
    assert_eq!(definition.phase, BehaviorPhase::Immediate);
    assert!(definition.destination);
    assert!(definition.collect_attack_modifier.is_none());
    assert!(supports(&ParsedBehavior::new(
        60271,
        "SetExtraType",
        vec![1]
    )));
    assert!(supports(&ParsedBehavior::new(
        60271,
        "SetExtraType",
        vec![3]
    )));
    assert!(!supports(&ParsedBehavior::new(
        60271,
        "SetExtraType",
        vec![2]
    )));
    assert!(!supports(&ParsedBehavior::new(
        60271,
        "SetExtraType",
        vec![1, 3]
    )));
    assert!(find_key(60271, "SkillExtraType").is_none());
}

#[test]
fn implemented_skill_casts_own_destinations_but_unimplemented_siblings_do_not() {
    for (opcode, type_name) in [
        (50008, "DirectUseSkill"),
        (50012, "DirectUseSkillNoAct"),
        (50038, "DirectUseSkillNoAct2"),
        (50010, "DirectUseGroupAndStarSkill"),
        (60188, "ConsumePowerUseSkill"),
        (60225, "RandomUseSkill"),
        (60172, "Drive"),
    ] {
        assert!(find_key(opcode, type_name).unwrap().destination);
    }
    assert!(find_key(60053, "DirectUseSkill2").unwrap().destination);
}

#[test]
fn per_consume_ex_point_direct_use_skill_keeps_the_two_argument_shapes_distinct() {
    let behavior = |args| ParsedBehavior::new(60262, "PerConsumeExPointDirectUseSkill", args);
    let valid = behavior(vec![5, 31100521, 0, 31100201, 1]);
    let definition = find(&valid).expect("exact ExPoint behavior must be registered");

    assert_eq!(
        definition.kind,
        BehaviorKind::PerConsumeExPointDirectUseSkill
    );
    assert!(definition.destination);
    assert!(definition.supports.unwrap()(&valid));
    assert!(crate::engine::skill::behavior::is_supported(&valid));
    let references = (definition.references)(&valid);
    assert_eq!(references.skills, vec![31100521]);
    assert_eq!(references.buffs, vec![31100201]);
    assert!(definition.supports.unwrap()(&behavior(vec![
        5, 31100521, 0, 31100202, 1
    ])));

    for invalid in [
        vec![5, 31100521, 0, 31100201],
        vec![5, 31100521, 1, 31100201, 1],
        vec![3, 31100521, 0, 31100201, 1],
        vec![5, 31100521, 0, 31100201, 2],
        vec![0, 31100521, 0, 31100201, 1],
        vec![5, 0, 0, 31100201, 1],
        vec![5, 31100521, 0, 0, 1],
        vec![5, 31100521, 0, 31100201, 0],
    ] {
        let invalid = behavior(invalid);
        assert!(!definition.supports.unwrap()(&invalid));
        assert!(!crate::engine::skill::behavior::is_supported(&invalid));
    }

    let marked_ultimate = behavior(vec![6, 30920156, 1, 30920103]);
    assert!(crate::engine::skill::behavior::is_supported(
        &marked_ultimate
    ));
    let references = (definition.references)(&marked_ultimate);
    assert_eq!(references.skills, vec![30920156]);
    assert_eq!(references.buffs, vec![30920103]);

    assert!(find_key(60262, "ConsumeExPointDirectUseSkill").is_none());
    assert!(find_key(50036, "PerConsumeExPointDirectUseSkill").is_none());
}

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

#[test]
fn conduit_rate_runs_after_the_attack_start_reactions() {
    let definition = find_key(100030, "TwinsUpByCounter").unwrap();

    assert_eq!(definition.condition_route_override, None);
    assert_eq!(definition.phase, SkillPhase::Immediate);
}

#[test]
fn summon_routes_opening_buff_gates_to_source_opening() {
    use crate::engine::skill::effect::SkillEffectCatalog;

    crate::test_support::init_config();
    let definition = find_key(60008, "Summon").unwrap();
    let Some(ConditionRouteOverride::Triggers(triggers)) = definition.condition_route_override
    else {
        panic!(
            "expected ConditionRouteOverride::Triggers on Summon, got {:?}",
            definition.condition_route_override
        );
    };
    assert_eq!(
        triggers,
        &[
            crate::engine::skill::rule::route::ConditionTrigger {
                key: DefinitionKey::new(57201, "NoBuffId"),
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::SourceOpening),
            },
            crate::engine::skill::rule::route::ConditionTrigger {
                key: DefinitionKey::new(19201, "HasBuffId"),
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::SourceOpening),
            },
        ]
    );

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [109400108], []);
    assert!(
        catalog.issues(109400108).is_empty(),
        "unexpected catalog issues for 109400108: {:?}",
        catalog.issues(109400108)
    );
    let effect = catalog.get(109400108).unwrap();
    for slot in &effect.slots[..5] {
        assert_eq!(
            slot.active_phases().unwrap(),
            vec![SkillPhase::SourceOpening]
        );
    }
}

#[test]
fn attack_start_damage_precedes_the_casts_energy_consumption() {
    use crate::engine::skill::{condition::parse_conditions, rule::route::ConditionRoute};

    crate::test_support::init_config();
    let db = config::configs::get();
    let phase = |condition, behavior| {
        let conditions = parse_conditions(db, condition);
        let route = ConditionRoute::compile_for_behavior(&conditions, &behavior).unwrap();
        route.branches[0].subscriptions()[0].phase
    };

    assert_eq!(
        phase("501201", BehaviorSpec::new(30014, "OriginDamage")),
        Some(SkillPhase::SourceOpening)
    );
    assert_eq!(
        phase("203", BehaviorSpec::new(100031, "TwinsPowerUp")),
        Some(SkillPhase::Immediate)
    );
    assert_eq!(
        phase(
            "501201",
            BehaviorSpec::new(60065, "AttrFixByBurnLayerAndExtraBurnHurt")
        ),
        Some(SkillPhase::Immediate)
    );
}

#[test]
fn channel_duration_reduction_keeps_its_exact_identity_and_phase() {
    let definition = find_key(60094, "ReduceCastChannelCount").unwrap();
    let supports = definition.supports.unwrap();

    assert_eq!(definition.kind, BehaviorKind::ReduceCastChannelCount);
    assert_eq!(definition.phase, BehaviorPhase::AfterDamage);
    assert!(supports(&ParsedBehavior::new(
        60094,
        "ReduceCastChannelCount",
        vec![31000131, 1],
    )));
    assert!(!supports(&ParsedBehavior::new(
        60094,
        "ReduceCastChannelCount",
        vec![31000131, -1],
    )));
    assert!(find_key(60094, "ReduceCastChannelCount2").is_none());
}

#[test]
fn attribute_damage_is_an_exact_targeted_genesis_route() {
    let definition = find_key(10006, "Damage").unwrap();
    let supported = ParsedBehavior::from_spec(
        BehaviorSpec::new(10006, "Damage"),
        vec![1, crate::engine::entity::attr::AttrId::Hp.id(), 100],
        Vec::new(),
    );

    assert!(definition.destination);
    assert!(definition.supports.unwrap()(&supported));
    for args in [
        vec![0, crate::engine::entity::attr::AttrId::Hp.id(), 100],
        vec![1, crate::engine::entity::attr::AttrId::Attack.id(), 100],
        vec![1, crate::engine::entity::attr::AttrId::Hp.id(), 200],
    ] {
        assert!(!definition.supports.unwrap()(&ParsedBehavior::from_spec(
            BehaviorSpec::new(10006, "Damage"),
            args,
            Vec::new(),
        )));
    }
    assert!(find_key(10006, "Damage2").is_none());
}

#[test]
fn bloodlust_requires_one_positive_damage_rate() {
    let definition = find_key(20010, "Bloodlust").unwrap();
    let supports = definition.supports.unwrap();
    let behavior = |args| ParsedBehavior::new(20010, "Bloodlust", args);

    assert!(supports(&behavior(vec![300])));
    assert!(!supports(&behavior(Vec::new())));
    assert!(!supports(&behavior(vec![300, 1])));
    assert!(!supports(&behavior(vec![0])));
    assert!(!supports(&behavior(vec![-1])));
}

#[test]
fn resource_driven_behaviors_validate_their_configured_operands() {
    let supports = |opcode, type_name, args, raw_args| {
        let behavior =
            ParsedBehavior::from_spec(BehaviorSpec::new(opcode, type_name), args, raw_args);
        find(&behavior).unwrap().supports.unwrap()(&behavior)
    };

    assert!(supports(
        60142,
        "ConsumePowerAddBuff",
        vec![2],
        vec!["2".into(), "31170011".into()]
    ));
    assert!(!supports(
        60142,
        "ConsumePowerAddBuff",
        vec![2],
        vec!["2".into(), "".into()]
    ));
    assert!(supports(60152, "AddEmitterEnergy", vec![6], Vec::new()));
    assert!(!supports(60152, "AddEmitterEnergy", vec![-1], Vec::new()));
    assert!(supports(
        60187,
        "AddPowerByCritCount",
        vec![2, 1],
        Vec::new()
    ));
    assert!(supports(
        60188,
        "ConsumePowerUseSkill",
        vec![2, 311701210],
        Vec::new()
    ));
    assert!(supports(
        60189,
        "AddEnergyToCard",
        vec![1, -1, 1],
        Vec::new()
    ));
    assert!(!supports(
        60189,
        "AddEnergyToCard",
        vec![1, 1, 1],
        Vec::new()
    ));
    assert!(supports(
        100004,
        "AddAdrenalineExPoint",
        vec![1],
        Vec::new()
    ));
    assert!(!supports(
        100004,
        "AddAdrenalineExPoint",
        vec![0],
        Vec::new()
    ));
    assert!(supports(100005, "Assassinate", Vec::new(), Vec::new()));
    assert!(!supports(100005, "Assassinate", vec![1], Vec::new()));
}

#[test]
fn card_consumption_reward_requires_three_rank_values_or_the_destroy_only_shape() {
    let supports = |raw_args: &[&str]| {
        let behavior = ParsedBehavior::from_spec(
            BehaviorSpec::new(60222, "ConsumeCardAddBuff"),
            Vec::new(),
            raw_args.iter().map(|value| (*value).to_owned()).collect(),
        );
        find(&behavior)
            .and_then(|definition| definition.supports)
            .is_some_and(|supports| supports(&behavior))
    };

    assert!(supports(&["31280113", "20,30,50"]));
    assert!(supports(&["0", "0,0,0"]));
    assert!(!supports(&["31280113", "20,30"]));
    assert!(!supports(&["31280113", "20,0,50"]));
    assert!(!supports(&["0", "20,30,50"]));
    assert!(!supports(&["31280113", "20,30,50", "1"]));
    assert!(find_key(60222, "ConsumeCardAddBuff2").is_none());
}

#[test]
fn add_team_energy_is_parent_owned_only_during_setup() {
    let definition = find_key(60153, "AddTeamEnergy").unwrap();

    assert_eq!(definition.output_owner, OutputOwner::SetupParent);
    assert_eq!(
        definition.output_owner.resolve(None, true),
        OutputOwner::Parent
    );
    assert_eq!(
        definition.output_owner.resolve(None, false),
        OutputOwner::Skill
    );
}

#[test]
fn conduit_ex_point_is_owned_by_its_trigger() {
    let definition = find_key(60292, "AddDeviceExPoint").unwrap();

    assert_eq!(
        definition.output_owner,
        OutputOwner::SetupOrFinalSettlementParent
    );
    assert_eq!(
        definition.output_owner.resolve(None, true),
        OutputOwner::Parent
    );
    assert_eq!(
        definition
            .output_owner
            .resolve(Some(EventKind::RoundEndFinalSettlement), false),
        OutputOwner::Parent
    );
    assert_eq!(
        definition
            .output_owner
            .resolve(Some(EventKind::RoundEndAfterSideFinalExpiry), false),
        OutputOwner::Parent
    );
    assert_eq!(
        definition
            .output_owner
            .resolve(Some(EventKind::SkillAction), false),
        OutputOwner::Skill
    );
    assert_eq!(
        definition.output_owner.resolve(None, false),
        OutputOwner::Skill
    );
    assert_eq!(
        definition.reaction_frame_scope,
        Some(crate::engine::skill::condition::registry::ReactionFrameScope::Causing)
    );
}

#[test]
fn readiness_requires_and_runs_the_exact_argument_validator() {
    let valid = ParsedBehavior::from_spec(
        BehaviorSpec::new(60259, "SupplyShield2"),
        vec![31270012, 102, 1800, 0, 102, 6500, 201, 900],
        Vec::new(),
    );
    let malformed = ParsedBehavior::from_spec(
        BehaviorSpec::new(60259, "SupplyShield2"),
        vec![31270012, 102, 1800],
        Vec::new(),
    );
    let shield = find(&valid).unwrap();
    let add_buff = find_key(1, "AddBuff").unwrap();

    assert_eq!(add_buff.phase, BehaviorPhase::Immediate);
    assert!(shield.supports.is_some_and(|supports| supports(&valid)));
    assert!(!shield.supports.is_some_and(|supports| supports(&malformed)));
    assert!(
        add_buff
            .supports
            .is_some_and(|supports| supports(&ParsedBehavior::new(1, "AddBuff", vec![123])))
    );
    assert!(
        !add_buff
            .supports
            .is_some_and(|supports| supports(&ParsedBehavior::new(1, "AddBuff", Vec::new())))
    );
}

#[test]
fn field_transfer_behaviors_validate_grouped_marker_arguments() {
    let cases = [
        (
            60202,
            "AddSkillRateBySpecialCount",
            vec!["250", "31070111,31070121"],
        ),
        (
            60204,
            "AddBuffSpecialCount",
            vec!["5", "31070111,31070121,31070131"],
        ),
        (
            60205,
            "AddBuffAndAddSpecialCount",
            vec!["90071", "5", "1", "31070111,31070121,31070131"],
        ),
    ];

    for (opcode, type_name, raw_args) in cases {
        let behavior = ParsedBehavior::from_spec(
            BehaviorSpec::new(opcode, type_name),
            Vec::new(),
            raw_args.into_iter().map(str::to_owned).collect(),
        );
        assert!(
            find(&behavior)
                .and_then(|definition| definition.supports)
                .is_some_and(|supports| supports(&behavior))
        );
    }
}

#[test]
fn configured_skill_without_a_target_override_emits_once_per_slot() {
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(50012, "DirectUseSkillNoAct"),
        vec![434725, 1],
        Vec::new(),
    );

    assert_eq!(
        find(&behavior).unwrap().target_emission_mode,
        TargetEmissionMode::Once
    );
}

#[test]
fn add_buff_duration_uses_the_normal_per_target_owner() {
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60145, "AddBuffDuration"),
        vec![5001, 3],
        Vec::new(),
    );

    assert_eq!(
        find(&behavior).unwrap().target_emission_mode,
        TargetEmissionMode::Each
    );
}

#[test]
fn heal_and_after_hit_consequence_flags_are_declared_on_their_entries() {
    let mut heals = definitions()
        .filter(|definition| definition.heals)
        .map(|definition| definition.key.opcode)
        .collect::<Vec<_>>();
    heals.sort_unstable();
    assert_eq!(
        heals,
        [20001, 20016, 20018, 60179, 60209, 60232, 60309, 90001]
    );
    let mut consequences = definitions()
        .filter_map(|definition| {
            definition
                .after_hit_consequence
                .map(|policy| (definition.key.opcode, policy))
        })
        .collect::<Vec<_>>();
    consequences.sort_unstable_by_key(|(opcode, _)| *opcode);
    assert_eq!(
        consequences,
        [
            (
                50008,
                crate::engine::skill::condition::registry::ConsequencePolicy::AfterHitCast
            ),
            (
                60010,
                crate::engine::skill::condition::registry::ConsequencePolicy::AfterHitCastCleanup
            ),
        ]
    );
}

#[test]
fn only_bloodlust_replaces_the_generic_leech() {
    let replacing = definitions()
        .filter(|definition| definition.replaces_generic_leech)
        .map(|definition| definition.key)
        .collect::<Vec<_>>();
    assert_eq!(replacing, [DefinitionKey::new(20010, "Bloodlust")]);
}

#[test]
fn equal_threshold_limit_sharing_is_declared_on_its_life_less_conditions() {
    let mut sharing = crate::engine::skill::condition::registry::definitions()
        .filter(|definition| definition.shares_limit_with_equal_threshold)
        .map(|definition| definition.key)
        .collect::<Vec<_>>();
    sharing.sort_unstable_by_key(|key| key.opcode);
    assert_eq!(
        sharing,
        [
            DefinitionKey::new(1104, "LifeLess"),
            DefinitionKey::new(1209, "LifeLess"),
            DefinitionKey::new(1304, "LifeLess"),
        ]
    );
}

#[test]
fn only_the_magic_circle_condition_opens_a_field_level_grant() {
    let opening = crate::engine::skill::condition::registry::definitions()
        .filter(|definition| definition.opens_field_level_grant)
        .map(|definition| definition.key)
        .collect::<Vec<_>>();
    assert_eq!(opening, [DefinitionKey::new(711039, "AddMagicCircle")]);
}

#[test]
fn only_add_ex_point_defers_its_self_overflow_storage() {
    let deferring = definitions()
        .filter(|definition| definition.defers_self_overflow_storage)
        .map(|definition| definition.key)
        .collect::<Vec<_>>();
    assert_eq!(deferring, [DefinitionKey::new(20002, "AddExPoint")]);
}
