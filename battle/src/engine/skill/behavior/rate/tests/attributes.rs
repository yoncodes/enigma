use super::*;

#[test]
fn hot_sauce_expert_scales_attack_damage_bonus_with_held_moxie() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_game_db(config::configs::get());
    for moxie in [0, 7] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    ex_point: Some(moxie),
                    ex_point_max: Some(10),
                    passive_skill: vec![30320141],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut modifiers = SkillModifiers::default();
        emit_passive_attack_attributes(
            &mut modifiers,
            10,
            30320251,
            &[30320141],
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    active_skill_is_attack: true,
                    hit_source_uid: 10,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
        );
        let expected = if moxie == 0 {
            vec![]
        } else {
            vec![(AttrId::DmgBonus, 420)]
        };
        assert_eq!(modifiers.attack_attributes, expected);
        assert_eq!(managers.ex_point.get(10), moxie);
    }
}

#[test]
fn moxie_attribute_rejects_attributes_outside_its_damage_route() {
    let behavior = ParsedBehavior::new(
        10010,
        "AttrFixExPoint",
        vec![AttrId::DazeResistance.id(), 60],
    );
    let supports = crate::engine::skill::behavior::registry::find(&behavior)
        .and_then(|definition| definition.supports)
        .expect("expected a Moxie attribute validator");
    assert!(!supports(&behavior));
}

#[test]
fn attr_fix_keeps_caster_and_target_penetration_separate() {
    let mut modifiers = SkillModifiers::default();
    for (target_uid, delta) in [(10, 250), (20, 100)] {
        assert!(emit(
            &mut modifiers,
            10,
            target_uid,
            None,
            30630122,
            0,
            &ParsedBehavior::new(10004, "AttrFix", vec![AttrId::Penetration as i32, delta]),
        ));
    }
    assert_eq!(modifiers.caster_penetration, 250);
    assert_eq!(modifiers.attack_attributes, [(AttrId::Penetration, 100)]);
    assert_eq!(
        modifiers.primary_attack_attributes(),
        [(AttrId::Penetration, 100), (AttrId::Penetration, 250)]
    );
}

#[test]
fn critical_penetration_follows_the_resolved_modifier_recipient() {
    crate::test_support::init_config();
    let passive = 3_170_012;
    let target_effect = 50_002;
    let effects =
        SkillEffectCatalog::from_roots(config::configs::get(), [passive, target_effect], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![passive],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    for (effect, action_crit_count, caster_penetration, target_penetration) in [
        (passive, 0, 0, None),
        (passive, 1, 200, None),
        (target_effect, 1, 0, Some(200)),
    ] {
        let mut modifiers = SkillModifiers::default();
        emit_passive_hit_attributes(
            &mut modifiers,
            10,
            312_451_115,
            &[effect],
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    hit_source_uid: 10,
                    hit_target_uid: -1,
                    action_crit_count,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
            PassiveHitScope::default(),
        );
        assert_eq!(modifiers.caster_penetration, caster_penetration);
        let attack_penetration = modifiers
            .attack_attributes
            .iter()
            .find_map(|&(attr, value)| (attr == AttrId::Penetration).then_some(value));
        assert_eq!(attack_penetration, target_penetration);
    }
}

#[test]
fn thunderous_applause_modifies_only_single_target_critical_attacks() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_game_db(config::configs::get());
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![430711],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let collect = |damage_target_count_kind, action_crit_count| {
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        emit_passive_attack_attributes(
            &mut modifiers,
            10,
            302524112,
            &[430711],
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    active_skill_is_attack: true,
                    damage_target_count_kind,
                    action_crit_count,
                    hit_source_uid: 10,
                    hit_target_uid: -1,
                    runtime_target_uid: -1,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
        );
        modifiers.attack_attributes
    };

    assert_eq!(collect(1, 1), vec![(AttrId::CriticalDmg, 160)]);
    assert!(collect(2, 1).is_empty());
    assert!(collect(1, 0).is_empty());
}

#[test]
fn outgoing_restraint_modifier_only_applies_to_the_weaker_afflatus() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_game_db(config::configs::get());
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                career: Some(1),
                current_hp: Some(100),
                passive_skill: vec![72008],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    career: Some(4),
                    current_hp: Some(100),
                    passive_skill: vec![72008],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    career: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    career: Some(1),
                    weak_careers: vec![1],
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let collect = |target_uid| {
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        emit_passive_attack_attributes(
            &mut modifiers,
            10,
            30630121,
            &[72008],
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    hit_source_uid: 10,
                    hit_target_uid: target_uid,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
        );
        modifiers.attack_attributes
    };

    assert_eq!(collect(-1), vec![(AttrId::Penetration, 300)]);
    assert!(collect(-2).is_empty());
    assert_eq!(collect(-3), vec![(AttrId::Penetration, 300)]);
    assert!(
        incoming_target_attack_modifiers(
            10,
            -1,
            30630121,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes
        .is_empty()
    );
}

