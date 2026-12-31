use super::*;

#[test]
fn stronger_afflatus_bonus_applies_to_each_eligible_hit() {
    crate::test_support::init_config();
    let passive_skill = 370002240;
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [passive_skill], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                career: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    career: Some(8),
                    weak_careers: vec![1],
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    career: Some(8),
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
    for (hit_target_uid, bonus) in [(-1, 60), (-2, 0)] {
        let mut modifiers = SkillModifiers::default();
        emit_passive_hit_attributes(
            &mut modifiers,
            10,
            30560123,
            &[passive_skill],
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    hit_source_uid: 10,
                    hit_target_uid,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
            PassiveHitScope::default(),
        );
        assert_eq!(modifiers.career_ratio_bonus, bonus);
    }
}

#[test]
fn magic_circle_attr_scope_one_is_owner_and_scope_two_is_team() {
    let mut effects = SkillEffectCatalog::default();
    effects.insert(ParsedSkillEffect {
        skill_id: 433311,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(60076, "MagicCircleAttr", vec![1, 301, 40, 2, 301, 40]),
            TargetRequest::self_only(),
        )],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    passive_skill: vec![433311],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .field
        .execute_command(crate::engine::manager::field::FieldCommand {
            origin: crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::Behavior,
                key: crate::engine::skill::rule::DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: 1,
            operation: crate::engine::manager::field::FieldOperation::DeployIfAbsent {
                definition: crate::engine::manager::field::FieldDefinition {
                    field_id: 1,
                    duration: 1,
                },
                create_uid: 10,
                initial_level: 1,
                thresholds: Vec::new(),
            },
        })
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let context = TargetContext::default();
    let mut owner_modifiers = crate::engine::skill::action::SkillModifiers::default();
    emit_passive_attack_attributes(
        &mut owner_modifiers,
        10,
        100,
        &[433311],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context,
        },
        &mut RoundDeterminism::default(),
    );
    let mut ally_modifiers = crate::engine::skill::action::SkillModifiers::default();
    emit_passive_attack_attributes(
        &mut ally_modifiers,
        11,
        100,
        &[],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context,
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(owner_modifiers.attack_attributes.len(), 2);
    assert_eq!(
        ally_modifiers.attack_attributes,
        vec![(AttrId::PoisonDmgBonus, 40)]
    );
}

