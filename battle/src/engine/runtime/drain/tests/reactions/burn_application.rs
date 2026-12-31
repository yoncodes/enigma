use super::*;

#[test]
fn burn_returns_count_admitted_layers_before_the_cap() {
    crate::test_support::init_config();
    const BURN: i32 = 4150001;
    let buff = |uid, buff_id, layer| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(10),
        layer,
        ..Default::default()
    };
    for (resident, expected_attempts) in [
        (buff(21, BURN, Some(10)), 24),
        (buff(21, BURN, Some(30)), 24),
        (
            BuffInfo {
                uid: None,
                duration: Some(0),
                ..buff(21, BURN, Some(30))
            },
            24,
        ),
        (buff(21, 11730031, None), 0),
    ] {
        let restored_at_cap = resident.uid.is_none();
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    passive_skill: vec![200],
                    buffs: vec![buff(20, BURN, Some(24))],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    buffs: vec![resident],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut passive = SkillEffectSlot::new(
            ParsedBehavior::new(60059, "AddBurnBySkillAddBurnCount", vec![BURN, 1]),
            TargetRequest::self_only(),
        );
        passive.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), "210");
        passive.compiled_route = ConditionRoute::compile(&passive.conditions, Default::default());
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::new(60068, "AddBuffByBuffLayer", vec![BURN, BURN, 1]),
                TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            )],
        });
        catalog.insert(ParsedSkillEffect {
            skill_id: 200,
            slots: vec![passive],
        });
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();
        let attempts = result.outcomes.iter().filter(|outcome| {
            matches!(outcome, RuleOutcome::Buff(changes) if changes.origin.key.opcode == 60059)
        }).count();
        assert_eq!(attempts, expected_attempts);
        if restored_at_cap {
            assert!(result.outcomes.iter().any(|outcome| {
                matches!(outcome, RuleOutcome::Buff(changes) if changes.origin.key.opcode == 60068 && changes.change.refreshed.is_empty())
            }));
        }
        if expected_attempts == 0 {
            assert!(result.events.iter().any(|event| {
                matches!(event, BattleEvent::BuffRejected(change) if change.target_uid == -1 && change.buff_id == BURN)
            }));
        } else {
            assert_eq!(managers.buff.max_id_or_type_layer(-1, BURN), 30);
        }
    }
}

#[test]
fn after_hit_overflow_counts_the_main_targets_committed_burn_refresh() {
    crate::test_support::init_config();
    const BURN: i32 = 4150001;
    const REWARD: i32 = 30810109;
    for (main_layers, expected_reward) in [(30, 20), (25, 10), (17, 0)] {
        let defender = |uid, layers| FightEntityInfo {
            uid: Some(uid),
            current_hp: Some(10000),
            buffs: vec![BuffInfo {
                uid: Some(20 - uid),
                buff_id: Some(BURN),
                from_uid: Some(10),
                layer: Some(layers),
                ..Default::default()
            }],
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(10000),
                    attr: Some(HeroAttribute {
                        hp: Some(10000),
                        attack: Some(1000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![defender(-1, main_layers), defender(-2, 29)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let slot = |behavior, target, condition: &str| {
            let mut slot = SkillEffectSlot::new(
                behavior,
                TargetRequest {
                    code: target,
                    raw: Vec::new(),
                },
            );
            slot.conditions = crate::engine::skill::condition::parse_conditions(
                config::configs::get(),
                condition,
            );
            slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
            slot
        };
        let grant = |buff_id, amount, target, condition| {
            slot(
                ParsedBehavior::new(1, "AddBuff", vec![buff_id, amount]),
                target,
                condition,
            )
        };
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![
                grant(BURN, 10, 233, "201"),
                grant(BURN, 5, 216, "201"),
                grant(REWARD, 1, 103, "564210"),
                slot(
                    ParsedBehavior::new(50008, "DirectUseSkill", vec![200]),
                    233,
                    "402",
                ),
                slot(
                    ParsedBehavior::new(60010, "DisperseForce2", vec![REWARD]),
                    103,
                    "402",
                ),
                slot(
                    ParsedBehavior::new(50008, "DirectUseSkill", vec![300]),
                    233,
                    "402",
                ),
            ],
        });
        catalog.insert(ParsedSkillEffect {
            skill_id: 200,
            slots: Vec::new(),
        });
        catalog.insert_logic_target(200, 1);
        catalog.insert_damage_rate(200, 1000);
        catalog.insert(ParsedSkillEffect {
            skill_id: 300,
            slots: Vec::new(),
        });
        catalog.insert_logic_target(300, 1);
        catalog.insert_damage_rate(300, 1000);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        invocation.mode = SkillExecutionMode::Active;
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();
        assert_eq!(
            managers.buff.max_id_or_type_layer(-1, BURN),
            (main_layers + 10).min(30)
        );
        assert_eq!(managers.buff.max_id_or_type_layer(-2, BURN), 30);
        let reward = result.events.iter().find_map(|event| match event {
            BattleEvent::BuffAdded(change) if change.buff_id == REWARD => Some(change.after_amount),
            _ => None,
        });
        assert_eq!(reward.unwrap_or_default(), expected_reward);
        let hit = result
            .events
            .iter()
            .position(|event| matches!(event, BattleEvent::Hit(hit) if hit.skill_id == 200))
            .expect("the deferred cast must hit");
        if expected_reward > 0 {
            let added = result.events.iter().position(|event| {
                matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == REWARD)
            }).unwrap();
            let removed = result.events.iter().position(|event| {
                matches!(event, BattleEvent::BuffRemoved(change) if change.buff_id == REWARD)
            }).unwrap();
            let sibling_hit = result
                .events
                .iter()
                .position(|event| matches!(event, BattleEvent::Hit(hit) if hit.skill_id == 300))
                .expect("the later sibling must hit");
            assert!(added < hit && hit < removed && removed < sibling_hit);
        }
        assert!(!managers.buff.has_buff_id(10, REWARD));
    }
}

#[test]
fn burn_returns_reserve_one_child_uid_before_first_grant_across_add_refresh_and_immunity() {
    crate::test_support::init_config();
    const BURN: i32 = 4150001;
    const REFUSE_BURN: i32 = 30940191;
    for (initial_self_buffs, expected_burn_uid) in [
        (Vec::new(), Some(1004)),
        (
            vec![BuffInfo {
                uid: Some(900),
                buff_id: Some(BURN),
                from_uid: Some(10),
                layer: Some(2),
                ..Default::default()
            }],
            Some(900),
        ),
        (
            vec![BuffInfo {
                uid: Some(900),
                buff_id: Some(REFUSE_BURN),
                from_uid: Some(10),
                duration: Some(1),
                ..Default::default()
            }],
            None,
        ),
    ] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(10_000),
                    passive_skill: vec![200],
                    buffs: initial_self_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(10_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut passive = SkillEffectSlot::new(
            ParsedBehavior::new(60059, "AddBurnBySkillAddBurnCount", vec![BURN, 1]),
            TargetRequest::self_only(),
        );
        passive.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), "210");
        passive.compiled_route = ConditionRoute::compile(&passive.conditions, Default::default());
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::new(1, "AddBuff", vec![BURN, 2]),
                TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            )],
        });
        catalog.insert(ParsedSkillEffect {
            skill_id: 200,
            slots: vec![passive],
        });
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();

        let target_burn_uid = managers
            .buff
            .buff_id_uid(-1, BURN)
            .expect("target burn should be applied");
        assert_eq!(managers.buff.buff_id_uid(10, BURN), expected_burn_uid);
        let marker = managers
            .buff
            .add(&managers.hp, 10, 10, 201, 0)
            .expect("marker buff should allocate next normal UID");
        assert_eq!(marker.buff.uid, Some(target_burn_uid + 5));
    }
}

