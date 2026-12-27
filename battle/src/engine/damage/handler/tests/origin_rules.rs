use super::*;
use crate::engine::fight::versions::FightVersion;

#[test]
fn origin_damage_accepts_only_a_known_basis_attribute_and_nonnegative_rate() {
    assert!(supports_origin_damage(&ParsedBehavior::from_spec(
        BehaviorSpec::new(30014, "OriginDamage"),
        vec![0, AttrId::Hp.id(), 200],
        Vec::new(),
    )));
    assert!(!supports_origin_damage(&ParsedBehavior::from_spec(
        BehaviorSpec::new(30014, "OriginDamage"),
        vec![2, AttrId::Hp.id(), 200],
        Vec::new(),
    )));
    assert!(supports_origin_damage(&ParsedBehavior::from_spec(
        BehaviorSpec::new(30015, "OriginDamageCanCrit"),
        vec![0, AttrId::Attack.id(), 400],
        Vec::new(),
    )));
}

#[test]
fn origin_damage_routes_exact_max_hp_basis_through_the_behavior_registry() {
    init_config();
    let mut source = entity(10, 1, 1, 100, 100);
    source.current_hp = Some(2_000);
    source.attr.as_mut().unwrap().hp = Some(2_000);
    let mut target_entity = entity(-1, 2, 1, 1_000, 100);
    target_entity.buffs = vec![BuffInfo {
        uid: Some(1),
        buff_id: Some(2112021),
        from_uid: Some(-1),
        duration: Some(1),
        ..Default::default()
    }];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target_entity],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(30014, "OriginDamage"),
        vec![0, AttrId::Hp.id(), 200],
        Vec::new(),
    );
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    behavior.effect_id = 23;
    let mut target = TargetContext {
        active_skill_id: 1,
        ..Default::default()
    };

    let ops = crate::engine::skill::behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 1,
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

    let [RuleOp::Command(BattleCommand::Hp(command))] = ops.as_slice() else {
        panic!("expected one HP command, got {ops:#?}");
    };
    assert!(matches!(
        command,
        HpCommand::Damage(HpDamage {
            amount: 400,
            effect_kind: DamageEffectKind::Genesis,
            hurt: HurtInfoData {
                effect_id: 23,
                skill_id: 1,
                ..
            },
            ..
        })
    ));
    // Correct Position fixes damage taken at 1 on every HP path.
    let changes = managers.execute_hp(*command).unwrap();
    assert_eq!(changes.damage.unwrap().amount, 1);
    assert_eq!(managers.hp.current(-1), 999);
}

#[test]
fn origin_damage_by_buff_group_counts_instances_and_genesis_modifiers() {
    crate::test_support::init_config();
    let mut source = entity(10, 1, 1, 2_340, 100);
    source.buffs = vec![BuffInfo {
        buff_id: Some(30980152),
        uid: Some(1),
        ..Default::default()
    }];
    let mut target = entity(-1, 2, 1, 1000, 100);
    target.buffs = vec![
        BuffInfo {
            buff_id: Some(30980126),
            uid: Some(2),
            ..Default::default()
        },
        BuffInfo {
            buff_id: Some(30980111),
            uid: Some(3),
            ..Default::default()
        },
        BuffInfo {
            buff_id: Some(30980111),
            uid: Some(4),
            ..Default::default()
        },
        BuffInfo {
            buff_id: Some(30980111),
            uid: Some(5),
            ..Default::default()
        },
    ];
    let mut fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target],
            ..Default::default()
        }),
        ..Default::default()
    };
    for (version, rate, expected) in [
        (FightVersion::V6, 600, 6_948),
        (FightVersion::V7, 700, 8_108),
        (FightVersion::V7, 600, 6_949),
        (FightVersion::V7, 1400, 16_216),
    ] {
        fight.version = Some(version.as_i32());
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let behavior = ParsedBehavior::new(
            60127,
            "OriginDamageByAttrAndBuffGroupSize",
            vec![1, AttrId::Attack.id(), rate, 7],
        );

        assert_eq!(managers.buff.buff_group_amount(-1, 7), 3);
        assert_eq!(
            origin::buff_group_amount(
                10,
                -1,
                origin::OriginRuntime {
                    managers: &managers,
                    pool: &pool,
                    performs_extra_action: false,
                    origin_damage_rate_bonus: 0,
                },
                &[],
                false,
                &behavior,
            ),
            Some(expected)
        );
    }
}

