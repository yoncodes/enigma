use super::*;

#[test]
fn action_bonus_nets_with_damage_taken_reduction_before_the_floor() {
    assert_eq!(regular_multiplier(935, 1_020), 915);
    assert_eq!(regular_multiplier(0, 600), 400);
    assert_eq!(regular_multiplier(0, 1_020), 300);
    assert_eq!(regular_multiplier(830, -525), 2_355);
}

#[test]
fn critical_technique_uses_the_targets_level_without_an_extra_scale() {
    assert_eq!(technique_bonus(600, 20, 150, 300, 5), 225);
}

#[test]
fn life_attack_rate_terms_do_not_modify_skill_damage_rate() {
    let bonus = DamageRateTerm {
        opcode: 1025,
        rate: 100,
        career_scaled: true,
        composition: crate::engine::damage::DamageRateComposition::LifeAttackRate,
    };
    let per_stack = DamageRateTerm {
        opcode: 1025,
        rate: 20,
        career_scaled: true,
        composition: crate::engine::damage::DamageRateComposition::LifeAttackRate,
    };

    assert_eq!(composed_damage_rates(1300, &[bonus]), (1300, 0));
    assert_eq!(composed_damage_rates(1300, &[bonus, per_stack]), (1300, 0));
    assert_eq!(
        composed_damage_rates(750, &[per_stack, per_stack]),
        (750, 0)
    );
}

#[test]
fn life_attack_rate_scales_hp_attack_replacement_without_changing_skill_rate() {
    use crate::engine::fight::versions::FightVersion;

    init_config();
    let resolve_damage = |source_buffs: Vec<BuffInfo>, rate_terms: Vec<DamageRateTerm>| {
        let mut source = entity(10, 1, 1, 1_000, 0);
        source.current_hp = Some(30_000);
        source.attr.as_mut().unwrap().hp = Some(30_000);
        source.buffs = source_buffs;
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
                skill_id: 31260171,
                rate: 1_300,
                rate_terms,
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
                key: crate::engine::skill::rule::DefinitionKey::new(31260171, "SkillDamage"),
            },
        )
        .unwrap()
        .command;
        let crate::engine::manager::hp::HpCommand::Damage(hit) = command else {
            panic!("expected direct damage command");
        };
        hit.amount
    };

    let retribution = vec![BuffInfo {
        uid: Some(1),
        buff_id: Some(31260111),
        from_uid: Some(10),
        count: Some(1),
        ..Default::default()
    }];
    let bonus = vec![DamageRateTerm {
        opcode: 1025,
        rate: 100,
        career_scaled: true,
        composition: crate::engine::damage::DamageRateComposition::LifeAttackRate,
    }];

    // 1022#200#0 alone: 20% of 30_000 = 6_000 ATK * 1300/1000 = 7_800.
    assert_eq!(resolve_damage(retribution.clone(), Vec::new()), 7_800);
    // 1022#200#0 + 1025#100: 30% of 30_000 = 9_000 ATK * 1300/1000 = 11_700.
    assert_eq!(resolve_damage(retribution, bonus.clone()), 11_700);
    // Without 1022, LifeAttackRate leaves StandardSkill (1_000 ATK * 1300/1000 = 1_300) unchanged.
    assert_eq!(resolve_damage(Vec::new(), bonus), 1_300);
}

#[test]
fn noncritical_heal_remains_owned_by_its_declaring_skill() {
    let definition = crate::engine::skill::behavior::registry::find_key(20016, "HealCantCrit")
        .expect("the exact heal behavior is registered");

    assert_eq!(
        definition.output_owner,
        crate::engine::skill::behavior::registry::OutputOwner::Skill
    );
}