#[test]
fn passive_attr_fix_uses_action_start_moxie_after_payment() {
    let mut effects = SkillEffectCatalog::default();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(10004, "AttrFix", vec![211, 24]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 58201,
        type_name: String::new(),
        kind: ParsedConditionKind::PerExPoint { threshold: 1 },
        raw_args: vec!["1".into()],
    }];
    effects.insert(ParsedSkillEffect {
        skill_id: 434415,
        slots: vec![slot],
    });
    let managers = BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ex_point: Some(0),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_passive_attack_attributes(
        &mut modifiers,
        10,
        31140131,
        &[434415],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &TargetPool::from_fight(&Fight {
                attacker: Some(FightTeam {
                    entitys: vec![FightEntityInfo {
                        uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            }),
            context: TargetContext {
                action_start_ex_point: Some(3),
                ..Default::default()
            },
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(
        modifiers
            .attack_attributes
            .iter()
            .filter(|(attr, _)| *attr == AttrId::UltimateMight)
            .map(|(_, delta)| delta)
            .sum::<i32>(),
        72
    );
}

#[test]
fn team_injury_rate_consumes_opening_count_for_the_entire_attack() {
    use crate::engine::{
        manager::injury::{InjuryCommand, InjuryRecord},
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };
    crate::test_support::init_config();
    let mut effects = SkillEffectCatalog::default();
    let source = TargetRequest {
        code: 103,
        raw: Vec::new(),
    };
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(10001, "SkillRateUp", vec![300]),
        source.clone(),
    );
    slot.condition_target = source;
    slot.conditions = vec![
        ParsedCondition {
            opcode: 507201,
            type_name: "UseSkillId".into(),
            kind: ParsedConditionKind::ActiveSkillId(vec![200]),
            raw_args: vec!["200".into()],
        },
        ParsedCondition {
            opcode: 578,
            type_name: "TeamInjuryCountRound".into(),
            kind: ParsedConditionKind::TeamInjuryCountRound { max_count: 20 },
            raw_args: vec!["20".into()],
        },
    ];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    effects.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![100],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let record = |injured_targets| {
        InjuryCommand::RecordAction(InjuryRecord {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(760, "ControlTeamInjuryCountRound"),
            },
            source_uid: 10,
            team_type: 1,
            injured_targets,
            counter_owner_uid: 10,
        })
    };
    managers.injury.execute(record(vec![10, 11, 12]));
    let pool = TargetPool::from_fight(&fight);
    let context = TargetContext {
        active_skill_id: 200,
        ..Default::default()
    };
    let action = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    };
    let mut modifiers = SkillModifiers::default();
    let mut determinism = RoundDeterminism::default();

    let Some(RuleOp::Command(BattleCommand::Injury(command))) = consume_team_injury_count(
        &mut modifiers,
        action,
        1,
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context,
        },
        &mut determinism,
    ) else {
        panic!("expected the action's injury counter to be consumed");
    };
    let consumed = managers.injury.execute(command);
    assert_eq!((consumed.before, consumed.after), (3, 0));
    let new_injury = managers.injury.execute(record(vec![10]));
    assert_eq!((new_injury.before, new_injury.after), (0, 1));

    emit_passive_attack_attributes(
        &mut modifiers,
        10,
        200,
        &[100],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context: TargetContext {
                team_injury_count_round: new_injury.after,
                ..context
            },
        },
        &mut determinism,
    );

    assert_eq!(modifiers.rates.len(), 3);
    assert!(modifiers.rates.iter().all(|rate| rate.target_uid == 0));
    assert_eq!(
        modifiers
            .rates
            .iter()
            .map(|rate| rate.amount.fixed_value().unwrap_or_default())
            .sum::<i32>(),
        900
    );
}

