use super::*;

#[test]
fn received_specific_skill_uses_the_attackers_rank_on_the_passive_holder() {
    let db = crate::test_support::game_data();
    for (passive, attr, rate, all_ranks) in [
        (9270102, AttrId::CriticalRate, -1000, false),
        (6300142, AttrId::DmgBonus, -600, false),
        (9291002, AttrId::DmgBonus, -700, true),
        (390100116, AttrId::CriticalRate, -1000, false),
        (9280302, AttrId::DmgBonus, -300, true),
    ] {
        let effects =
            SkillEffectCatalog::from_roots(db, [passive, 30230111, 30230112, 30230131], []);
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(1000),
                    skill_group1: vec![30230111, 30230112],
                    ex_skill: Some(30230131),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(1000),
                    passive_skill: vec![passive],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        for (skill, rank, expected) in [
            (30230111, 1, true),
            (30230112, 2, all_ranks),
            (30230131, 0, false),
        ] {
            let context = TargetContext {
                active_skill_id: skill,
                active_skill_source_uid: 10,
                active_skill_is_attack: true,
                active_skill_rank: rank,
                ..Default::default()
            };
            let attributes = incoming_target_attack_modifiers(
                10,
                -1,
                skill,
                RateRuntime {
                    effects: &effects,
                    managers: &managers,
                    pool: &pool,
                    context,
                },
                &mut RoundDeterminism::with_seed(421),
            )
            .attack_attributes;
            assert_eq!(
                attributes.contains(&(attr, rate)),
                expected,
                "passive {passive} skill {skill} attributes {attributes:?}"
            );
            assert!(
                incoming_target_attack_modifiers(
                    -1,
                    10,
                    skill,
                    RateRuntime {
                        effects: &effects,
                        managers: &managers,
                        pool: &pool,
                        context
                    },
                    &mut RoundDeterminism::with_seed(421)
                )
                .attack_attributes
                .is_empty()
            );
        }
    }
}

#[test]
fn hit_recipient_attr_fix_only_applies_to_hits_it_receives() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [116385637], []);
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
                passive_skill: vec![116385637],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let attributes = |source, target| {
        incoming_target_attack_modifiers(
            source,
            target,
            200,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes
    };

    assert_eq!(attributes(10, -1), vec![(AttrId::DmgBonus, -300)]);
    assert!(attributes(-1, 10).is_empty());
}

#[test]
fn incoming_extra_action_modifier_requires_target_observation() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [109380003], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(109380006),
                    from_uid: Some(-1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                passive_skill: vec![109380003],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let modifiers_for = |kind: crate::engine::skill::condition::extra::ExtraSkillKind,
                         target_observed_extra_action| {
        incoming_target_attack_modifiers(
            10,
            -1,
            31050112,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    active_skill_id: 31050112,
                    active_skill_source_uid: 10,
                    active_skill_mode: crate::engine::skill::action::SkillExecutionMode::Nested,
                    target_observed_extra_action,
                    extra_skill_kind: kind.id(),
                    direct_skill_body: true,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes
    };
    let penalty = vec![(AttrId::CriticalRate, -500), (AttrId::CriticalDmg, -700)];
    assert_eq!(
        modifiers_for(
            crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction,
            true
        ),
        penalty
    );
    assert!(
        modifiers_for(
            crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction,
            false
        )
        .is_empty()
    );
    assert!(
        modifiers_for(
            crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp,
            false
        )
        .is_empty()
    );
    assert!(
        modifiers_for(
            crate::engine::skill::condition::extra::ExtraSkillKind::Riposte,
            false
        )
        .is_empty()
    );
    assert!(
        incoming_target_attack_modifiers(
            10,
            -1,
            31050112,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext {
                    active_skill_id: 31050112,
                    active_skill_source_uid: 10,
                    active_skill_mode: crate::engine::skill::action::SkillExecutionMode::Active,
                    direct_skill_body: true,
                    ..Default::default()
                },
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes
        .is_empty()
    );
}

#[test]
fn target_missing_hp_scales_only_the_incoming_damage_reduction_lane() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [342440140], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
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
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(500),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![342440140],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        incoming_target_attack_modifiers(
            10,
            -1,
            200,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes,
        vec![(AttrId::DmgBonus, -100); 5]
    );
}

#[test]
fn incoming_condition_target_queries_the_attacker() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_game_db(config::configs::get());
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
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
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                passive_skill: vec![2205],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        incoming_target_attack_modifiers(
            10,
            -1,
            200,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes,
        vec![(AttrId::DmgBonus, -150)]
    );
}