#[test]
fn buff_group_damage_registry_validates_the_authored_argument_shape() {
    let behavior = |args| ParsedBehavior::new(60127, "OriginDamageByAttrAndBuffGroupSize", args);
    let attack = AttrId::Attack.id();
    let normal = behavior(vec![1, attack, 300, 7]);
    let supports = crate::engine::skill::behavior::registry::find(&normal)
        .and_then(|definition| definition.supports)
        .expect("expected an argument validator for buff group damage");

    assert!(supports(&normal));
    assert!(supports(&behavior(vec![1, attack, 700, 7])));
    assert!(!supports(&behavior(vec![1, attack, 300, 0])));
    let mut malformed = normal;
    malformed.raw_arity += 1;
    assert!(!supports(&malformed));
}

#[test]
fn team_attribute_origin_damage_sums_each_main_allys_current_missing_hp() {
    init_config();
    let mut source = entity(10, 1, 1, 1_000, 100);
    source.current_hp = Some(800);
    let mut ally = entity(20, 1, 1, 1_000, 100);
    ally.current_hp = Some(700);
    let target = entity(-1, 2, 1, 1_000, 100);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source, ally],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60146, "OriginDamageByTeamAttr"),
        vec![1, AttrId::LostHp as i32, 150],
        Vec::new(),
    );

    assert_eq!(
        origin::team_attribute_amount(
            10,
            -1,
            origin::OriginRuntime {
                managers: &managers,
                pool: &pool,
                performs_extra_action: false,
                origin_damage_rate_bonus: 0,
            },
            &behavior,
        ),
        Some(75)
    );
}

#[test]
fn extra_action_origin_damage_uses_its_exact_critical_formula() {
    init_config();
    let mut source = entity(10, 1, 1, 1_000, 100);
    source.buffs = vec![BuffInfo {
        buff_id: Some(31050186),
        uid: Some(1),
        from_uid: Some(10),
        ..Default::default()
    }];
    let target_entity = entity(-1, 2, 1, 1_000, 100);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target_entity],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(400),
            cri_dmg: Some(1750),
            ..Default::default()
        },
    );
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(30015, "OriginDamageCanCrit"),
        vec![0, AttrId::Attack.id(), 1000],
        Vec::new(),
    );
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext {
        active_skill_id: 100,
        extra_skill_kind: crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction.id(),
        ..Default::default()
    };

    let ops = crate::engine::skill::behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 100,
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
    assert!(
        matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
                HpDamage {
                    amount: 2275,
                    effect_kind: DamageEffectKind::Genesis,
                    hurt: HurtInfoData { is_crit: true, .. },
                    ..
                }
            )))]
        ),
        "{ops:#?}"
    );
}

#[test]
fn origin_damage_can_crit_absorbs_target_shield_before_reducing_hp() {
    init_config();
    let mut source = entity(10, 1, 1, 1_000, 10_000);
    source.attr.as_mut().unwrap().attack = Some(1_000);
    let mut target_entity = entity(-1, 2, 1, 1_000, 100);
    target_entity.current_hp = Some(10_000);
    target_entity.attr.as_mut().unwrap().hp = Some(10_000);
    target_entity.shield_value = Some(1_600);
    target_entity.buffs = vec![BuffInfo {
        uid: Some(1114),
        buff_id: Some(119401112),
        from_uid: Some(-1),
        duration: Some(2),
        ..Default::default()
    }];
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target_entity],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(10_000),
            cri_dmg: Some(1_500),
            ..Default::default()
        },
    );
    managers.attribute.override_ex(
        -1,
        &HeroExAttribute {
            cri_def: Some(0),
            ..Default::default()
        },
    );
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(30015, "OriginDamageCanCrit"),
        vec![0, AttrId::Attack.id(), 2_000],
        Vec::new(),
    );
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext {
        active_skill_id: 306601211,
        ..Default::default()
    };

    let ops = crate::engine::skill::behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 306601211,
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
    let [RuleOp::Command(BattleCommand::Hp(command))] = ops.as_slice() else {
        panic!("expected one HpCommand, got {ops:#?}");
    };
    let execution = managers.execute_hp(*command).unwrap();
    let hp_change = execution.hp.expect("expected HP change");
    let shield_absorbed = execution
        .shield_absorbed
        .expect("expected shield absorption");
    assert_eq!(shield_absorbed.before - shield_absorbed.after, 1_600);
    assert_eq!(hp_change.delta, -1_400);
    assert_eq!(hp_change.after, 8_600);
    assert!(execution.shield_broken.is_some());
    assert_eq!(managers.hp.shield(-1), 0);
    assert!(!managers.buff.has_buff_id(-1, 119401112));
}