#[test]
fn monster_noncritical_heal_20012_emits_normal_attribute_heals() {
    use crate::engine::{runtime::determinism::RoundDeterminism, skill::action::SkillModifiers};

    crate::test_support::init_config();
    let definition = crate::engine::skill::behavior::registry::find_key(20012, "HealCantCrit")
        .expect("20012 HealCantCrit registered");
    assert_eq!(
        definition.phase,
        crate::engine::skill::behavior::registry::BehaviorPhase::AfterDamage
    );
    assert!(definition.heals);
    assert!(crate::engine::skill::behavior::registry::find_key(20012, "Heal").is_none());

    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(4000),
                attr: Some(HeroAttribute {
                    hp: Some(10000),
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
    let mut determinism = RoundDeterminism::default();

    // Missing HP x10% (20012#1#99#100): (10000 - 4000) * 100 / 1000 = 600
    let mut lost_hp = ParsedBehavior::new(20012, "HealCantCrit", vec![1, 99, 100]);
    lost_hp.config_effect = 20012;
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let ops = Handler::emit_ops(
        BehaviorOpContext {
            modifiers: &mut modifiers,
            source_uid: -1,
            source_team: 2,
            target_uid: -1,
            active_skill_id: 2305,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            target: &mut target,
            event: None,
            transfer_count: 1,
        },
        &lost_hp,
    )
    .expect("valid 20012 LostHp heal");
    assert_eq!(ops.len(), 1);
    assert!(matches!(
        ops[0],
        RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal)))
            if heal.source_uid == -1
                && heal.target_uid == -1
                && heal.amount == 600
                && heal.config_effect == 20012
                && heal.kind == HpHealKind::Normal
    ));

    // Max HP x6% (20012#1#101#60): 10000 * 60 / 1000 = 600
    let mut max_hp = ParsedBehavior::new(20012, "HealCantCrit", vec![1, 101, 60]);
    max_hp.config_effect = 20012;
    let max_ops = Handler::emit_ops(
        BehaviorOpContext {
            modifiers: &mut modifiers,
            source_uid: -1,
            source_team: 2,
            target_uid: -1,
            active_skill_id: 23300313,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            target: &mut target,
            event: None,
            transfer_count: 1,
        },
        &max_hp,
    )
    .expect("valid 20012 MaxHp heal");
    assert_eq!(max_ops.len(), 1);
    assert!(matches!(
        max_ops[0],
        RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal)))
            if heal.amount == 600
                && heal.config_effect == 20012
                && heal.kind == HpHealKind::Normal
    ));
}

#[test]
fn repeated_missing_hp_heals_use_the_preceding_settlement() {
    use crate::engine::{
        event::bus::EventBus,
        runtime::{determinism::RoundDeterminism, executor},
        skill::action::SkillModifiers,
    };

    crate::test_support::init_config();
    for (current_hp, expected) in [
        (7241, &[283, 269, 255, 242, 230][..]),
        (476, &[621, 590, 560, 532, 506, 481][..]),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(current_hp),
                    attr: Some(HeroAttribute {
                        hp: Some(12905),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut behavior = ParsedBehavior::new(20016, "HealCantCrit", vec![0, 99, 50]);
        behavior.config_effect = 20016;
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 31260131,
                transfer_count: i32::try_from(expected.len()).unwrap(),
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut RoundDeterminism::default(),
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &behavior,
        )
        .unwrap();

        let mut events = EventBus::default();
        let amounts = ops
            .into_iter()
            .map(|op| {
                let executor::RuleOutcome::Hp(settled) =
                    executor::execute_test_rule_op(&mut managers, &mut events, op).unwrap()
                else {
                    panic!("heal should settle HP");
                };
                let hp = settled.changes.hp.unwrap();
                assert_eq!(hp.config_effect, 20016);
                hp.delta
            })
            .collect::<Vec<_>>();
        assert_eq!(amounts, expected);
        assert_eq!(
            managers.hp.current(10),
            current_hp + expected.iter().sum::<i32>()
        );
    }
}

#[test]
fn burn_reduces_ordinary_healing_but_not_full_restores() {
    crate::test_support::init_config();
    let burn_type = 4150001;
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    buff_id: Some(burn_type),
                    duration: Some(0),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    managers.attribute.override_sp(
        10,
        &HeroSpAttribute {
            heal: Some(500),
            ..Default::default()
        },
    );

    assert!(managers.buff.has_active_buff_id_or_type(-1, burn_type));
    assert_eq!(super::heal::modified(1_000, 10, -1, &managers, &[]), 1_275);

    let full_from_source = ParsedBehavior::new(20001, "Heal", vec![0, AttrId::Hp.id(), 1000]);
    let full_from_target = ParsedBehavior::new(20001, "Heal", vec![1, AttrId::Hp.id(), 1000]);
    let partial = ParsedBehavior::new(20001, "Heal", vec![1, AttrId::Hp.id(), 500]);

    assert_eq!(
        super::heal::amount(10, -1, &pool, &managers, &[], false, &full_from_source),
        Some(1_000)
    );
    assert_eq!(
        super::heal::amount(10, -1, &pool, &managers, &[], false, &full_from_target),
        Some(1_000)
    );
    assert_eq!(
        super::heal::amount(10, -1, &pool, &managers, &[], true, &full_from_target),
        Some(1_000)
    );
    assert_eq!(
        super::heal::amount(10, -1, &pool, &managers, &[], false, &partial),
        Some(637)
    );
}

#[test]
fn injury_rate_does_not_scale_with_the_owning_buffs_layer() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    buff_id: Some(116330001),
                    uid: Some(20),
                    layer: Some(5),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);

    assert_eq!(super::heal::modified(1_000, 10, -1, &managers, &[]), 700);
}

