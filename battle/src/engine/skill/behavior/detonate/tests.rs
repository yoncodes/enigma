use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::fight::versions::FightVersion;
use crate::engine::skill::{
    behavior::classify::BehaviorSpec,
    target::{TargetContext, TargetPool},
};
use crate::engine::{manager::BattleManagers, runtime::determinism::RoundDeterminism};

#[test]
fn detonate_resolves_and_removes_the_hags_bane_instance() {
    use crate::engine::event::payload::BuffExpiry;
    use crate::engine::manager::buff::{BuffAccumulateActValue, BuffGrant};
    use crate::engine::manager::hp::HurtDamageFromType;
    use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(820),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-7),
                team_type: Some(2),
                current_hp: Some(10_000),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31_040_001),
                    from_uid: Some(10),
                    layer: Some(3),
                    duration: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_buff(BuffCommand::AccumulateActValue(BuffAccumulateActValue {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(844, "DeadlyPoison"),
            },
            target_uid: -7,
            buff_uid: 20,
            act_id: 844,
            delta: 2,
        }))
        .unwrap();
    let poison_uid = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: -7,
            buff_id: 31_040_005,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap()
        .change
        .added
        .unwrap()
        .buff
        .uid
        .unwrap();
    let skill_id = 30_980_152;
    let effect_id = 30_980_153;
    let emit = |consume| {
        Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 11,
                source_team: 1,
                target_uid: -7,
                active_skill_id: skill_id,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &TargetPool::from_fight(&fight),
                determinism: &mut RoundDeterminism::default(),
                modifiers: &mut Default::default(),
                target: &mut TargetContext::default(),
            },
            &ParsedBehavior {
                effect_id,
                ..ParsedBehavior::new(20009, "Detonate2", vec![0, 1, consume, 1000])
            },
        )
        .unwrap()
    };

    assert!(matches!(
        emit(0).as_slice(),
        [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage)))]
            if damage.amount > 0
                && damage.hurt.damage_from == HurtDamageFromType::Buff
                && damage.hurt.buff_uid == poison_uid
    ));

    let ops = emit(1);
    let [
        RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotLoss {
            loss: deadly,
            merge_group: deadly_group,
        })),
        RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
            damage: poison,
            merge_group: poison_group,
        })),
        RuleOp::Command(BattleCommand::Buff(remove_deadly)),
        RuleOp::Command(BattleCommand::Buff(remove_poison)),
    ] = ops.as_slice()
    else {
        panic!("expected both merged losses before either removal");
    };
    assert_eq!(deadly_group, poison_group);
    assert_eq!(
        (deadly.amount, deadly.source_uid, deadly.config_effect),
        (1926, 10, 20009)
    );
    assert!(
        deadly
            .hurt
            .is_some_and(|hit| hit.hurt_effect_type == EffectType::Origindamage as i32)
    );
    assert!(poison.amount > 0);
    for (source_uid, hurt) in [
        (deadly.source_uid, deadly.hurt.unwrap()),
        (poison.source_uid, poison.hurt),
    ] {
        assert_eq!(hurt.damage_from, HurtDamageFromType::SkillEffect);
        assert_eq!((hurt.skill_id, hurt.effect_id), (skill_id, effect_id));
        assert_eq!((hurt.buff_act_id, hurt.buff_uid), (0, 0));
        assert_eq!((source_uid, hurt.from_uid), (10, 10));
    }
    for (command, uid) in [(remove_deadly, 20), (remove_poison, poison_uid)] {
        let changes = managers.execute_buff(command.clone()).unwrap();
        let [removed] = changes.change.removed.as_slice() else {
            panic!("expected one consumed instance");
        };
        assert_eq!(removed.buff.uid, Some(uid));
        assert_eq!(removed.buff.duration, Some(0));
        assert_eq!(removed.config_effect, 0);
        assert_eq!(removed.expiry, BuffExpiry::None);
    }
}

