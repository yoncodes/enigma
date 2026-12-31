use super::*;
use crate::engine::fight::versions::FightVersion;

#[test]
fn forced_restraint_marks_the_resolved_hit() {
    init_config();
    let mut source = entity(10, 1, 1, 1_000, 0);
    source.buffs = vec![BuffInfo {
        uid: Some(1),
        buff_id: Some(11990041),
        from_uid: Some(10),
        count: Some(1),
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
        HpCommand::Damage(HpDamage {
            hurt: HurtInfoData {
                career_restraint: true,
                ..
            },
            ..
        })
    ));
}

#[test]
fn emitter_career_marks_the_resolved_hit() {
    init_config();
    let mut emitter = entity(crate::engine::manager::emitter::UID, 1, 0, 1_000, 0);
    emitter.buffs.push(BuffInfo {
        uid: Some(1),
        buff_id: Some(31410404),
        from_uid: Some(10),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1_000, 0), emitter],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 2, 0, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let command = resolve_attack_command(
        &AttackPlan {
            source_uid: crate::engine::manager::emitter::UID,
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
        HpCommand::Damage(HpDamage {
            hurt: HurtInfoData {
                career_restraint: true,
                ..
            },
            ..
        })
    ));
}

#[test]
fn skill_might_uses_classification_and_cross_attributes() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1_000, 0)],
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
    let cross = AttrId::from_raw(232).expect("configured ultimate incantation might multiplier");
    for (skill_id, incantation_might, conversion, effectiveness, expected) in [
        (30230134, 0, 0, 0, 11_800),
        (30230134, 333, 500, 0, 13_460),
        (30230134, 333, 500, 80, 13_604),
        (31472131, 333, 1_000, 0, 15_130),
        (31470112, 333, 0, 0, 15_130),
        (31470112, 333, 1_000, 0, 15_130),
    ] {
        for fight_version in [6, 7] {
            let command = resolve_attack_command(
                &AttackPlan {
                    source_uid: 10,
                    target_uid: -1,
                    skill_id,
                    rate: 10_000,
                    rate_terms: Vec::new(),
                    attack_bonus: 0,
                    attack_attributes: vec![
                        (AttrId::UltimateMight, 180),
                        (AttrId::UltimateMightMultiplier, effectiveness),
                        (AttrId::IncantationMight, incantation_might),
                        (AttrId::IncantationSkillUltMightMultiplier, 1_000),
                        (cross, conversion),
                    ],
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
                    fight_version: FightVersion::try_from(fight_version).unwrap(),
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
                    key: crate::engine::skill::rule::DefinitionKey::new(skill_id, "SkillDamage"),
                },
            )
            .map(|resolved| resolved.command)
            .unwrap();

            assert!(matches!(
                command,
                HpCommand::Damage(HpDamage { amount, .. }) if amount == expected
            ));
        }
    }
}

#[test]
fn playmode_attack_attributes_use_the_final_damage_lane() {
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
    let managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(10004, "AttrFix"),
    };

    for (attack_attributes, expected) in [
        (vec![(AttrId::PlaymodeDmgIncrease, -150)], Some(765)),
        (vec![(AttrId::PlaymodeDmgImmunity, 150)], Some(765)),
        (
            vec![
                (AttrId::FinalDmgBonus, 330),
                (AttrId::PlaymodeDmgImmunity, 200),
            ],
            Some(957),
        ),
        (vec![(AttrId::PlaymodeDmgImmunity, 900)], Some(90)),
        (
            vec![
                (AttrId::FinalDmgBonus, 500),
                (AttrId::PlaymodeDmgImmunity, 900),
            ],
            Some(135),
        ),
        // FinalDmgBonus has a 0-permille floor (not 300): -900 -> 100 permille (90 damage).
        (vec![(AttrId::FinalDmgBonus, -900)], Some(90)),
        // FinalDmgBonus composes multiplicatively with PlaymodeDmgImmunity: (1000 - 800) * 100 / 1000 = 20 -> 18.
        (
            vec![
                (AttrId::FinalDmgBonus, -800),
                (AttrId::PlaymodeDmgImmunity, 900),
            ],
            Some(18),
        ),
        (vec![(AttrId::FinalDmgBonus, -1_000)], None),
        (vec![(AttrId::PlaymodeDmgImmunity, -500)], Some(1_350)),
        (vec![(AttrId::PlaymodeDmgImmunity, 1_000)], None),
    ] {
        let command = resolve_attack_command(
            &AttackPlan {
                source_uid: 10,
                target_uid: -1,
                skill_id: 1,
                rate: 1_000,
                rate_terms: Vec::new(),
                attack_attributes,
                attack_bonus: 0,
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
            origin,
        )
        .map(|resolved| resolved.command);

        match expected {
            Some(expected) => assert!(matches!(
                command,
                Some(HpCommand::Damage(HpDamage { amount, .. })) if amount == expected
            )),
            None => assert!(command.is_none()),
        }
    }
}