#[test]
fn nasty_wound_reduces_healing_taken_by_its_configured_value() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    buff_id: Some(5112),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);

    assert_eq!(super::heal::modified(1_000, 10, -1, &managers, &[]), 500);
}

#[test]
fn missing_hp_healing_uses_the_configured_base_bucket_and_cap() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![
                sonettobuf::FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(5_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(31200124),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(12),
                    current_hp: Some(500),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(31200124),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(13),
                    current_hp: Some(5_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(31200121),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);

    assert_eq!(super::heal::modified(1_000, 10, 11, &managers, &[]), 1_575);
    assert_eq!(super::heal::modified(1_000, 10, 12, &managers, &[]), 1_800);
    // Lower tier: +10% base and +5% per 10% missing HP.
    assert_eq!(super::heal::modified(1_000, 10, 13, &managers, &[]), 1_350);
}

fn healing_taken_fight(buff_ids: &[i32]) -> Fight {
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: buff_ids
                    .iter()
                    .zip(20..)
                    .map(|(&buff_id, uid)| BuffInfo {
                        buff_id: Some(buff_id),
                        uid: Some(uid),
                        duration: Some(0),
                        count: Some(1),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn scorch_reduces_healing_taken_like_burn_without_stacking() {
    crate::test_support::init_config();
    for buff_ids in [&[119391012][..], &[4150001, 119391012]] {
        let managers =
            crate::engine::manager::BattleManagers::seeded(&healing_taken_fight(buff_ids));
        assert_eq!(
            super::heal::modified(1_000, 10, -1, &managers, &[]),
            850,
            "{buff_ids:?}"
        );
    }
}

#[test]
fn noncritical_heal_on_entity_died_skips_healing_modifiers() {
    use crate::engine::{
        event::payload::{BattleEvent, EntityDiedEvent},
        manager::hp::HpCommand,
        runtime::determinism::RoundDeterminism,
        skill::{
            action::SkillModifiers,
            rule::output::{BattleCommand, RuleOp},
        },
    };

    crate::test_support::init_config();
    let fight = healing_taken_fight(&[4150001]);
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let mut behavior = ParsedBehavior::new(20016, "HealCantCrit", vec![1, 101, 300]);
    behavior.config_effect = 20016;

    let emit_amount = |event: Option<&BattleEvent>| {
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: -1,
                source_team: 2,
                target_uid: -1,
                active_skill_id: 22301843,
                transfer_count: 1,
                event,
                managers: &managers,
                pool: &pool,
                determinism: &mut RoundDeterminism::default(),
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &behavior,
        )
        .unwrap();
        match ops.as_slice() {
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal)))] => heal.amount,
            other => panic!("expected one Heal command, got {other:?}"),
        }
    };

    // Regular non-death HealCantCrit applies Burn (-15% healing taken).
    assert_eq!(emit_amount(None), 255);

    // EntityDied HealCantCrit bypasses healing modifiers.
    let died = BattleEvent::EntityDied(EntityDiedEvent {
        source_uid: 10,
        target_uid: -1,
    });
    assert_eq!(emit_amount(Some(&died)), 300);
}

