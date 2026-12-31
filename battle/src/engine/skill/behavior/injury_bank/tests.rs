use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use crate::engine::{
    event::payload::BattleEvent,
    manager::{BattleManagers, hp::HurtDamageFromType},
    runtime::{
        determinism::RoundDeterminism,
        drain::{BattleAccess, run_action},
        executor::RuleOutcome,
    },
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        behavior,
        buff_act::fixed_hurt,
        effect::{ParsedBehavior, SkillEffectCatalog},
        target::{TargetContext, TargetPool},
    },
};
use sonettobuf::effect_type_enum::EffectType;

#[test]
fn association_pays_its_hp_cost_before_granting_solace() {
    crate::test_support::init_config();
    let skill_id = 30800123;
    let solace = 30800111;
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(17_449),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    skill_group2: vec![skill_id],
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(2_112_021),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..entity(10, 1)
                },
                entity(11, 2),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    assert_eq!(
        fixed_hurt::amount(&managers.buff, &managers.hp, 10),
        Some(1)
    );
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(11);

    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 6_511);
    let mut events = result.events.iter().filter(|event| match event {
        BattleEvent::HpLost { target_uid: 10, .. } => true,
        BattleEvent::BuffAdded(change) => change.buff_id == solace,
        _ => false,
    });
    assert!(matches!(events.next(), Some(BattleEvent::HpLost {
        source_uid: 10, amount: 3_489, skill_id: cast, damage_from: HurtDamageFromType::SkillEffect, ..
    }) if *cast == skill_id));
    assert!(matches!(events.next(), Some(BattleEvent::BuffAdded(change))
        if change.source_uid == 10 && change.target_uid == 11));
    assert!(events.next().is_none());

    let loss = result
        .outcomes
        .iter()
        .find_map(|outcome| match outcome {
            RuleOutcome::Hp(execution) => execution
                .changes
                .hp
                .filter(|change| change.config_effect == 60039),
            _ => None,
        })
        .unwrap();
    let hurt = loss.hurt.unwrap();
    assert_eq!(hurt.from_uid, 10);
    assert_eq!(hurt.effect_id, skill_id);
    assert_eq!(hurt.reduce_hp, -3_489);
    assert_eq!(hurt.hurt_effect_type, EffectType::Origindamage as i32);

    let slot = &catalog.get(skill_id).unwrap().slots[1];
    let extra_group = ParsedBehavior::from_spec(
        slot.behavior.spec.clone(),
        vec![200, solace],
        vec!["200".into(), "30800111".into(), "1,2".into()],
    );
    assert!(!behavior::is_supported(&extra_group));
}

#[test]
fn association_allocates_child_uid_step_for_solace() {
    crate::test_support::init_config();
    let skill_id = 30800121;
    let solace = 30800111;
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    skill_group2: vec![skill_id],
                    buffs: vec![BuffInfo {
                        uid: Some(1055),
                        buff_id: Some(119401204),
                        from_uid: Some(10),
                        layer: Some(1),
                        ..Default::default()
                    }],
                    ..entity(10, 1)
                },
                entity(11, 2),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(11);

    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();
    let solace_uid = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::BuffAdded(change) if change.buff_id == solace => Some(change.buff_uid),
            _ => None,
        })
        .unwrap();
    assert_eq!(solace_uid, 1056);
}

#[test]
fn origin_damage_from_injury_bank_applies_genesis_modifiers() {
    use crate::engine::manager::hp::HpCommand;
    use crate::engine::skill::behavior::BehaviorOpContext;
    use crate::engine::skill::behavior::registry::BehaviorHandler;
    use crate::engine::skill::rule::output::{BattleCommand, RuleOp};

    crate::test_support::init_config();
    for (stored, source_buff, genesis_taken_up_buff, expected) in [
        (625, None, None, 625),
        (625, None, Some(30980121), 718), // +15% RealHurtFix alone
        (625, Some(432821), Some(30980121), 762), // episode=21410 / battle=119403100 (+7% + +15%)
        (752, Some(432821), Some(30980122), 992), // episode=3920105 / battle=119392040 (+7% + +25%)
    ] {
        let mut attacker_buffs = vec![BuffInfo {
            uid: Some(1),
            buff_id: Some(30800141),
            from_uid: Some(10),
            act_common_params: Some(format!("770#{stored}#3489")),
            ..Default::default()
        }];
        if let Some(buff_id) = source_buff {
            attacker_buffs.push(BuffInfo {
                uid: Some(3),
                buff_id: Some(buff_id),
                from_uid: Some(10),
                ..Default::default()
            });
        }
        let mut defender_buffs = Vec::new();
        if let Some(buff_id) = genesis_taken_up_buff {
            defender_buffs.push(BuffInfo {
                uid: Some(2),
                buff_id: Some(buff_id),
                from_uid: Some(11),
                duration: Some(2),
                ..Default::default()
            });
        }
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(17_449),
                        ..Default::default()
                    }),
                    buffs: attacker_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: defender_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        let mut target = TargetContext::default();
        let mut parsed = ParsedBehavior::new(60052, "OriginDamageFromInjuryBankBuff", vec![1000]);
        parsed.config_effect = 60052;
        let ops = super::ReceivedHealDamage::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 30800161,
                transfer_count: 1,
                event: Some(&BattleEvent::HpHealed {
                    origin: crate::engine::skill::rule::CommandOrigin {
                        domain: crate::engine::skill::rule::RuleDomain::BuffAct,
                        key: crate::engine::skill::rule::DefinitionKey::new(770, "InjuryBank"),
                    },
                    source_uid: 10,
                    target_uid: 10,
                    amount: 500,
                }),
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &parsed,
        )
        .unwrap();

        let [RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss)))] = ops.as_slice() else {
            panic!("expected single HpCommand::Lose for stored={stored}, got {ops:?}");
        };
        assert_eq!(loss.source_uid, 10);
        assert_eq!(loss.target_uid, -1);
        assert_eq!(loss.config_effect, 60052);
        assert_eq!(
            loss.amount, expected,
            "stored={stored} source_buff={source_buff:?} target_buff={genesis_taken_up_buff:?}"
        );
    }
}