#[test]
fn burn_returns_cap_fresh_adds_while_keeping_refresh_layers() {
    crate::test_support::init_config();
    const BURN: i32 = 4150001;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![200],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(BURN),
                    from_uid: Some(10),
                    layer: Some(35),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(21),
                        buff_id: Some(BURN),
                        from_uid: Some(10),
                        layer: Some(9),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut passive = SkillEffectSlot::new(
        ParsedBehavior::new(60059, "AddBurnBySkillAddBurnCount", vec![BURN, 1]),
        TargetRequest::self_only(),
    );
    passive.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "210");
    passive.compiled_route = ConditionRoute::compile(&passive.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(60068, "AddBuffByBuffLayer", vec![BURN, BURN, 1]),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: vec![passive],
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();
    let attempts = result
        .outcomes
        .iter()
        .filter(|outcome| {
            matches!(outcome, RuleOutcome::Buff(changes) if changes.origin.key.opcode == 60059)
        })
        .count();
    assert_eq!(attempts, 65);
    assert_eq!(managers.buff.max_id_or_type_layer(-1, BURN), 30);
    assert_eq!(managers.buff.max_id_or_type_layer(-2, BURN), 30);
}

#[test]
fn burn_returns_count_preignition_burn_inflicted_on_skill_effect_started() {
    crate::test_support::init_config();
    const BURN: i32 = 4150001;
    const PREIGNITION: i32 = 4150002;
    const HARDNESS_TESTING: i32 = 30941111;
    const BODILY_FURNACE: i32 = 30941141;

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
                passive_skill: vec![BODILY_FURNACE],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(PREIGNITION),
                    from_uid: Some(11),
                    count: Some(1),
                    layer: Some(6),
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
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(21),
                    buff_id: Some(BURN),
                    from_uid: Some(11),
                    count: Some(1),
                    layer: Some(30),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [HARDNESS_TESTING, BODILY_FURNACE],
        [BURN, PREIGNITION],
    );
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: HARDNESS_TESTING,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .expect("drains attack with preignition and burn return");

    let attempts = result
        .outcomes
        .iter()
        .filter(|outcome| {
            matches!(outcome, RuleOutcome::Buff(changes) if changes.origin.key.opcode == 60059)
        })
        .count();
    assert_eq!(attempts, 12);
    assert_eq!(managers.buff.max_id_or_type_layer(10, BURN), 12);
}
