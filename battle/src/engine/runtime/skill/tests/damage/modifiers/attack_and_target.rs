use super::*;

#[test]
fn target_passive_and_attack_local_attribute_are_applied_to_damage() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(2),
                    buff_id: Some(30920155),
                    from_uid: Some(10),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                passive_skill: vec![70009],
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(31040005),
                    from_uid: Some(10),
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
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    const SKILL_ID: i32 = 999_999_001;
    catalog.insert_damage_rate(SKILL_ID, 1_000);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: SKILL_ID,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    let mut determinism = RoundDeterminism::default();
    let mut execution = SkillExecution::new(TargetContext::default());
    execution.configured_targets = Some(vec![-1]);

    let damage = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        SKILL_ID,
        &mut determinism,
        &mut execution,
    )
    .unwrap();

    assert!(matches!(
        damage.damage.as_slice(),
        [HpCommand::Damage(crate::engine::manager::hp::HpDamage {
            amount: 880,
            ..
        })]
    ));
}

#[test]
fn source_passive_attack_modifier_is_collected_by_runtime_damage() {
    const SKILL_ID: i32 = 999_999_002;
    const PASSIVE_ID: i32 = 999_999_003;
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![PASSIVE_ID],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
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
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    catalog.insert_damage_rate(SKILL_ID, 1_000);
    catalog.insert(ParsedSkillEffect {
        skill_id: PASSIVE_ID,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(10004, "AttrFix", vec![AttrId::DmgBonus as i32, 100]),
            TargetRequest {
                code: crate::engine::skill::target::request::SOURCE_TARGET_CODE,
                raw: Vec::new(),
            },
        )],
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: SKILL_ID,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    let mut execution = SkillExecution::new(TargetContext::default());
    execution.configured_targets = Some(vec![-1]);

    let damage = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        SKILL_ID,
        &mut RoundDeterminism::default(),
        &mut execution,
    )
    .unwrap();

    assert!(matches!(
        damage.damage.as_slice(),
        [HpCommand::Damage(crate::engine::manager::hp::HpDamage {
            amount: 1_100,
            ..
        })]
    ));
}

#[test]
fn paid_action_damage_uses_committed_source_and_target_state() {
    crate::test_support::init_config();
    const SKILL_ID: i32 = 999_999_008;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(434421),
                    from_uid: Some(10),
                    layer: Some(4),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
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
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri_dmg: Some(1_400),
            ..Default::default()
        },
    );
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    catalog.insert(ParsedSkillEffect {
        skill_id: SKILL_ID,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(SKILL_ID, 1_000);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: SKILL_ID,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
    let mut execution = SkillExecution::with_payment(
        TargetContext::default(),
        Some(crate::engine::skill::action::ActionPayment::ExPoint {
            cost: crate::engine::manager::ex_point::ExPointCommand::Spend(
                crate::engine::manager::ex_point::ExPointChange {
                    origin: CommandOrigin {
                        domain: RuleDomain::Skill,
                        key: DefinitionKey::new(0, "TestPaidAction"),
                    },
                    source_uid: 10,
                    target_uid: 10,
                    delta: -5,
                    config_effect: 0,
                    effect_type: 0,
                },
            ),
            composition: Vec::new(),
        }),
    );
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_hidden_crits(SKILL_ID, 10, [true]);
    let mut damage = None;

    loop {
        let emission = emit_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut determinism,
            &mut execution,
            &SkillOpTrigger::Active,
        )
        .unwrap();
        if emission
            .ops
            .iter()
            .any(|emission| matches!(&emission.op, RuleOp::PaySkillAction { .. }))
        {
            managers.buff.add_replacing_excluded_with_layer_specified(
                &managers.hp,
                10,
                10,
                434421,
                5,
                true,
            );
            managers.buff.add_replacing_excluded_with_layer_specified(
                &managers.hp,
                -1,
                -1,
                204,
                1,
                true,
            );
            managers.attribute.override_ex(
                -1,
                &HeroExAttribute {
                    cri_def: Some(200),
                    ..Default::default()
                },
            );
        }
        damage = emission
            .ops
            .iter()
            .find_map(|emission| match &emission.op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) => {
                    Some(damage.amount)
                }
                RuleOp::Command(BattleCommand::HpBatch(commands)) => {
                    commands.iter().find_map(|command| match command {
                        HpCommand::Damage(damage) => Some(damage.amount),
                        _ => None,
                    })
                }
                _ => None,
            })
            .or(damage);
        let Some(continuation) = emission.continuation else {
            break;
        };
        invocation = continuation;
    }

    assert_eq!(managers.buff.buff_id_amount(10, 434421), 9);
    assert!(managers.buff.has_buff_id(-1, 204));
    assert_eq!(managers.attribute.get(-1, AttrId::CriticalDef), 200);
    assert_eq!(damage, Some(1_140));
}