#[test]
fn detonate_resolves_selected_cure_then_consumes_its_instance() {
    crate::test_support::init_config();
    let mut managers = BattleManagers::seeded(&Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(600101),
                    from_uid: Some(10),
                    duration: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(20009, "Detonate2"),
        vec![5003, 0, 1, 1000],
        vec!["5003".into(), "0".into(), "1".into(), "1000".into()],
    );
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = Default::default();
    let mut target = TargetContext::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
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

    let [
        RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal))),
        RuleOp::Command(BattleCommand::Buff(remove)),
    ] = ops.as_slice()
    else {
        panic!("expected Cure settlement before removal");
    };
    assert_eq!((heal.amount, heal.config_effect), (1_000, 20009));
    let changes = managers.execute_buff(remove.clone()).unwrap();
    let [removed] = changes.change.removed.as_slice() else {
        panic!("expected the consumed Cure instance");
    };
    assert_eq!(removed.buff.uid, Some(20));
    assert_eq!(removed.buff.duration, Some(0));
    assert_eq!(removed.config_effect, 0);
}

#[test]
fn detonate2_validator_accepts_four_arg_rows_and_rejects_unwitnessed_shapes() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = crate::engine::skill::effect::SkillEffectCatalog::from_roots(
        db,
        [117371035, 118350160],
        [],
    );
    assert!(catalog.issues(117371035).is_empty());
    assert!(
        catalog
            .issues(118350160)
            .iter()
            .any(|issue| issue.opcode == Some(20009))
    );

    let extra_arg = ParsedBehavior::from_spec(
        BehaviorSpec::new(20009, "Detonate2"),
        vec![6003, 1, 1, 1000, 1],
        vec![
            "6003".into(),
            "1".into(),
            "1".into(),
            "1000".into(),
            "1".into(),
        ],
    );
    assert!(!crate::engine::skill::behavior::is_supported(&extra_arg));
}

#[test]
fn detonate2_consuming_poison_merges_and_latches_crit_via_scheduled_dot_rolls() {
    use crate::engine::manager::buff::BuffGrant;
    use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    technic: Some(500),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(5),
                    buff_id: Some(106_315_012),
                    from_uid: Some(10),
                    duration: Some(3),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-10),
                team_type: Some(2),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    for _ in 0..3 {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: -10,
                buff_id: 31_040_005,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
    }
    let skill_id = 300_901_321;
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_scheduled_dot_crits([
        ((skill_id, 10, -10), false),
        ((skill_id, 10, -10), true),
        ((skill_id, 10, -10), false),
    ]);
    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -10,
            active_skill_id: skill_id,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &TargetPool::from_fight(&fight),
            determinism: &mut determinism,
            modifiers: &mut Default::default(),
            target: &mut TargetContext::default(),
        },
        &ParsedBehavior {
            effect_id: skill_id,
            ..ParsedBehavior::new(20009, "Detonate2", vec![0, 1, 1, 1000])
        },
    )
    .unwrap();

    let hits: Vec<(u64, i32, i32)> = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
                damage,
                merge_group,
            })) => Some((*merge_group, damage.hurt.hurt_effect_type, damage.amount)),
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].0, hits[1].0);
    assert_eq!(hits[1].0, hits[2].0);
    assert_eq!(
        [hits[0].1, hits[1].1, hits[2].1],
        [
            EffectType::Origindamage as i32,
            EffectType::Origincrit as i32,
            EffectType::Origincrit as i32,
        ]
    );
    assert!(hits[1].2 > hits[0].2);
    // Crit latching affects hurt_effect_type only; the third tick still rolls non-crit damage.
    assert_eq!(hits[2].2, hits[0].2);
    // All three queued scheduled-DoT crit rolls were consumed.
    assert!(determinism.roll_scheduled_dot_crit(skill_id, 10, -10, 1000));
}

#[test]
fn detonate2_consuming_poison_emits_zero_damage_poison_instance_in_same_merge_group() {
    use crate::engine::{
        manager::buff::BuffGrant,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1000),
                attr: Some(HeroAttribute {
                    attack: Some(1000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(0),
                    attr: Some(HeroAttribute {
                        attack: Some(0),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-10),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    for source_uid in [10, -1] {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid,
                target_uid: -10,
                buff_id: 30980145,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
    }
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -10,
            active_skill_id: 30980152,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut crate::engine::skill::action::SkillModifiers::default(),
            target: &mut TargetContext::default(),
        },
        &ParsedBehavior {
            effect_id: 30980152,
            ..ParsedBehavior::new(20009, "Detonate2", vec![0, 1, 1, 1000])
        },
    )
    .unwrap();

    let hits: Vec<(u64, i64, i32)> = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
                damage,
                merge_group,
            })) => Some((*merge_group, damage.source_uid, damage.amount)),
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].0, hits[1].0);
    assert_eq!(hits[0].1, 10);
    assert!(hits[0].2 > 0);
    assert_eq!(hits[1].1, -1);
    assert_eq!(hits[1].2, 0);
}