#[test]
fn direct_origin_damage_from_injury_bank_applies_genesis_modifiers() {
    use crate::engine::manager::hp::HpCommand;
    use crate::engine::skill::behavior::BehaviorOpContext;
    use crate::engine::skill::behavior::registry::BehaviorHandler;
    use crate::engine::skill::rule::output::{BattleCommand, RuleOp};

    crate::test_support::init_config();
    for (stored, permille, source_buff, genesis_taken_up_buff, expected) in [
        (819, 2200, None, None, 1801),
        (819, 2200, Some(432821), None, 1927), // episode=90002601 / battle=9000261 (+7%)
        (656, 1800, Some(432821), None, 1262), // episode=90003201 / battle=9000321 R2 (two-step: 1180 * 1.07 = 1262 vs single 1263)
        (1953, 2200, Some(432821), None, 4596), // episode=90003201 / battle=9000321 R5 (two-step: 4296 * 1.07 = 4596 vs single 4597)
        (878, 2200, Some(432821), Some(30980121), 2355), // episode=90003201 / battle=9000321 R9 (+7% + +15%, 1931 * 1.22 = 2355 vs single 2356)
        (836, 1800, Some(432821), Some(30980122), 1985), // episode=3920105 / battle=119392040 R4 (+7% + +25%, 1504 * 1.32 = 1985 vs single 1986)
    ] {
        let mut attacker_buffs = vec![BuffInfo {
            uid: Some(1),
            buff_id: Some(30800141),
            from_uid: Some(10),
            act_common_params: Some(format!("770#{stored}#3489")),
            ..Default::default()
        }];
        if let Some(buff_id) = source_buff {
            attacker_buffs.push(BuffInfo {
                uid: Some(3),
                buff_id: Some(buff_id),
                from_uid: Some(10),
                ..Default::default()
            });
        }
        let mut defender_buffs = Vec::new();
        if let Some(buff_id) = genesis_taken_up_buff {
            defender_buffs.push(BuffInfo {
                uid: Some(2),
                buff_id: Some(buff_id),
                from_uid: Some(11),
                duration: Some(2),
                ..Default::default()
            });
        }
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(17_449),
                        ..Default::default()
                    }),
                    buffs: attacker_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: defender_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        let mut target = TargetContext::default();
        let mut parsed =
            ParsedBehavior::new(60038, "OriginDamageFromInjuryBankBuff", vec![permille]);
        parsed.config_effect = 60038;
        let ops = super::Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 30800112,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &parsed,
        )
        .unwrap();

        let [RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss)))] = ops.as_slice() else {
            panic!("expected single HpCommand::Lose for stored={stored}, got {ops:?}");
        };
        assert_eq!(loss.source_uid, 10);
        assert_eq!(loss.target_uid, -1);
        assert_eq!(loss.config_effect, 60038);
        assert_eq!(loss.amount, expected);
    }
}