#[test]
fn configured_single_and_mass_attack_penalties_follow_the_skill_target_count() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        uid: Some(1),
                        buff_id: Some(3091),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(2),
                        buff_id: Some(3101),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2]
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    let damage_amounts = |logic_target| {
        let mut catalog = SkillEffectCatalog::default();
        const SKILL_ID: i32 = 999_999_004;
        catalog.insert(ParsedSkillEffect {
            skill_id: SKILL_ID,
            slots: Vec::new(),
        });
        catalog.insert_damage_rate(SKILL_ID, 1_000);
        catalog.insert_logic_target(SKILL_ID, logic_target);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: SKILL_ID,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Active,
        )
        .unwrap()
        .into_iter()
        .flat_map(|op| match op {
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) => {
                vec![damage.amount]
            }
            RuleOp::Command(BattleCommand::HpBatch(commands)) => commands
                .into_iter()
                .filter_map(|command| match command {
                    HpCommand::Damage(damage) => Some(damage.amount),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect::<Vec<_>>()
    };

    assert_eq!(damage_amounts(1), vec![700]);
    assert_eq!(damage_amounts(201), vec![700, 700]);
}

#[test]
fn typed_be_attacked_reduction_uses_the_attackers_damage_type() {
    crate::test_support::init_config();
    let damage_amount = |source_model_id| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(source_model_id),
                    entity_type: Some(1),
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
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(3),
                        buff_id: Some(3131),
                        from_uid: Some(-1),
                        count: Some(1),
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
        let mut catalog = SkillEffectCatalog::default();
        const SKILL_ID: i32 = 999_999_005;
        catalog.insert(ParsedSkillEffect {
            skill_id: SKILL_ID,
            slots: Vec::new(),
        });
        catalog.insert_damage_rate(SKILL_ID, 1_000);
        catalog.insert_logic_target(SKILL_ID, 1);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: SKILL_ID,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);

        emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Active,
        )
        .unwrap()
        .into_iter()
        .find_map(|op| match op {
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) => Some(damage.amount),
            RuleOp::Command(BattleCommand::HpBatch(commands)) => {
                commands.into_iter().find_map(|command| match command {
                    HpCommand::Damage(damage) => Some(damage.amount),
                    _ => None,
                })
            }
            _ => None,
        })
        .unwrap()
    };

    assert_eq!(damage_amount(3070), 1_250);
    assert_eq!(damage_amount(3102), 1_000);
}