#[test]
fn detonate2_consuming_poison_scales_duration_after_per_round_genesis() {
    use crate::engine::{
        manager::buff::BuffGrant,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1000),
                attr: Some(HeroAttribute {
                    attack: Some(1010),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(50),
                    buff_id: Some(30980152),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-10),
                team_type: Some(2),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let granted = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: -10,
            buff_id: 30980132,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let buff_uid = granted.change.added.unwrap().buff.uid.unwrap();
    assert_eq!(
        managers.buff.snapshot(-10, buff_uid).unwrap().duration,
        Some(2)
    );
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -10,
            active_skill_id: 30980152,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut crate::engine::skill::action::SkillModifiers::default(),
            target: &mut TargetContext::default(),
        },
        &ParsedBehavior {
            effect_id: 30980152,
            ..ParsedBehavior::new(20009, "Detonate2", vec![0, 1, 1, 1000])
        },
    )
    .unwrap();

    let amount = ops
        .iter()
        .find_map(|op| match op {
            RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage { damage, .. })) => {
                Some(damage.amount)
            }
            _ => None,
        })
        .expect("expected merged detonated poison damage");
    // 1-round base = trunc(1010 * 200 / 1000) = 202;
    // 1-round genesis (+35% RealHarmFix) = trunc(202 * 1350 / 1000) = 272;
    // 2 rounds scaled after per-round genesis = 272 * 2 = 544 (pre-multiplying would give 545).
    assert_eq!(amount, 544);

    // Selector-matched Poison with include_poison=0 and consume=1 must also scale duration once.
    let selector_ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -10,
            active_skill_id: 30980152,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut crate::engine::skill::action::SkillModifiers::default(),
            target: &mut TargetContext::default(),
        },
        &ParsedBehavior {
            effect_id: 30980152,
            ..ParsedBehavior::new(20009, "Detonate2", vec![30980132, 0, 1, 1000])
        },
    )
    .unwrap();
    let selector_amount = selector_ops
        .iter()
        .find_map(|op| match op {
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) => Some(damage.amount),
            _ => None,
        })
        .expect("expected selector-matched detonated poison damage");
    assert_eq!(selector_amount, 544);
}

#[test]
fn consuming_detonate2_resolves_and_removes_powerful_poison_scaled_by_duration() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(2_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-10),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(20_000),
                attr: Some(HeroAttribute {
                    hp: Some(20_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let granted = managers
        .execute_buff(BuffCommand::GrantConvertedDot {
            grant: crate::engine::manager::buff::BuffGrant {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(
                        60284,
                        "PoisonConvertToPowerfulPoisonBuff",
                    ),
                },
                source_uid: 10,
                target_uid: -10,
                buff_id: 31420003,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
            dot_stacks: 4,
        })
        .unwrap();
    let buff_uid = granted.change.added.unwrap().buff.uid.unwrap();
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -10,
            active_skill_id: 300901321,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut crate::engine::skill::action::SkillModifiers::default(),
            target: &mut TargetContext::default(),
        },
        &ParsedBehavior {
            effect_id: 300901321,
            ..ParsedBehavior::new(20009, "Detonate2", vec![0, 1, 1, 1000])
        },
    )
    .unwrap();

    // 31420003 (1105#500#250): 4 stacks * (2000 * 500 / 1000) = 4000 per round * 2 rounds = 8000.
    let amount =
        ops.iter()
            .find_map(|op| match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
                    damage, ..
                })) if damage.config_effect == 20009 => Some(damage.amount),
                _ => None,
            })
            .expect("expected merged detonated powerful poison damage");
    assert_eq!(amount, 8_000);
    assert!(ops.iter().any(|op| {
        matches!(
            op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveDetonated(remove)))
                if remove.target_uid == -10
                    && matches!(remove.selector, BuffRemoveSelector::Uid(uid) if uid == buff_uid)
        )
    }));

    let non_consuming = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -10,
            active_skill_id: 300901321,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut crate::engine::skill::action::SkillModifiers::default(),
            target: &mut TargetContext::default(),
        },
        &ParsedBehavior {
            effect_id: 300901321,
            ..ParsedBehavior::new(20009, "Detonate2", vec![0, 1, 0, 1000])
        },
    )
    .unwrap();
    assert!(non_consuming.is_empty());
}