#[test]
fn incoming_modifiers_include_passives_linked_by_target_buffs() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_game_db(config::configs::get());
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
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                career: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(23300010),
                    from_uid: Some(-1),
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

    assert_eq!(managers.buff.passive_skill_links_for(-1).len(), 1);
    assert_eq!(
        incoming_target_attack_modifiers(
            10,
            -1,
            200,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes,
        vec![(AttrId::PlaymodeDmgIncrease, -300)]
    );
}

#[test]
fn linked_burn_attacker_modifier_uses_the_configured_psychube_value() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_game_db(config::configs::get());
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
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
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(2),
                    buff_id: Some(436125),
                    from_uid: Some(-1),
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

    assert_eq!(
        incoming_target_attack_modifiers(
            10,
            -1,
            200,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes,
        vec![(AttrId::DmgBonus, -40)]
    );
}

#[test]
fn linked_target_passive_selects_the_stronger_afflatus_modifier() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_game_db(config::configs::get());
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
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                career: Some(4),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(23300010),
                    from_uid: Some(-1),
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

    assert_eq!(
        incoming_target_attack_modifiers(
            10,
            -1,
            200,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        )
        .attack_attributes,
        vec![(AttrId::PlaymodeDmgIncrease, 300)]
    );
}

#[test]
fn forced_afflatus_advantage_disables_not_restrained_modifier() {
    crate::test_support::init_config();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(10004, "AttrFix", vec![205, -300]),
        TargetRequest::self_only(),
    );
    slot.conditions.push(ParsedCondition {
        opcode: 47204,
        type_name: String::new(),
        kind: ParsedConditionKind::HurtNotRestrained,
        raw_args: Vec::new(),
    });
    let mut effects = SkillEffectCatalog::default();
    effects.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                career: Some(2),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    buff_id: Some(30860101),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                career: Some(4),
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
            10,
            -1,
            200,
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
fn incoming_career_ratio_fix_is_preserved_as_a_typed_modifier() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_game_db(config::configs::get());
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                career: Some(6),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                career: Some(5),
                current_hp: Some(100),
                passive_skill: vec![23390182],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    let modifiers = incoming_target_attack_modifiers(
        10,
        -1,
        31130114,
        RateRuntime {
            effects: &effects,
            managers: &managers,
            pool: &pool,
            context: TargetContext::default(),
        },
        &mut RoundDeterminism::default(),
    );

    assert!(modifiers.attack_attributes.is_empty());
    assert_eq!(modifiers.career_ratio_bonus, 300);
}

#[test]
fn virtual_emitter_triggers_incoming_hurt_not_restraint_modifiers() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [109320108], []);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(crate::engine::manager::emitter::UID),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                career: Some(2),
                current_hp: Some(100),
                passive_skill: vec![109320108],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    let modifiers = incoming_target_attack_modifiers(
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
    );

    assert_eq!(
        modifiers.attack_attributes,
        vec![(AttrId::CriticalDmg, -1000)]
    );
}

#[test]
fn incoming_event_source_attr_fix_reports_attacker_attributes_unlike_self_target() {
    crate::test_support::init_config();
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), [30390154, 2205], []);
    for (passive_skill, expected_attacker_attrs) in [
        (30390154, vec![(AttrId::DmgBonus, -150)]),
        (2205, Vec::new()),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(300704),
                        uid: Some(1001),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    passive_skill: vec![passive_skill],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let incoming = super::super::collect_incoming_target_attack_modifiers(
            -2,
            10,
            40110321,
            RateRuntime {
                effects: &effects,
                managers: &managers,
                pool: &pool,
                context: TargetContext::default(),
            },
            &mut RoundDeterminism::default(),
        );
        assert_eq!(
            incoming.modifiers.attack_attributes,
            vec![(AttrId::DmgBonus, -150)],
            "passive={passive_skill}"
        );
        assert_eq!(
            incoming.attacker_attributes, expected_attacker_attrs,
            "passive={passive_skill}"
        );
    }
}