#[test]
fn direct_damage_uses_manager_combat_stats_instead_of_stale_pool_values() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1_000, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.register(&entity(10, 1, 1, 2_000, 100));
    managers.attribute.register(&entity(-1, 2, 1, 0, 500));
    let command = resolve_attack_command(
        &AttackPlan {
            source_uid: 10,
            target_uid: -1,
            skill_id: 1,
            rate: 1_000,
            rate_terms: Vec::new(),
            attack_bonus: 0,
            attack_attributes: Vec::new(),
            career_ratio_bonus: 0,
            attack_career: None,
            additional_attack_career: None,
            force_career_restraint: false,
            critical_multiplier_remainder: 0,
            is_conduit: false,
            is_crit: false,
            assassinate: false,
            main_target: true,
            extra_skill_kind: 0,
            performs_extra_action: false,
            additional_enabled: false,
            additional_is_crit: None,
        },
        DamageRuntime {
            fight_version: FightVersion::V6,
            pool: &pool,
            attributes: &managers.attribute,
            buffs: &managers.buff,
            target_buffs: &managers.buff,
            hp: &managers.hp,
            fields: None,
            emitter: None,
            team_inspiration: 0,
        },
        CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Behavior,
            key: crate::engine::skill::rule::DefinitionKey::new(1, "Damage"),
        },
    )
    .map(|resolved| resolved.command)
    .unwrap();

    assert!(matches!(
        command,
        HpCommand::Damage(HpDamage { amount: 1_500, .. })
    ));
}

#[test]
fn direct_damage_rounds_the_attack_only_bonus_separately() {
    init_config();
    let mut source = entity(10, 1, 1, 1_857, 0);
    source.buffs = vec![
        BuffInfo {
            uid: Some(1),
            buff_id: Some(101),
            from_uid: Some(10),
            ..Default::default()
        },
        BuffInfo {
            uid: Some(2),
            buff_id: Some(30920155),
            from_uid: Some(10),
            count: Some(1),
            ..Default::default()
        },
    ];
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 542)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let command = resolve_attack_command(
        &AttackPlan {
            source_uid: 10,
            target_uid: -1,
            skill_id: 1,
            rate: 1_000,
            rate_terms: Vec::new(),
            attack_bonus: 0,
            attack_attributes: Vec::new(),
            career_ratio_bonus: 0,
            attack_career: None,
            additional_attack_career: None,
            force_career_restraint: false,
            critical_multiplier_remainder: 0,
            is_conduit: false,
            is_crit: false,
            assassinate: false,
            main_target: true,
            extra_skill_kind: 0,
            performs_extra_action: false,
            additional_enabled: false,
            additional_is_crit: None,
        },
        DamageRuntime {
            fight_version: FightVersion::V7,
            pool: &pool,
            attributes: &managers.attribute,
            buffs: &managers.buff,
            target_buffs: &managers.buff,
            hp: &managers.hp,
            fields: None,
            emitter: None,
            team_inspiration: 0,
        },
        CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Skill,
            key: crate::engine::skill::rule::DefinitionKey::new(1, "SkillDamage"),
        },
    )
    .map(|resolved| resolved.command)
    .unwrap();

    assert!(matches!(
        command,
        HpCommand::Damage(HpDamage { amount: 1_592, .. })
    ));
}