#[test]
fn linked_damage_uses_its_credited_sources_damage_type() {
    crate::test_support::init_config();
    let damage_pair = |target_buffs| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        model_id: Some(3102),
                        entity_type: Some(1),
                        current_hp: Some(1_000),
                        attr: Some(HeroAttribute {
                            hp: Some(1_000),
                            attack: Some(1_000),
                            ..Default::default()
                        }),
                        buffs: vec![BuffInfo {
                            uid: Some(1),
                            buff_id: Some(31050144),
                            from_uid: Some(20),
                            count: Some(1),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(20),
                        model_id: Some(3070),
                        entity_type: Some(1),
                        current_hp: Some(1_000),
                        attr: Some(HeroAttribute {
                            hp: Some(1_000),
                            attack: Some(1_000),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: target_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::default();
        const SKILL_ID: i32 = 999_999_006;
        catalog.insert_damage_rate(SKILL_ID, 1_000);
        let invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: SKILL_ID,
        }
        .into();
        let mut execution = SkillExecution::new(TargetContext::default());
        execution.configured_targets = Some(vec![-1]);
        for activation in plan::LinkedDamagePlan::activations(&invocation, &managers, &execution) {
            execution.activate_additional_damage(activation.additional);
        }
        let damage = plan::damage_ops(
            &invocation,
            &managers,
            &pool,
            &catalog,
            SKILL_ID,
            &mut RoundDeterminism::default(),
            &mut execution,
        )
        .unwrap();
        let [HpCommand::Damage(main)] = damage.damage.as_slice() else {
            panic!("expected main damage")
        };
        assert_eq!(damage.additional_damage.len(), 1);
        let batch = damage.additional_damage.into_iter().next().unwrap();
        assert_eq!(batch.hits.len(), 1);
        let hit = batch
            .hits
            .into_iter()
            .next()
            .unwrap()
            .resolve(&pool, &managers)
            .unwrap();
        let [HpCommand::Damage(linked)] = hit.commands.as_slice() else {
            panic!("expected linked damage")
        };
        (main.amount, linked.amount)
    };
    let baseline = damage_pair(Vec::new());
    let typed = damage_pair(vec![BuffInfo {
        uid: Some(3),
        buff_id: Some(3131),
        from_uid: Some(-1),
        count: Some(1),
        ..Default::default()
    }]);

    assert_eq!(typed.0, baseline.0);
    assert!(typed.1 > baseline.1);
}

#[test]
fn captured_additional_target_order_does_not_control_damage() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut source = entity(10);
    source.buffs.push(BuffInfo {
        uid: Some(1),
        buff_id: Some(31260151),
        from_uid: Some(10),
        count: Some(2),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1), entity(-2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    const SKILL_ID: i32 = 999_999_004;
    catalog.insert(ParsedSkillEffect {
        skill_id: SKILL_ID,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(SKILL_ID, 1_000);
    catalog.insert_logic_target(SKILL_ID, 202);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: SKILL_ID,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([
        crate::engine::runtime::determinism::SkillTargetChoice {
            skill_id: SKILL_ID,
            source_uid: 10,
            target_code: 202,
            targets: vec![-1, -2],
            additional_targets: vec![-2, -1],
            crit_targets: Vec::new(),
            additional_crit_targets: vec![-1],
        },
    ]);

    let mut dispatch_execution = SkillExecution::new(TargetContext::default());
    emit_ops(
        invocation.clone(),
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &mut dispatch_execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert_eq!(dispatch_execution.additional_damage_targets, None);

    let mut execution = SkillExecution::new(TargetContext::default());
    execution.configured_targets = Some(vec![-1, -2]);
    execution.additional_damage_targets = dispatch_execution.additional_damage_targets;
    for activation in plan::LinkedDamagePlan::activations(&invocation, &managers, &execution) {
        execution.activate_additional_damage(activation.additional);
    }
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([
        crate::engine::runtime::determinism::SkillTargetChoice {
            skill_id: SKILL_ID,
            source_uid: 10,
            target_code: 202,
            targets: vec![-1, -2],
            additional_targets: vec![-2, -1],
            crit_targets: Vec::new(),
            additional_crit_targets: vec![-1],
        },
    ]);
    let hits = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        SKILL_ID,
        &mut determinism,
        &mut execution,
    )
    .unwrap()
    .additional_damage
    .into_iter()
    .flat_map(|batch| batch.hits)
    .filter_map(|hit| hit.resolve(&pool, &managers))
    .flat_map(|hit| hit.commands)
    .filter_map(|command| match command {
        HpCommand::Damage(hit) => Some((hit.target_uid, hit.hurt.is_crit)),
        _ => None,
    })
    .collect::<Vec<_>>();

    assert_eq!(hits, vec![(-1, true), (-2, false)]);
}

#[test]
fn source_targeted_runtime_condition_attr_fix_uses_primary_target_across_mass_hits() {
    crate::test_support::init_config();
    const SKILL_ID: i32 = 999_999_011;
    let run = |passive_skill: i32| {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![passive_skill],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(-1),
                        team_type: Some(2),
                        current_hp: Some(10_000),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            ..Default::default()
                        }),
                        buffs: vec![BuffInfo {
                            uid: Some(100),
                            buff_id: Some(30620111),
                            from_uid: Some(10),
                            layer: Some(1),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-2),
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
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        catalog.insert_damage_rate(SKILL_ID, 1_000);
        catalog.insert_logic_target(SKILL_ID, 201);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: SKILL_ID,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        let mut execution = SkillExecution::new(TargetContext {
            runtime_target_uid: -1,
            active_skill_id: SKILL_ID,
            active_skill_source_uid: 10,
            active_skill_is_attack: true,
            ..Default::default()
        });
        execution.configured_targets = Some(vec![-1, -2]);
        let damage = plan::damage_ops(
            &invocation,
            &managers,
            &pool,
            &catalog,
            SKILL_ID,
            &mut RoundDeterminism::default(),
            &mut execution,
        )
        .unwrap();
        damage
            .damage
            .into_iter()
            .filter_map(|command| match command {
                HpCommand::Damage(hit) => Some((hit.target_uid, hit.amount)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    // 71005 -> 66005 (conditionTarget=204, behaviorTarget=103): caster gains +30% DMG Dealt
    // across all hits when the primary target (-1) holds a Neg Status (30620111).
    assert_eq!(run(71005), vec![(-1, 1_300), (-2, 1_300)]);
    // 30211 (conditionTarget=204, behaviorTarget=999): target-from-condition +18% applies only to
    // the debuffed hit target (-1), leaving the clean secondary target (-2) at base 1000.
    assert_eq!(run(30211), vec![(-1, 1_180), (-2, 1_000)]);
}

#[test]
fn source_targeted_runtime_condition_attr_fix_checks_every_active_attack_target() {
    crate::test_support::init_config();
    const SKILL_ID: i32 = 999_999_012;
    let run = |passive_skill: i32, debuffed_uids: &[i64]| {
        let defender = |uid: i64| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(2),
            current_hp: Some(10_000),
            attr: Some(HeroAttribute {
                hp: Some(10_000),
                ..Default::default()
            }),
            buffs: if debuffed_uids.contains(&uid) {
                vec![BuffInfo {
                    uid: Some(100 - uid),
                    buff_id: Some(30620111),
                    from_uid: Some(10),
                    layer: Some(1),
                    ..Default::default()
                }]
            } else {
                Vec::new()
            },
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![passive_skill],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![defender(-1), defender(-2), defender(-3)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        catalog.insert_damage_rate(SKILL_ID, 1_000);
        catalog.insert_logic_target(SKILL_ID, 201);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: SKILL_ID,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        let mut execution = SkillExecution::new(TargetContext {
            runtime_target_uid: -1,
            active_skill_id: SKILL_ID,
            active_skill_source_uid: 10,
            active_skill_is_attack: true,
            ..Default::default()
        });
        execution.configured_targets = Some(vec![-1, -2]);
        let damage = plan::damage_ops(
            &invocation,
            &managers,
            &pool,
            &catalog,
            SKILL_ID,
            &mut RoundDeterminism::default(),
            &mut execution,
        )
        .unwrap();
        damage
            .damage
            .into_iter()
            .filter_map(|command| match command {
                HpCommand::Damage(hit) => Some((hit.target_uid, hit.amount)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    // Primary target (-1) clean, secondary active target (-2) debuffed:
    // 71005 (behaviorTarget=103) grants +30% across both hits; 30211 (behaviorTarget=999) only -2.
    assert_eq!(run(71005, &[-2]), vec![(-1, 1_300), (-2, 1_300)]);
    assert_eq!(run(30211, &[-2]), vec![(-1, 1_000), (-2, 1_180)]);
    // Both active targets debuffed: 71005 grants +30% once (no double-count).
    assert_eq!(run(71005, &[-1, -2]), vec![(-1, 1_300), (-2, 1_300)]);
    // Only untargeted 3rd enemy (-3) debuffed: active targets [-1, -2] are clean -> base 1000.
    assert_eq!(run(71005, &[-3]), vec![(-1, 1_000), (-2, 1_000)]);
}

#[test]
fn main_target_condition_205_stays_pinned_to_primary_target_unlike_attack_targets_204() {
    crate::test_support::init_config();
    const SKILL_ID: i32 = 999_999_013;
    let run = |frozen_uids: &[i64]| {
        let defender = |uid: i64| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(2),
            current_hp: Some(10_000),
            attr: Some(HeroAttribute {
                hp: Some(10_000),
                ..Default::default()
            }),
            buffs: if frozen_uids.contains(&uid) {
                vec![BuffInfo {
                    uid: Some(200 - uid),
                    buff_id: Some(4004),
                    from_uid: Some(10),
                    layer: Some(1),
                    ..Default::default()
                }]
            } else {
                Vec::new()
            },
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![6190115],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![defender(-1), defender(-2)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        catalog.insert_damage_rate(SKILL_ID, 1_000);
        catalog.insert_logic_target(SKILL_ID, 201);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: SKILL_ID,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        let mut execution = SkillExecution::new(TargetContext {
            runtime_target_uid: -1,
            active_skill_id: SKILL_ID,
            active_skill_source_uid: 10,
            active_skill_is_attack: true,
            ..Default::default()
        });
        execution.configured_targets = Some(vec![-1, -2]);
        let damage = plan::damage_ops(
            &invocation,
            &managers,
            &pool,
            &catalog,
            SKILL_ID,
            &mut RoundDeterminism::default(),
            &mut execution,
        )
        .unwrap();
        damage
            .damage
            .into_iter()
            .filter_map(|command| match command {
                HpCommand::Damage(hit) => Some((hit.target_uid, hit.amount)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    // 6190115 (conditionTarget=205, behaviorTarget=103): "if the main target is in [Freeze],
    // DMG Dealt +30% for the attack". Triggers when primary (-1) is frozen, NOT when only
    // secondary (-2) is frozen.
    assert_eq!(run(&[-1]), vec![(-1, 1_300), (-2, 1_300)]);
    assert_eq!(run(&[-2]), vec![(-1, 1_000), (-2, 1_000)]);
}

#[test]
fn expanded_60036_target_skips_pre_expansion_incoming_attack_modifiers() {
    crate::test_support::init_config();
    let enemy = |uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        career: Some(2),
        current_hp: Some(50_000),
        attr: Some(HeroAttribute {
            hp: Some(50_000),
            defense: Some(0),
            mdefense: Some(0),
            ..Default::default()
        }),
        passive_skill: vec![370003002],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                model_id: Some(1),
                team_type: Some(1),
                career: Some(3),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-2), enemy(-3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [370001002, 370003002], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 370001002,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-2);
    let mut execution = SkillExecution::new(TargetContext {
        runtime_target_uid: -2,
        active_skill_id: 370001002,
        active_skill_source_uid: -1,
        active_skill_is_attack: true,
        additional_skill_target_count: 1,
        ..Default::default()
    });
    let damage = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        370001002,
        &mut RoundDeterminism::default(),
        &mut execution,
    )
    .unwrap();
    let hits = damage
        .damage
        .into_iter()
        .filter_map(|command| match command {
            HpCommand::Damage(hit) => Some((hit.target_uid, hit.amount)),
            _ => None,
        })
        .collect::<Vec<_>>();

    // Plant (3) vs Star (2) stronger afflatus: 1000 * 1.5 * 1.6 = 2400 on primary (-2) with
    // 370003002's 33204 (+300 CareerRatioFix), vs 1000 * 1.5 * 1.3 = 1950 on 60036-expanded (-3).
    assert_eq!(hits, vec![(-2, 2_400), (-3, 1_950)]);
}

#[test]
fn passive_logic_target_condition_does_not_inherit_active_skill_logic_target() {
    crate::test_support::init_config();
    let run = |shielded_uids: &[i64]| {
        let defender = |uid: i64| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(2),
            current_hp: Some(10_000),
            shield_value: shielded_uids.contains(&uid).then_some(1_000),
            attr: Some(HeroAttribute {
                hp: Some(10_000),
                ..Default::default()
            }),
            buffs: if shielded_uids.contains(&uid) {
                vec![BuffInfo {
                    uid: Some(300 - uid),
                    buff_id: Some(30470154),
                    from_uid: Some(-1),
                    duration: Some(2),
                    ..Default::default()
                }]
            } else {
                Vec::new()
            },
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![7253803],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![defender(-1), defender(-2), defender(-3), defender(-4)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog =
            SkillEffectCatalog::from_roots(config::configs::get(), [3180261, 7253803], []);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 3180261,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        let mut execution = SkillExecution::new(TargetContext {
            runtime_target_uid: -1,
            active_skill_id: 3180261,
            active_skill_source_uid: 10,
            active_skill_is_attack: true,
            logic_target: 201,
            ..Default::default()
        });
        execution.configured_targets = Some(vec![-1, -2]);
        let damage = plan::damage_ops(
            &invocation,
            &managers,
            &pool,
            &catalog,
            3180261,
            &mut RoundDeterminism::default(),
            &mut execution,
        )
        .unwrap();
        damage
            .damage
            .into_iter()
            .filter_map(|command| match command {
                HpCommand::Damage(hit) => Some((hit.target_uid, hit.amount)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    // 7253803 slot 9 (conditionTarget=0, logicTarget=0) must not inherit 3180261's
    // logicTarget=201 (SingleOrRandomEnemy) onto untargeted shielded enemies (-3, -4).
    assert_eq!(run(&[-3, -4]), vec![(-1, 1_500), (-2, 1_500)]);
    // When the attacked target (-1) itself holds a Shield, +50% DMG Dealt applies.
    assert_eq!(run(&[-1]), vec![(-1, 2_250), (-2, 2_250)]);
}

#[test]
fn no_act_extra_attack_applies_extra_bullet_and_skips_passive_attack_modifiers() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                career: Some(3),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![7253803],
                buffs: vec![BuffInfo {
                    uid: Some(901),
                    buff_id: Some(91130038),
                    from_uid: Some(10),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                career: Some(2),
                current_hp: Some(10_000),
                shield_value: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                passive_skill: vec![370003003],
                buffs: vec![BuffInfo {
                    uid: Some(902),
                    buff_id: Some(30470154),
                    from_uid: Some(-1),
                    duration: Some(2),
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
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [3180251, 7253803, 370003003], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 3180251,
    }
    .into();
    invocation.mode = SkillExecutionMode::NoAct;
    invocation.target = SkillTarget::Explicit(-1);
    let mut execution = SkillExecution::new(TargetContext {
        runtime_target_uid: -1,
        active_skill_id: 3180251,
        active_skill_source_uid: 10,
        active_skill_is_attack: true,
        ..Default::default()
    });
    let damage = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        3180251,
        &mut RoundDeterminism::default(),
        &mut execution,
    )
    .unwrap();
    let hits = damage
        .damage
        .into_iter()
        .filter_map(|command| match command {
            HpCommand::Damage(hit) => Some((hit.target_uid, hit.amount)),
            _ => None,
        })
        .collect::<Vec<_>>();

    // Plant (3) vs Star (2) stronger afflatus (1.3x, without 370003003's +40% career bonus),
    // 200% skill rate, +50% DMG Bonus from 91130038 (740 AttrOnlyCalDamageInExtra) only
    // (without 7253803's +50% Shield bonus): 1000 * 2.0 * 1.3 * 1.5 = 3900.
    assert_eq!(hits, vec![(-1, 3_900)]);
}