#[test]
fn origin_damage_from_injury_bank_60052_truncates_base_before_genesis() {
    use super::*;
    crate::test_support::init_config();
    // V7 episode=13500422 / battle=109390001 (30800162, 60052#1200) under 432821 (+7%) + 30980121 (+15%):
    // trunc(trunc(stored * 1200 / 1000) * 1220 / 1000) yields 653 / 1263 / 1867 (single-step would yield 654 / 1264 / 1868).
    for (stored, expected) in [(447, 653), (864, 1263), (1276, 1867)] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(17_449),
                        ..Default::default()
                    }),
                    buffs: vec![
                        BuffInfo {
                            uid: Some(1),
                            buff_id: Some(30800142),
                            from_uid: Some(10),
                            act_common_params: Some(format!("770#{stored}#4362")),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(3),
                            buff_id: Some(432821),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(2),
                        buff_id: Some(30980121),
                        from_uid: Some(11),
                        duration: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        let mut target = TargetContext::default();
        let mut parsed = ParsedBehavior::new(60052, "OriginDamageFromInjuryBankBuff", vec![1200]);
        parsed.config_effect = 60052;
        let ops = super::ReceivedHealDamage::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 30800162,
                transfer_count: 1,
                event: Some(&BattleEvent::HpHealed {
                    origin: crate::engine::skill::rule::CommandOrigin {
                        domain: crate::engine::skill::rule::RuleDomain::BuffAct,
                        key: crate::engine::skill::rule::DefinitionKey::new(770, "InjuryBank"),
                    },
                    source_uid: 10,
                    target_uid: 10,
                    amount: 500,
                }),
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &parsed,
        )
        .unwrap();

        let [RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss)))] = ops.as_slice() else {
            panic!("expected single HpCommand::Lose for stored={stored}, got {ops:?}");
        };
        assert_eq!(loss.config_effect, 60052);
        assert_eq!(loss.amount, expected, "stored={stored}");
    }
}

#[test]
fn clear_injury_bank_origin_damage_60040_applies_direct_genesis_modifiers() {
    use crate::engine::manager::buff::BuffCommand;
    use crate::engine::manager::hp::HpCommand;
    use crate::engine::skill::behavior::BehaviorOpContext;
    use crate::engine::skill::behavior::registry::BehaviorHandler;
    use crate::engine::skill::rule::output::{BattleCommand, RuleOp};

    crate::test_support::init_config();
    for (stored, permille, source_buff, target_buff, expected) in [
        (1761, 10_000, None, None, Some(17_610)),
        (1761, 10_000, Some(432821), None, Some(18_842)), // episode=90002601 / battle=9000261 R6 (+7%)
        (1761, 10_000, Some(432821), Some(30980121), Some(21_484)), // +7% + +15% = 1.22
        (1761, 0, Some(432821), None, None),              // 38530802 clear-only
    ] {
        let mut attacker_buffs = vec![BuffInfo {
            uid: Some(1),
            buff_id: Some(30800141),
            from_uid: Some(10),
            act_common_params: Some(format!("770#{stored}#3489")),
            ..Default::default()
        }];
        if let Some(buff_id) = source_buff {
            attacker_buffs.push(BuffInfo {
                uid: Some(3),
                buff_id: Some(buff_id),
                from_uid: Some(10),
                duration: Some(2),
                ..Default::default()
            });
        }
        let mut defender_buffs = Vec::new();
        if let Some(buff_id) = target_buff {
            defender_buffs.push(BuffInfo {
                uid: Some(2),
                buff_id: Some(buff_id),
                from_uid: Some(11),
                duration: Some(2),
                ..Default::default()
            });
        }
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(17_449),
                        ..Default::default()
                    }),
                    buffs: attacker_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(50_000),
                    attr: Some(HeroAttribute {
                        hp: Some(50_000),
                        ..Default::default()
                    }),
                    buffs: defender_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        let mut target = TargetContext::default();
        let mut parsed = ParsedBehavior::new(
            60040,
            "ClearInjuryBankBuffOriginDamage",
            vec![permille, 1, 0],
        );
        parsed.config_effect = 60040;

        let ops = super::Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 30800131,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &parsed,
        )
        .unwrap();

        match expected {
            Some(expected_amount) => {
                let [
                    RuleOp::Command(BattleCommand::Buff(
                        BuffCommand::SetStateSnapshotWithConfigEffect {
                            update: clear,
                            config_effect,
                        },
                    )),
                    RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss))),
                ] = ops.as_slice()
                else {
                    panic!(
                        "expected SetStateSnapshotWithConfigEffect + HpCommand::Lose, got {ops:?}"
                    );
                };
                assert_eq!(clear.params.as_deref(), Some("770#0#3489"));
                assert_eq!(*config_effect, 60040);
                assert_eq!(loss.config_effect, 60040);
                assert_eq!(loss.amount, expected_amount);
            }
            None => {
                let [
                    RuleOp::Command(BattleCommand::Buff(
                        BuffCommand::SetStateSnapshotWithConfigEffect {
                            update: clear,
                            config_effect,
                        },
                    )),
                ] = ops.as_slice()
                else {
                    panic!(
                        "expected SetStateSnapshotWithConfigEffect only for permille=0, got {ops:?}"
                    );
                };
                assert_eq!(clear.params.as_deref(), Some("770#0#3489"));
                assert_eq!(*config_effect, 60040);
            }
        }
    }
}