#[test]
fn source_modifier_with_target_999_uses_the_current_hit_target() {
    let mut effects = SkillEffectCatalog::default();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(10004, "AttrFix", vec![205, 60]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 19201,
        type_name: "HasBuffId".into(),
        kind: ParsedConditionKind::BuffId {
            mode: crate::engine::skill::condition::buff::BuffConditionMode::Present,
            buff_ids: vec![4150001],
        },
        raw_args: vec!["4150001".into()],
    }];
    slot.target_from_condition = true;
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    effects.insert(ParsedSkillEffect {
        skill_id: 432315,
        slots: vec![slot],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                passive_skill: vec![432315],
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(4150001),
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
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_passive_attack_attributes(
        &mut modifiers,
        10,
        200,
        &[432315],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context: TargetContext {
                hit_source_uid: 10,
                hit_target_uid: -1,
                runtime_target_uid: -1,
                ..Default::default()
            },
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(modifiers.attack_attributes, vec![(AttrId::DmgBonus, 60)]);
}

#[test]
fn source_modifier_with_target_999_reaches_a_widened_hit_target() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [31473162], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(200),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(31470002),
                        from_uid: Some(10),
                        duration: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_active_target_attack_attributes(
        &mut modifiers,
        10,
        31473162,
        31473162,
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context: TargetContext {
                hit_source_uid: 10,
                hit_target_uid: -2,
                runtime_target_uid: -2,
                ..Default::default()
            },
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(
        modifiers.attack_attributes,
        vec![(AttrId::CriticalRate, 200), (AttrId::CriticalDmg, 400)]
    );
}

#[test]
fn passive_status_thresholds_query_the_current_hit_target() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [103374116], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                passive_skill: vec![103374116],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_passive_attack_attributes(
        &mut modifiers,
        -1,
        103374111,
        &[103374116],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context: TargetContext {
                active_skill_source_uid: -1,
                active_skill_is_attack: true,
                hit_source_uid: -1,
                hit_target_uid: 10,
                runtime_target_uid: 10,
                ..Default::default()
            },
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(
        modifiers.primary_attack_attributes(),
        [(AttrId::Penetration, 200)]
    );
}

#[test]
fn source_modifier_with_target_999_counts_only_the_current_hit_target() {
    let mut effects = SkillEffectCatalog::default();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(10001, "SkillRateUp", vec![100]),
        TargetRequest {
            code: 202,
            raw: Vec::new(),
        },
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 61203,
        type_name: "PerBuffIdCount".into(),
        kind: ParsedConditionKind::BuffIdCount {
            buff_ids: vec![4150001],
            compare: crate::engine::skill::condition::ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        },
        raw_args: vec!["4150001".into()],
    }];
    slot.condition_target = slot.target.clone();
    slot.target_from_condition = true;
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    effects.insert(ParsedSkillEffect {
        skill_id: 432315,
        slots: vec![slot],
    });
    let burn = |uid, layer| BuffInfo {
        uid: Some(uid),
        buff_id: Some(4150001),
        from_uid: Some(10),
        layer: Some(layer),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                passive_skill: vec![432315],
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    buffs: vec![burn(1, 2)],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    buffs: vec![burn(2, 5)],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    for (target_uid, expected_count) in [(-1, 2), (-2, 5)] {
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        emit_passive_attack_attributes(
            &mut modifiers,
            10,
            200,
            &[432315],
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    hit_source_uid: 10,
                    hit_target_uid: target_uid,
                    runtime_target_uid: target_uid,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
        );

        assert_eq!(modifiers.rates.len(), expected_count);
        assert!(
            modifiers
                .rates
                .iter()
                .all(|rate| rate.target_uid == target_uid)
        );
    }
}

#[test]
fn liang_yue_poison_scaling_uses_the_compiled_target_group_count() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_game_db(config::configs::get());
    let poison = |uid, amount| BuffInfo {
        uid: Some(uid),
        buff_id: Some(30560101),
        from_uid: Some(10),
        count: Some(amount),
        layer: Some(amount),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    buffs: vec![poison(1, 2)],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    buffs: vec![poison(2, 1)],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_passive_attack_attributes(
        &mut modifiers,
        10,
        31100563,
        &[31100563],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context: TargetContext {
                active_skill_id: 31100563,
                active_skill_source_uid: 10,
                active_skill_is_attack: true,
                logic_target: 202,
                hit_source_uid: 10,
                hit_target_uid: -1,
                runtime_target_uid: -1,
                ..Default::default()
            },
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(
        modifiers.attack_attributes,
        vec![(AttrId::DmgBonus, 100); 3]
    );
}

#[test]
fn bullet_triggered_buff_is_not_applied_before_its_event() {
    crate::test_support::init_config();
    let mut effects = SkillEffectCatalog::default();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(10004, "AttrFix", vec![205, 100]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 649210,
        type_name: "TriggerBullet".into(),
        kind: ParsedConditionKind::BuffFeatureTriggered { act_id: 827 },
        raw_args: Vec::new(),
    }];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    effects.insert(ParsedSkillEffect {
        skill_id: 433711,
        slots: vec![slot],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![433711],
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(31020111),
                    from_uid: Some(10),
                    count: Some(5),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_passive_attack_attributes(
        &mut modifiers,
        10,
        31020141,
        &[433711],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &TargetPool::from_fight(&fight),
            context: TargetContext::default(),
        },
        &mut RoundDeterminism::default(),
    );

    assert!(modifiers.attack_attributes.is_empty());
}

#[test]
fn passive_attr_fix_can_gate_a_mass_extra_action() {
    crate::test_support::init_config();
    let mut effects = SkillEffectCatalog::default();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(10004, "AttrFix", vec![214, 280]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![
        ParsedCondition {
            opcode: 53201,
            type_name: String::new(),
            kind: ParsedConditionKind::DamageTargetCountKind(2),
            raw_args: vec!["2".into()],
        },
        ParsedCondition {
            opcode: 403201,
            type_name: String::new(),
            kind: ParsedConditionKind::ExtraAction {
                mode:
                    crate::engine::skill::condition::extra::ExtraActionConditionMode::ActiveAction,
                kinds: vec![1],
            },
            raw_args: vec!["1".into()],
        },
    ];
    effects.insert(ParsedSkillEffect {
        skill_id: 432315,
        slots: vec![slot],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_passive_attack_attributes(
        &mut modifiers,
        10,
        30630122,
        &[432315],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &TargetPool::from_fight(&fight),

            context: TargetContext {
                active_skill_is_attack: true,
                extra_skill_kind:
                    crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction.id(),
                damage_target_count_kind: 2,
                ..Default::default()
            },
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(
        modifiers.attack_attributes,
        vec![(AttrId::IncantationMight, 280)]
    );
}

#[test]
fn virtual_emitter_does_not_trigger_character_target_attack_modifiers() {
    let mut effects = SkillEffectCatalog::default();
    effects.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(10004, "AttrFix", vec![205, -300]),
            TargetRequest::self_only(),
        )],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                passive_skill: vec![100],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    assert!(
        incoming_target_attack_modifiers(
            crate::engine::manager::emitter::UID,
            -1,
            2240001,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes
        .is_empty()
    );
    assert!(
        incoming_target_attack_modifiers(
            10,
            -1,
            2240001,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes
        .is_empty(),
        "ordinary source modifiers must not become incoming target modifiers"
    );
}

#[test]
fn an_action_start_extra_action_gate_still_modifies_that_action() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [4130046], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let collect = |extra_skill_kind| {
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        emit_passive_attack_attributes(
            &mut modifiers,
            10,
            30630122,
            &[4130046],
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &TargetPool::from_fight(&fight),
                context: TargetContext {
                    extra_skill_kind,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
        );
        modifiers.attack_attributes
    };

    // "When triggering extra actions, the said action gains DMG Bonus +80%."
    assert_eq!(
        collect(crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction.id()),
        vec![(AttrId::DmgBonus, 800)]
    );
    assert!(collect(0).is_empty());
}

#[test]
fn incoming_target_count_modifier_matches_attack_kind_and_rejects_non_attr_fix() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let effects = SkillEffectCatalog::from_roots(db, [116400100, 2225, 109330232], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    passive_skill: vec![116400100],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    passive_skill: vec![2225],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let collect = |target_uid, damage_target_count_kind| {
        incoming_target_attack_modifiers(
            10,
            target_uid,
            31550131,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    active_skill_is_attack: true,
                    damage_target_count_kind,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes
    };

    assert_eq!(collect(-1, 2), vec![(AttrId::DmgBonus, -500)]);
    assert!(collect(-1, 1).is_empty());
    assert_eq!(collect(-2, 2), vec![(AttrId::DmgBonus, -250)]);
    assert_eq!(collect(-2, 1), vec![(AttrId::DmgBonus, 250)]);
    assert!(effects.issues(109330232).iter().any(|issue| {
        matches!(
            issue.reason,
            crate::engine::skill::effect::catalog::RuleIssueReason::UnsupportedConditionBehavior {
                condition,
                ..
            } if condition == crate::engine::skill::rule::DefinitionKey::new(53204, "HurtNumType")
        )
    }));
}

#[test]
fn active_target_attack_attributes_collect_source_opening_inherited_target_slots_only_on_active_skills()
 {
    crate::test_support::init_config();
    let effects =
        SkillEffectCatalog::from_roots(config::configs::get(), [119401126, 213003531, 1149004], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                passive_skill: vec![1149004],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let runtime = RateRuntime {
        effects: &effects,
        managers: &managers,
        pool: &pool,
        context: TargetContext {
            hit_source_uid: -1,
            hit_target_uid: 10,
            runtime_target_uid: 10,
            active_skill_is_attack: true,
            ..Default::default()
        },
    };

    // 119401126 (Sworn Vow): condition1=201 (SourceOpening), ct=103, behavior1=10004#213#500, bt=999
    let mut sworn_vow = SkillModifiers::default();
    emit_active_target_attack_attributes(
        &mut sworn_vow,
        -1,
        119401126,
        119401126,
        runtime,
        &mut RoundDeterminism::default(),
    );
    assert_eq!(sworn_vow.caster_penetration, 500);

    // 213003531: condition1=201 (SourceOpening), ct=103, behavior1=10004#201#1000, bt=999
    let mut crit_skill = SkillModifiers::default();
    emit_active_target_attack_attributes(
        &mut crit_skill,
        -1,
        213003531,
        213003531,
        runtime,
        &mut RoundDeterminism::default(),
    );
    assert_eq!(
        crit_skill.attack_attributes,
        vec![(AttrId::CriticalRate, 1000)]
    );

    // Passive 1149004 (condition1=201, behavior1=10004#211#200, bt=103) must stay excluded from
    // passive hit collection so it is not double-applied alongside SourceOpening/opening_might.
    let mut passive_mods = SkillModifiers::default();
    emit_passive_attack_attributes(
        &mut passive_mods,
        -1,
        119401126,
        &[1149004],
        runtime,
        &mut RoundDeterminism::default(),
    );
    assert!(passive_mods.attack_attributes.is_empty());
}

#[test]
fn condition_77201_applies_changeling_damage_bonus_against_poisoned_target() {
    crate::test_support::init_config();
    let catalog =
        SkillEffectCatalog::from_roots(crate::test_support::game_data(), [30560141, 30560161], []);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3056),
                passive_skill: vec![30560141],
                current_hp: Some(10_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(10_000),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(30560101),
                        duration: Some(2),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(10_000),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let runtime_for = |target_uid: i64| RateRuntime {
        effects: &catalog,
        managers: &managers,
        pool: &pool,
        context: TargetContext {
            hit_source_uid: 10,
            hit_target_uid: target_uid,
            runtime_target_uid: target_uid,
            active_skill_is_attack: true,
            ..Default::default()
        },
    };

    let mut poisoned = SkillModifiers::default();
    emit_passive_attack_attributes(
        &mut poisoned,
        10,
        30560161,
        &[30560141],
        runtime_for(-1),
        &mut RoundDeterminism::default(),
    );
    assert_eq!(poisoned.attack_attributes, vec![(AttrId::DmgBonus, 200)]);

    let mut clean = SkillModifiers::default();
    emit_passive_attack_attributes(
        &mut clean,
        10,
        30560161,
        &[30560141],
        runtime_for(-2),
        &mut RoundDeterminism::default(),
    );
    assert!(clean.attack_attributes.is_empty());
}

#[test]
fn in_magic_circle_id_542201_applies_attr_fix_only_when_matching_array_is_active() {
    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30841511], []);
    assert!(catalog.issues(30841511).is_empty());

    let fight_with_circle = |circle_id: Option<i32>| Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        magic_circle: circle_id.map(|id| sonettobuf::MagicCircleInfo {
            magic_circle_id: Some(id),
            round: Some(2),
            create_uid: Some(10),
            ..Default::default()
        }),
        ..Default::default()
    };

    let eval = |circle_id: Option<i32>| {
        let fight = fight_with_circle(circle_id);
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        active_modifiers(
            10,
            30841511,
            -1,
            RateRuntime {
                effects: &catalog,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    active_skill_id: 30841511,
                    active_skill_source_uid: 10,
                    active_skill_is_attack: true,
                    hit_source_uid: 10,
                    hit_target_uid: -1,
                    runtime_target_uid: -1,
                    magic_circle_id: circle_id.unwrap_or_default(),
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes
    };

    assert!(eval(None).is_empty());
    assert_eq!(
        eval(Some(100021)),
        vec![(AttrId::CriticalRate, 200), (AttrId::CriticalDmg, 200)]
    );
    assert_eq!(
        eval(Some(100031)),
        vec![(AttrId::CriticalRate, 400), (AttrId::CriticalDmg, 400)]
    );
}