#[test]
fn injury_burn_and_cure_up_apply_in_exact_truncation_order_and_suppress_zero_heals() {
    use crate::engine::{runtime::determinism::RoundDeterminism, skill::action::SkillModifiers};

    crate::test_support::init_config();
    let build_fight = |target_hp: i32, target_max_hp: i32, buff_ids: &[i32]| Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(target_hp),
                    attr: Some(HeroAttribute {
                        hp: Some(target_max_hp),
                        ..Default::default()
                    }),
                    buffs: buff_ids
                        .iter()
                        .zip(20..)
                        .map(|(&buff_id, uid)| BuffInfo {
                            buff_id: Some(buff_id),
                            uid: Some(uid),
                            duration: Some(2),
                            count: Some(1),
                            ..Default::default()
                        })
                        .collect(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };

    // ep=90002501 / battle=9000303: 726:Burn (-150) + 601#750 (-750) combine additively -> 100 permille.
    let burn_and_injury =
        BattleManagers::seeded(&build_fight(100_000, 385_422, &[4150001, 22301642]));
    assert_eq!(
        super::heal::modified(3_854, 10, 11, &burn_and_injury, &[]),
        385
    );
    let burn_only = BattleManagers::seeded(&build_fight(100_000, 385_422, &[4150001]));
    assert_eq!(super::heal::modified(3_854, 10, 11, &burn_only, &[]), 3_275);
    // ep=90003901 R2 (2109) and ep=90004401 R3 (3406): healing_done (+220) and Burn (-150) combine before truncation.
    assert_eq!(
        super::heal::modified(2_109, 10, 11, &burn_only, &[(AttrId::HealingDone, 220)]),
        2_187
    );
    assert_eq!(
        super::heal::modified(3_406, 10, 11, &burn_only, &[(AttrId::HealingDone, 220)]),
        3_532
    );

    // ep=21309 / ep=11320 odd intermediate: 2142 * 1120/1000 = 2399 -> * 500/1000 = 1199 -> * 1650/1000 = 1978.
    let one_injury = BattleManagers::seeded(&build_fight(10_651, 27_291, &[31200124, 70021]));
    assert_eq!(
        super::heal::modified(2_142, 10, 11, &one_injury, &[(AttrId::HealingDone, 120)]),
        1_978
    );

    // ep=21304 r2 odd intermediate: 6264 * 1120/1000 = 7015 -> * 500/1000 = 3507 -> * 1220/1000 = 4278.
    let two_attr_control =
        BattleManagers::seeded(&build_fight(11_641, 17_513, &[308801312, 70021]));
    assert_eq!(
        super::heal::modified(
            6_264,
            10,
            11,
            &two_attr_control,
            &[(AttrId::HealingDone, 120)]
        ),
        4_278
    );

    // ep=21304 r1 0-heal suppression: 2x 601#500 (70021 + 5112) + 1011 (+650) -> 0 and no Heal op.
    let two_injuries_fight = build_fight(4_000, 10_000, &[31200124, 70021, 5112]);
    let pool = TargetPool::from_fight(&two_injuries_fight);
    let two_injuries = BattleManagers::seeded(&two_injuries_fight);
    assert_eq!(super::heal::modified(2_470, 10, 11, &two_injuries, &[]), 0);

    let mut behavior = ParsedBehavior::new(20016, "HealCantCrit", vec![0, 101, 247]);
    behavior.config_effect = 20016;
    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 31250144,
            transfer_count: 1,
            event: None,
            managers: &two_injuries,
            pool: &pool,
            determinism: &mut RoundDeterminism::default(),
            modifiers: &mut SkillModifiers::default(),
            target: &mut TargetContext::default(),
        },
        &behavior,
    )
    .unwrap();
    assert!(
        ops.is_empty(),
        "expected 0-amount heal to emit no ops, got {ops:?}"
    );
}