#[test]
fn direct_damage_rounds_the_cast_local_attack_bonus_separately() {
    init_config();
    let mut source = entity(10, 1, 1, 1_799, 0);
    source.buffs = vec![BuffInfo {
        uid: Some(1),
        buff_id: Some(101),
        from_uid: Some(10),
        ..Default::default()
    }];
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 542)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let command = resolve_attack_command(
        &AttackPlan {
            source_uid: 10,
            target_uid: -1,
            skill_id: 1,
            rate: 1_000,
            rate_terms: Vec::new(),
            attack_bonus: 0,
            attack_attributes: vec![(AttrId::Attack, 300)],
            career_ratio_bonus: 0,
            attack_career: None,
            additional_attack_career: None,
            force_career_restraint: false,
            critical_multiplier_remainder: 0,
            is_conduit: false,
            is_crit: false,
            assassinate: false,
            main_target: true,
            extra_skill_kind: 0,
            performs_extra_action: false,
            additional_enabled: false,
            additional_is_crit: None,
        },
        DamageRuntime {
            fight_version: FightVersion::V7,
            pool: &pool,
            attributes: &managers.attribute,
            buffs: &managers.buff,
            target_buffs: &managers.buff,
            hp: &managers.hp,
            fields: None,
            emitter: None,
            team_inspiration: 0,
        },
        CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Skill,
            key: crate::engine::skill::rule::DefinitionKey::new(1, "SkillDamage"),
        },
    )
    .map(|resolved| resolved.command)
    .unwrap();

    // trunc(1799 * 1050 / 1000) + trunc(1799 * 300 / 1000) - 542
    assert!(matches!(
        command,
        HpCommand::Damage(HpDamage { amount: 1_885, .. })
    ));
}

#[test]
fn direct_damage_uses_each_change_attr_attack_snapshot() {
    init_config();
    let mut paper_heron = entity(1, 1, 1, 1_000, 0);
    paper_heron.buffs = vec![BuffInfo {
        uid: Some(1),
        buff_id: Some(101),
        from_uid: Some(1),
        ..Default::default()
    }];
    let mut ally = entity(2, 1, 1, 1_000, 0);
    ally.buffs = vec![BuffInfo {
        uid: Some(2),
        buff_id: Some(31_410_407),
        from_uid: Some(1),
        ..Default::default()
    }];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![paper_heron, ally],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);

    let command = resolve_attack_command(
        &AttackPlan {
            source_uid: 2,
            target_uid: -1,
            skill_id: 1,
            rate: 1_000,
            rate_terms: Vec::new(),
            attack_bonus: 0,
            attack_attributes: Vec::new(),
            career_ratio_bonus: 0,
            attack_career: None,
            additional_attack_career: None,
            force_career_restraint: false,
            critical_multiplier_remainder: 0,
            is_conduit: false,
            is_crit: false,
            assassinate: false,
            main_target: true,
            extra_skill_kind: 0,
            performs_extra_action: false,
            additional_enabled: false,
            additional_is_crit: None,
        },
        DamageRuntime {
            fight_version: FightVersion::V7,
            pool: &pool,
            attributes: &managers.attribute,
            buffs: &managers.buff,
            target_buffs: &managers.buff,
            hp: &managers.hp,
            fields: None,
            emitter: None,
            team_inspiration: 0,
        },
        CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Skill,
            key: crate::engine::skill::rule::DefinitionKey::new(1, "SkillDamage"),
        },
    )
    .map(|resolved| resolved.command)
    .unwrap();

    assert!(matches!(
        command,
        HpCommand::Damage(HpDamage { amount: 1_157, .. })
    ));
}