#[test]
fn magic_circle_attr_includes_passives_linked_by_owner_buffs() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    buffs: vec![BuffInfo {
                        buff_id: Some(436325),
                        uid: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .field
        .execute_command(crate::engine::manager::field::FieldCommand {
            origin: crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::Behavior,
                key: crate::engine::skill::rule::DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: 1,
            operation: crate::engine::manager::field::FieldOperation::DeployIfAbsent {
                definition: crate::engine::manager::field::FieldDefinition {
                    field_id: 42004,
                    duration: 4,
                },
                create_uid: 10,
                initial_level: 1,
                thresholds: Vec::new(),
            },
        })
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_passive_attack_attributes(
        &mut modifiers,
        11,
        100,
        &[],
        RateRuntime {
            effects: crate::engine::skill::effect::catalog::global(),
            managers: &managers,
            pool: &pool,
            context: TargetContext::default(),
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(
        modifiers.attack_attributes,
        vec![(AttrId::IncantationMight, 120)]
    );
}

#[test]
fn excess_crit_conversion_is_returned_to_the_current_cast() {
    let mut effects = SkillEffectCatalog::default();
    effects.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(60228, "CritRateAlter2", vec![500]),
            TargetRequest::self_only(),
        )],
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
    let pool = TargetPool::from_fight(&fight);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_passive_attack_attributes(
        &mut modifiers,
        10,
        100,
        &[200],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context: TargetContext::default(),
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(modifiers.excess_crit_conversion_rate, 500);
}

#[test]
fn field_self_skills_use_the_registered_attack_modifier_pipeline() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .field
        .execute_command(crate::engine::manager::field::FieldCommand {
            origin: crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::Behavior,
                key: crate::engine::skill::rule::DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: 1,
            operation: crate::engine::manager::field::FieldOperation::DeployIfAbsent {
                definition: crate::engine::manager::field::FieldDefinition {
                    field_id: 100051,
                    duration: 1,
                },
                create_uid: 10,
                initial_level: 1,
                thresholds: Vec::new(),
            },
        })
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

    emit_passive_attack_attributes(
        &mut modifiers,
        11,
        1,
        &[],
        RateRuntime {
            effects: crate::engine::skill::effect::catalog::global(),
            managers: &managers,
            pool: &pool,
            context: TargetContext {
                blood_pool_max: 84,
                ..Default::default()
            },
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(modifiers.attack_attributes, vec![(AttrId::ExtraDmg, 300)]);
}

#[test]

fn excess_crit_conversion_is_a_supported_static_destination() {
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut target = TargetContext::default();

    for (opcode, type_name, rate) in [
        (40001, "CritRateAlter", 1000),
        (100023, "CritRateAlter2", 1000),
        (60228, "CritRateAlter2", 500),
    ] {
        let behavior = ParsedBehavior::from_spec(
            crate::engine::skill::behavior::classify::BehaviorSpec::new(opcode, type_name),
            vec![rate],
            Vec::new(),
        );
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();

        assert!(crate::engine::skill::behavior::has_destination(&behavior));
        assert!(matches!(
            crate::engine::skill::behavior::rule_ops(
                BehaviorOpContext {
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
            ),
            Some(ops) if ops.is_empty()
        ));
        assert_eq!(modifiers.critical_conversion_rate(), rate);
    }
}

#[test]
fn bullet_crit_conversion_counts_configured_buff_group_types() {
    crate::test_support::init_config();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(60086, "BulletCritRateAlter", vec![650, 100, 5]),
        TargetRequest::self_only(),
    );
    assert!(crate::engine::skill::behavior::has_destination(
        &slot.behavior
    ));
    slot.conditions = vec![
        ParsedCondition {
            opcode: 77203,
            type_name: "HasBuffGroup".into(),
            kind: ParsedConditionKind::BuffGroup(vec![5]),
            raw_args: vec!["5".into()],
        },
        ParsedCondition {
            opcode: 501203,
            type_name: "UseHurtSkill".into(),
            kind: ParsedConditionKind::UseHurtSkill,
            raw_args: Vec::new(),
        },
    ];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    assert!(slot.compiled_subscriptions().unwrap().is_empty());
    assert!(slot.subscriptions().is_empty());
    let no_group = crate::engine::skill::effect::catalog::global()
        .get(82200003)
        .unwrap();
    assert!(
        !no_group.slots[0]
            .compiled_subscriptions()
            .unwrap()
            .is_empty()
    );
    let mut ordinary_modifier = slot.clone();
    ordinary_modifier.behavior = ParsedBehavior::new(40001, "CritRateAlter", vec![400]);
    assert!(
        !ordinary_modifier
            .compiled_subscriptions()
            .unwrap()
            .is_empty()
    );
    let mut effects = SkillEffectCatalog::default();
    effects.insert(ParsedSkillEffect {
        skill_id: 31020162,
        slots: vec![slot],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![
                    BuffInfo {
                        buff_id: Some(31020112),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(31020113),
                        ..Default::default()
                    },
                ],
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
        100,
        &[31020162],
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context: TargetContext {
                active_skill_is_attack: true,
                ..Default::default()
            },
        },
        &mut RoundDeterminism::default(),
    );

    assert_eq!(modifiers.critical_conversion_rate(), 850);
    for (ultimate_rate, expected) in [(800, 850), (1000, 1000)] {
        let behavior = ParsedBehavior::new(40001, "CritRateAlter", vec![ultimate_rate]);
        let mut ultimate = crate::engine::skill::action::SkillModifiers::default();
        assert!(emit(&mut ultimate, 10, 10, None, 100, 0, &behavior));
        ultimate.merge(modifiers.clone());
        assert_eq!(ultimate.critical_conversion_rate(), expected);
    }
}

#[test]
fn condition_57203_gates_skill_rate_up_on_absent_buff() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let condition = crate::engine::skill::condition::parse_conditions(db, "57203#4002");
    assert_eq!(condition.len(), 1);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(10001, "SkillRateUp", vec![300]),
        TargetRequest::self_only(),
    );
    slot.condition_target = TargetRequest {
        code: 1,
        raw: Vec::new(),
    };
    slot.conditions = condition;
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile_for_behavior(
        &slot.conditions,
        &slot.behavior.spec,
    );
    assert!(slot.compiled_route.is_ok());

    let mut invalid_slot = slot.clone();
    invalid_slot.behavior = ParsedBehavior::new(10004, "AttrFix", vec![205, 200]);
    assert!(
        crate::engine::skill::rule::route::ConditionRoute::compile_for_behavior(
            &invalid_slot.conditions,
            &invalid_slot.behavior.spec,
        )
        .is_err()
    );

    let mut effects = SkillEffectCatalog::default();
    effects.insert(ParsedSkillEffect {
        skill_id: 30560162,
        slots: vec![slot],
    });
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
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
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(10_000),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(4002),
                        duration: Some(1),
                        from_uid: Some(10),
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
    for (target_uid, expected_rate) in [(-1, 300), (-2, 0)] {
        let modifiers = active_modifiers(
            10,
            30560162,
            target_uid,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    active_skill_is_attack: true,
                    ..Default::default()
                },
            },
            &RoundDeterminism::default(),
        );
        let total: i32 = modifiers
            .rates
            .iter()
            .map(|rate| rate.amount.fixed_value().unwrap_or_default())
            .sum();
        assert_eq!(total, expected_rate);
    }
}

#[test]
fn white_blankie_668203_scales_rate_by_poison_count_and_petrify_cap() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [30560162], []);
    let rate_for = |poison_count: usize, petrified: bool| {
        let mut buffs: Vec<BuffInfo> = (0..poison_count)
            .map(|index| BuffInfo {
                uid: Some(100 + index as i64),
                buff_id: Some(30560101),
                duration: Some(2),
                from_uid: Some(10),
                ..Default::default()
            })
            .collect();
        if petrified {
            buffs.push(BuffInfo {
                uid: Some(500),
                buff_id: Some(4002),
                duration: Some(1),
                from_uid: Some(10),
                ..Default::default()
            });
        }
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3056),
                    current_hp: Some(10_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(10_000),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let modifiers = active_modifiers(
            10,
            30560162,
            -1,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    active_skill_is_attack: true,
                    ..Default::default()
                },
            },
            &RoundDeterminism::default(),
        );
        modifiers
            .rates
            .iter()
            .map(|rate| rate.amount.fixed_value().unwrap_or_default())
            .sum::<i32>()
    };

    assert_eq!(rate_for(0, false), 0);
    assert_eq!(rate_for(1, false), 600);
    assert_eq!(rate_for(2, false), 900);
    assert_eq!(rate_for(3, false), 1200);
    assert_eq!(rate_for(4, false), 1500);
    assert_eq!(rate_for(5, false), 1800);
    assert_eq!(rate_for(1, true), 1200);
    assert_eq!(rate_for(3, true), 1800);
    assert_eq!(rate_for(5, true), 1800);
}