#[test]
fn conduit_skill_might_uses_the_conduit_lane() {
    init_config();
    let mut source = entity(10, 1, 1, 1_000, 0);
    source.buffs.push(BuffInfo {
        uid: Some(1),
        buff_id: Some(108300003),
        from_uid: Some(0),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 0)],
            ..Default::default()
        }),
        custom_data: vec![sonettobuf::CustomData {
            r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
            data: Some(r#"{"attrFinalVal":{"103":4,"104":2}}"#.to_owned()),
        }],
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(10004, "AttrFix"),
    };

    for (skill_id, is_conduit, expected) in [
        (1, false, 1_160),
        (1, true, 1_300),
        (30230134, false, 1_080),
        (30230134, true, 1_300),
    ] {
        let command = resolve_attack_command(
            &AttackPlan {
                source_uid: 10,
                target_uid: -1,
                skill_id,
                rate: 1_000,
                rate_terms: Vec::new(),
                attack_bonus: 0,
                attack_attributes: vec![(AttrId::ConduitMight, 300)],
                career_ratio_bonus: 0,
                attack_career: None,
                additional_attack_career: None,
                force_career_restraint: false,
                critical_multiplier_remainder: 0,
                is_conduit,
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
            origin,
        )
        .map(|resolved| resolved.command)
        .unwrap();

        assert!(matches!(
            command,
            HpCommand::Damage(HpDamage { amount, .. }) if amount == expected
        ));
    }
}

#[test]
fn direct_ultimate_uses_the_team_moxie_field_snapshot() {
    init_config();
    let mut holder = entity(11, 1, 1, 0, 0);
    holder.buffs.push(BuffInfo {
        uid: Some(1),
        buff_id: Some(31571007),
        from_uid: Some(11),
        act_info: vec![sonettobuf::BuffActInfo {
            act_id: Some(1157),
            param: vec![18],
            ..Default::default()
        }],
        ..Default::default()
    });
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1_000, 0), holder],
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

    for (skill_id, expected) in [(31570114, 1_760), (31570111, 1_000)] {
        let command = resolve_attack_command(
            &AttackPlan {
                source_uid: 10,
                target_uid: -1,
                skill_id,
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
                key: crate::engine::skill::rule::DefinitionKey::new(skill_id, "SkillDamage"),
            },
        )
        .map(|resolved| resolved.command)
        .unwrap();

        assert!(matches!(
            command,
            HpCommand::Damage(HpDamage { amount, .. }) if amount == expected
        ));
    }
}

#[test]
fn qte_skills_use_pursuit_might_instead_of_incantation_might() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1_000, 0)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            add_dmg: Some(500),
            ..Default::default()
        },
    );
    managers.attribute.override_sp(
        10,
        &HeroSpAttribute {
            normal_skill_rate: Some(1_200),
            qte_skill_dmg_add: Some(240),
            ..Default::default()
        },
    );

    let resolve = |managers: &BattleManagers| {
        resolve_attack_command(
            &AttackPlan {
                source_uid: 10,
                target_uid: -1,
                skill_id: 31551151,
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
                key: crate::engine::skill::rule::DefinitionKey::new(31551151, "SkillDamage"),
            },
        )
        .map(|resolved| resolved.command)
        .unwrap()
    };

    managers.attribute.override_sp(
        -1,
        &HeroSpAttribute {
            qte_skill_dmg_reduce: Some(-700),
            ..Default::default()
        },
    );
    assert!(matches!(
        resolve(&managers),
        HpCommand::Damage(HpDamage { amount: 2_910, .. })
    ));

    managers.attribute.override_sp(
        -1,
        &HeroSpAttribute {
            qte_skill_dmg_reduce: Some(2_000),
            ..Default::default()
        },
    );
    assert!(matches!(
        resolve(&managers),
        HpCommand::Damage(HpDamage { amount: 450, .. })
    ));
}

#[test]
fn incantation_ultimate_might_conversion_preserves_fractional_remainder() {
    crate::test_support::init_config();
    let might = super::super::might::resolve(false, false, |attr| match attr {
        AttrId::UltimateMight => 180,
        AttrId::IncantationSkillUltMightMultiplier => 1_003,
        _ => 0,
    });
    assert_eq!(might, (1_180, 540));

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                career: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                career: Some(1),
                current_hp: Some(50_000),
                attr: Some(HeroAttribute {
                    hp: Some(50_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let command = resolve_attack_command(
        &AttackPlan {
            source_uid: 10,
            target_uid: -1,
            skill_id: 31320153,
            rate: 10_000,
            rate_terms: Vec::new(),
            attack_bonus: 0,
            attack_attributes: vec![
                (AttrId::UltimateMight, 180),
                (AttrId::IncantationSkillUltMightMultiplier, 1_003),
            ],
            career_ratio_bonus: 0,
            attack_career: None,
            additional_attack_career: None,
            force_career_restraint: false,
            critical_multiplier_remainder: 0,
            is_conduit: false,
            is_crit: false,
            assassinate: false,
            main_target: true,
            extra_skill_kind: 1,
            performs_extra_action: true,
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
            key: crate::engine::skill::rule::DefinitionKey::new(31320153, "SkillDamage"),
        },
    )
    .map(|resolved| resolved.command)
    .unwrap();

    assert!(matches!(
        command,
        HpCommand::Damage(HpDamage { amount: 11_805, .. })
    ));
}