#[test]
fn direct_damage_uses_after_add_damage_bonus_snapshot() {
    init_config();
    let mut source = entity(1, 1, 1, 1_000, 0);
    source.buffs = vec![BuffInfo {
        uid: Some(1),
        buff_id: Some(31_560_152),
        from_uid: Some(1),
        act_info: vec![sonettobuf::BuffActInfo {
            act_id: Some(1_162),
            str_param: Some("205#750".to_owned()),
            ..Default::default()
        }],
        ..Default::default()
    }];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);

    let command = resolve_attack_command(
        &AttackPlan {
            source_uid: 1,
            target_uid: -1,
            skill_id: 1,
            rate: 1_000,
            rate_terms: Vec::new(),
            attack_bonus: 0,
            attack_attributes: Vec::new(),
            career_ratio_bonus: 0,
            attack_career: None,
            additional_attack_career: None,
            force_career_restraint: false,
            critical_multiplier_remainder: 0,
            is_conduit: false,
            is_crit: false,
            assassinate: false,
            main_target: true,
            extra_skill_kind: 0,
            performs_extra_action: false,
            additional_enabled: false,
            additional_is_crit: None,
        },
        DamageRuntime {
            fight_version: FightVersion::V7,
            pool: &pool,
            attributes: &managers.attribute,
            buffs: &managers.buff,
            target_buffs: &managers.buff,
            hp: &managers.hp,
            fields: None,
            emitter: None,
            team_inspiration: 0,
        },
        CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Skill,
            key: crate::engine::skill::rule::DefinitionKey::new(1, "SkillDamage"),
        },
    )
    .map(|resolved| resolved.command)
    .unwrap();

    assert!(matches!(
        command,
        HpCommand::Damage(HpDamage { amount: 1_750, .. })
    ));
}

#[test]
fn v7_origin_damage_can_crit_floors_scaled_base_before_genesis_and_crit() {
    init_config();
    let run = |version: i32| {
        let source = entity(10, 1, 1, 2_768, 1_000);
        let target_entity = entity(-1, 2, 1, 100, 100_000);
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![source],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![target_entity],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers.attribute.override_ex(
            10,
            &HeroExAttribute {
                cri: Some(10_000),
                cri_dmg: Some(2_672),
                ..Default::default()
            },
        );
        managers.attribute.override_ex(
            -1,
            &HeroExAttribute {
                cri_def: Some(0),
                ..Default::default()
            },
        );
        let behavior = ParsedBehavior::from_spec(
            BehaviorSpec::new(30015, "OriginDamageCanCrit"),
            vec![0, AttrId::Attack.id(), 1_200],
            Vec::new(),
        );
        let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
        let mut modifiers = crate::engine::skill::action::SkillModifiers {
            origin_damage_rate_bonus: 1_000,
            ..Default::default()
        };
        let mut target = TargetContext {
            active_skill_id: 306601121,
            ..Default::default()
        };
        let ops = crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 306601121,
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
        let [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage)))] = ops.as_slice() else {
            panic!("expected one HpDamage command, got {ops:#?}");
        };
        assert_eq!(damage.effect_kind, DamageEffectKind::Genesis);
        damage.amount
    };

    assert_eq!(run(7), 17_747);
    assert_eq!(run(6), 17_750);
}

#[test]
fn origin_damage_can_crit_applies_target_attack_attributes_critical_damage() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1_000, 10_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 10_000), entity(-2, 2, 2, 0, 10_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(10_000),
            cri_dmg: Some(1_500),
            ..Default::default()
        },
    );
    for uid in [-1, -2] {
        managers.attribute.override_ex(
            uid,
            &HeroExAttribute {
                cri_def: Some(0),
                ..Default::default()
            },
        );
    }
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(30015, "OriginDamageCanCrit"),
        vec![0, AttrId::Attack.id(), 1_000],
        Vec::new(),
    );
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    modifiers
        .target_attack_attributes
        .insert(-1, vec![(AttrId::CriticalDmg, 50)]);
    let mut target = TargetContext {
        active_skill_id: 306601841,
        ..Default::default()
    };
    let mut run = |target_uid, modifiers: &mut crate::engine::skill::action::SkillModifiers| {
        let ops = crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid,
                active_skill_id: 306601841,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();
        let [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage)))] = ops.as_slice() else {
            panic!("expected one HpDamage command, got {ops:#?}");
        };
        assert_eq!(damage.effect_kind, DamageEffectKind::Genesis);
        damage.amount
    };

    assert_eq!(run(-1, &mut modifiers) - run(-2, &mut modifiers), 50);
}