#[test]
fn detonate2_scales_advanced_cure_by_layer_and_duration() {
    crate::test_support::init_config();
    let emit = |layer: i32, duration: i32, consume: i32| {
        let fight = Fight {
            version: Some(FightVersion::V7.as_i32()),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(30_091_111),
                        from_uid: Some(10),
                        layer: Some(layer),
                        duration: Some(duration),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = Default::default();
        let mut target = TargetContext::default();
        Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 300_901_311,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &ParsedBehavior::from_spec(
                BehaviorSpec::new(20009, "Detonate2"),
                vec![5003, 30_091_111, 1, consume, 1000],
                vec![
                    "5003,30091111".into(),
                    "1".into(),
                    consume.to_string(),
                    "1000".into(),
                ],
            ),
        )
        .unwrap()
    };

    // 30091111 (849#2#102#500#400): 50% of 1000 ATK = 500 per layer per round.
    let single_round = emit(2, 1, 1);
    let [
        RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal_single))),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveDetonated(_))),
    ] = single_round.as_slice()
    else {
        panic!("expected AdvancedCure heal and removal");
    };
    assert_eq!(
        (
            heal_single.amount,
            heal_single.config_effect,
            heal_single.origin.domain,
        ),
        (
            1_000,
            20009,
            crate::engine::skill::rule::RuleDomain::BuffAct,
        )
    );

    let multi_round = emit(2, 3, 1);
    let [
        RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal_multi))),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveDetonated(_))),
    ] = multi_round.as_slice()
    else {
        panic!("expected AdvancedCure heal and removal");
    };
    assert_eq!(
        (
            heal_multi.amount,
            heal_multi.config_effect,
            heal_multi.origin.domain,
        ),
        (
            3_000,
            20009,
            crate::engine::skill::rule::RuleDomain::BuffAct,
        )
    );

    let non_consuming = emit(2, 3, 0);
    let [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal_once)))] = non_consuming.as_slice()
    else {
        panic!("expected single-round AdvancedCure heal without removal");
    };
    assert_eq!(
        (
            heal_once.amount,
            heal_once.config_effect,
            heal_once.origin.domain,
        ),
        (
            1_000,
            20009,
            crate::engine::skill::rule::RuleDomain::BuffAct,
        )
    );
}

#[test]
fn detonate2_scales_advanced_cure_before_heal_modifier_truncation() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    attack: Some(1_001),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(90),
                    buff_id: Some(30_091_111),
                    from_uid: Some(10),
                    duration: Some(2),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = Default::default();
    let mut target = TargetContext::default();
    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 300_901_321,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &ParsedBehavior::from_spec(
            BehaviorSpec::new(20009, "Detonate2"),
            vec![5003, 30_091_111, 1, 1, 1000],
            vec![
                "5003,30091111".into(),
                "1".into(),
                "1".into(),
                "1000".into(),
            ],
        ),
    )
    .expect("Detonate2 AdvancedCure scales before truncation");
    let [
        RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal))),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveDetonated(_))),
    ] = ops.as_slice()
    else {
        panic!("expected AdvancedCure heal and removal");
    };
    // 1_001 * 500 * (2 * 2 * 1000) / 1_000_000 = 2_002 (not (1_001 * 500 / 1000) * 4 = 2_000).
    assert_eq!(heal.amount, 2_002);
    assert_eq!(heal.config_effect, 20009);
    assert_eq!(
        heal.origin.domain,
        crate::engine::skill::rule::RuleDomain::BuffAct
    );
}
