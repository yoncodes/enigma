use super::*;
use crate::engine::{
    event::kind::EventKind,
    skill::behavior::classify::{BehaviorKey, BehaviorKind, BehaviorSpec},
};
use std::collections::HashSet;

#[test]
fn registry_has_unique_exact_keys() {
    let mut keys = HashSet::new();
    for definition in definitions() {
        assert!(keys.insert((definition.key.opcode, definition.key.type_name)));
        assert_eq!(
            super::super::super::classify::classify(
                definition.key.opcode,
                definition.key.type_name,
            ),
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
                    buff_act_id: None,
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
        find_key(60310, "LostLife").map(|definition| definition.death_settlement),
        Some(DeathSettlement::Immediate)
    );
    assert_eq!(
        find_key(60018, "Kill").map(|definition| definition.death_settlement),
        Some(DeathSettlement::Immediate)
    );
    assert_eq!(
        find_key(30014, "OriginDamage").map(|definition| definition.death_settlement),
        Some(DeathSettlement::Immediate)
    );
    assert_eq!(
        find_key(60052, "OriginDamageFromInjuryBankBuff")
            .map(|definition| definition.death_settlement),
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
