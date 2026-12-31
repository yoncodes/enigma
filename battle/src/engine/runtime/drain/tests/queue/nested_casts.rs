use super::*;

#[test]
fn nested_cast_keeps_its_frame_target_without_reordering_damage() {
    crate::test_support::init_config();
    let entity = |uid, hp, attack| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1_000, 1_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-4, 100, 0), entity(-5, 300, 0), entity(-6, 200, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(60223, "DirectUseSkillNotExtra", vec![200]),
            TargetRequest {
                code: 233,
                raw: Vec::new(),
            },
        )],
    });
    catalog.insert_logic_target(100, 1);
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(60036, "ConsumeBuffChangeTargets", vec![1, 0, 2]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert_logic_target(200, 208);
    catalog.insert_damage_rate(200, 1_000);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-4);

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
    let parent = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(100))
        .unwrap();
    let child = parent
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .find(|step| step.act_id == Some(200))
        .unwrap();

    assert_eq!(child.to_id, Some(-4));
    assert_eq!(
        child
            .act_effect
            .iter()
            .filter(|effect| effect.hurt_info.is_some())
            .filter_map(|effect| effect.target_id)
            .collect::<Vec<_>>(),
        vec![-5, -4, -6]
    );
}

#[test]
fn target_expansion_consumes_its_cost_only_when_it_adds_a_target() {
    crate::test_support::init_config();
    let run = |enemy_count| {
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
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31470005),
                        from_uid: Some(10),
                        layer: Some(1),
                        ..Default::default()
                    }],
                    ..entity(10)
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: (1..=enemy_count)
                    .map(|index| entity(-i64::from(index)))
                    .collect(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::new(60036, "ConsumeBuffChangeTargets", vec![31470005, 1, 2]),
                TargetRequest {
                    code: 103,
                    raw: Vec::new(),
                },
            )],
        });
        catalog.insert_logic_target(100, 208);
        catalog.insert_damage_rate(100, 1_000);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);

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
        let step = crate::engine::packet::timeline::project_test(&result.frames)
            .unwrap()
            .into_iter()
            .find(|step| step.act_id == Some(100))
            .unwrap();
        let removed = step.act_effect.iter().position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                && effect
                    .buff
                    .as_ref()
                    .is_some_and(|buff| buff.buff_id == Some(31470005))
        });
        let first_damage = step
            .act_effect
            .iter()
            .position(|effect| effect.hurt_info.is_some());
        let hit_count = step
            .act_effect
            .iter()
            .filter(|effect| effect.hurt_info.is_some())
            .count();
        (
            managers.buff.buff_id_amount(10, 31470005),
            removed,
            first_damage,
            hit_count,
        )
    };

    assert_eq!(run(1), (1, None, Some(0), 1));
    let expanded = run(3);
    assert_eq!((expanded.0, expanded.3), (0, 3));
    assert!(expanded.1 < expanded.2);
}

#[test]
fn direct_action_cast_completes_before_its_parent_without_a_terminal_outcome() {
    crate::test_support::init_config();
    let run = |target_hp| {
        let entity = |uid, hp, attack| FightEntityInfo {
            uid: Some(uid),
            current_hp: Some(hp),
            attr: Some(HeroAttribute {
                hp: Some(hp),
                attack: Some(attack),
                ..Default::default()
            }),
            ..Default::default()
        };
        let fight = Fight {
            battle_id: Some(1),
            attacker: Some(FightTeam {
                entitys: vec![entity(10, 1_000, 100)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, target_hp, 0)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::new(60223, "DirectUseSkillNotExtra", vec![200]),
                TargetRequest {
                    code: 233,
                    raw: Vec::new(),
                },
            )],
        });
        catalog.insert(ParsedSkillEffect {
            skill_id: 200,
            slots: Vec::new(),
        });
        catalog.insert_logic_target(200, 202);
        catalog.insert_damage_rate(200, 1_000);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);

        run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext {
                    battle_id: 1,
                    ..Default::default()
                },
            ),
            [],
            None,
            invocation,
        )
        .unwrap()
        .events
        .into_iter()
        .filter_map(|event| match event {
            BattleEvent::AllyAction(action) => Some(action.skill_id),
            _ => None,
        })
        .collect::<Vec<_>>()
    };

    assert_eq!(run(100), vec![200, 100]);
    assert_eq!(run(101), vec![200, 100]);
}

#[test]
fn after_attack_direct_use_skill_not_extra_waits_for_parent_ally_action() {
    crate::test_support::init_config();
    let entity = |uid, hp, attack| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        battle_id: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1_000, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 10_000, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(60223, "DirectUseSkillNotExtra", vec![200, 0]),
        TargetRequest {
            code: 103,
            raw: Vec::new(),
        },
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 402,
        type_name: "None".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(402, "None", &[])
            .expect("registered condition"),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    slot.condition_target = TargetRequest {
        code: 103,
        raw: Vec::new(),
    };
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    catalog.insert_logic_target(100, 201);
    catalog.insert_damage_rate(100, 1_000);
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_logic_target(200, 202);
    catalog.insert_damage_rate(200, 1_000);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    let events = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                battle_id: 1,
                ..Default::default()
            },
        ),
        [],
        None,
        invocation,
    )
    .unwrap()
    .events
    .into_iter()
    .filter_map(|event| match event {
        BattleEvent::AllyAction(action) => Some(action.skill_id),
        _ => None,
    })
    .collect::<Vec<_>>();

    assert_eq!(events, vec![100, 200]);
}

#[test]
fn self_destructing_attack_finishes_its_damage_phase() {
    crate::test_support::init_config();
    let entity = |uid, hp, attack| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        battle_id: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 10_000, 0)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 100, 1_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(30006, "LostLife"),
                vec![0, AttrId::CurrentHp as i32, 1_000],
                Vec::new(),
            ),
            TargetRequest {
                code: crate::engine::skill::target::request::SOURCE_TARGET_CODE,
                raw: Vec::new(),
            },
        )],
    });
    catalog.insert_damage_rate(100, 1_000);
    catalog.insert_logic_target(100, 202);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                battle_id: 1,
                ..Default::default()
            },
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(managers.hp.current(10), 9_000);
    assert!(managers.terminal_outcome().is_some());
}

#[test]
fn each_gash_type_on_the_main_target_casts_sparta_kick_again() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            technic: Some(if uid > 0 { 1_000 } else { 0 }),
            ..Default::default()
        }),
        ..Default::default()
    };
    let sparta_kicks = |target_buffs: Vec<BuffInfo>| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![entity(10)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    buffs: target_buffs,
                    ..entity(-1)
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [312451115], []);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 312451115,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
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
        let kicks = result
            .events
            .iter()
            .enumerate()
            .filter_map(|(index, event)| {
                let crate::engine::event::payload::BattleEvent::Hit(hit) = event else {
                    return None;
                };
                (hit.skill_id == 312451011).then_some((index, hit.assassinate, hit.resolved_damage))
            })
            .collect::<Vec<_>>();
        // The recast follows the mass attack's completion and its ally-action reactions.
        let completed = result.events.iter().position(|event| {
            matches!(
                event,
                crate::engine::event::payload::BattleEvent::AllyAction(action)
                    if action.skill_id == 312451115
            )
        });
        assert!(
            kicks
                .iter()
                .all(|(kick, _, _)| completed.is_some_and(|completed| completed < *kick))
        );
        kicks
    };
    let kick_gash = BuffInfo {
        uid: Some(30),
        buff_id: Some(312451011),
        from_uid: Some(10),
        duration: Some(3),
        ..Default::default()
    };

    let arrow_gash = BuffInfo {
        uid: Some(31),
        buff_id: Some(312451021),
        ..kick_gash.clone()
    };

    assert!(sparta_kicks(Vec::new()).is_empty());
    let generated = sparta_kicks(vec![kick_gash.clone()]);
    assert_eq!(generated.len(), 1);
    assert!(generated[0].1);
    let preexisting = sparta_kicks(vec![
        kick_gash.clone(),
        BuffInfo {
            uid: Some(32),
            buff_id: Some(31240121),
            from_uid: Some(10),
            layer: Some(1),
            ..Default::default()
        },
    ]);
    assert_eq!(preexisting[0].2, generated[0].2);
    assert_eq!(sparta_kicks(vec![kick_gash, arrow_gash]).len(), 2);
}

#[test]
fn shell_necklace_cast_follows_the_attack_inside_its_own_step() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    passive_skill: vec![31090144, 434111],
                    buffs: vec![
                        BuffInfo {
                            uid: Some(20),
                            buff_id: Some(31090111),
                            from_uid: Some(10),
                            layer: Some(15),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(21),
                            buff_id: Some(31050145),
                            from_uid: Some(11),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(22),
                            buff_id: Some(109380006),
                            from_uid: Some(-1),
                            ..Default::default()
                        },
                    ],
                    ..entity(10)
                },
                // Flutterpage gains Gust after any ally takes an action.
                FightEntityInfo {
                    passive_skill: vec![31050141],
                    power_infos: vec![sonettobuf::PowerInfo {
                        power_id: Some(crate::engine::manager::eureka::EUREKA_RESOURCE_ID),
                        num: Some(2),
                        max: Some(5),
                    }],
                    ..entity(11)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                passive_skill: vec![109380003],
                ..entity(-1)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31090111, 31090144, 31050141, 434111, 109380003],
        [],
    );
    // Six deployments or retrievals so far; the attack's deployment is the seventh.
    crate::engine::mechanic::shell::execute(
        &mut managers,
        ShellCommand::AccumulateAndUseSkill {
            rule: ConfiguredRuleKey::new(31090144, 2, DefinitionKey::new(60135, "ShellUseSkill")),
            source_uid: 10,
            target_uid: -1,
            threshold: 7,
            delta: 6,
            skill_id: 31090114,
        },
    )
    .unwrap();
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31090111,
    }
    .into();
    invocation.target = SkillTarget::Explicit(11);
    invocation.mode = SkillExecutionMode::Active;
    invocation.card_index = 1;

    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_hidden_crits(31090114, 10, [true]);
    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    let attack = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(31090111))
        .expect("the attack projects a step");
    assert_eq!(attack.to_id, Some(11));
    assert!(managers.hp.current(-1) < 100_000);
    assert_eq!(managers.eureka.get(11, 1).current, 0);
    assert!(managers.buff.buff_id_amount(-1, 31090112) > 0);
    assert_eq!(managers.buff.buff_id_amount(11, 31090112), 0);
    let children = attack
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect::<Vec<_>>();
    let ally_reaction = children
        .iter()
        .position(|step| step.act_id == Some(31050141))
        .expect("the ally-action reaction reacts to the attack");
    let last_child = children.last().expect("the attack has reaction steps");
    assert!(ally_reaction < children.len() - 1);
    assert_eq!(last_child.act_id, Some(31090144));
    assert_eq!(last_child.to_id, Some(11));
    let attached = last_child
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .find(|step| step.act_id == Some(31090114) && step.to_id == Some(-1))
        .expect("the shell cast stays attached to its triggering action");
    let direct_hit = attached
        .act_effect
        .iter()
        .find(|effect| effect.hurt_info.is_some())
        .expect("the attached cast deals direct damage");
    assert_eq!(
        direct_hit.effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Crit as i32)
    );
    assert_eq!(direct_hit.effect_num, Some(1_614));
    assert!(
        attached
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .any(|step| step.act_id == Some(31050141)),
        "the attached cast still publishes its own ally action"
    );
    assert!(
        attached
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .any(|step| step.act_id == Some(31050145)),
        "the attached extra action activates Wave of Sheets"
    );
    assert!(
        attached
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .any(|step| step.act_id == Some(434111)),
        "the attached cast keeps its configured extra-skill kind"
    );
    assert!(
        attached
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .all(|step| step.act_id != Some(109380003)),
        "the attached cast is not a player-selected active attack"
    );
}

#[test]
fn shell_necklace_cast_follows_ezios_later_retrieval() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    passive_skill: vec![31090144],
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31090111),
                        from_uid: Some(10),
                        layer: Some(15),
                        ..Default::default()
                    }],
                    ..entity(10)
                },
                FightEntityInfo {
                    passive_skill: vec![31050141],
                    ..entity(11)
                },
                FightEntityInfo {
                    passive_skill: vec![312301701],
                    ..entity(12)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                buffs: vec![BuffInfo {
                    uid: Some(30),
                    buff_id: Some(229701),
                    from_uid: Some(12),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..entity(-1)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31090111, 31090144, 312301701, 31050141],
        [],
    );
    crate::engine::mechanic::shell::execute(
        &mut managers,
        ShellCommand::AccumulateAndUseSkill {
            rule: ConfiguredRuleKey::new(31090144, 2, DefinitionKey::new(60135, "ShellUseSkill")),
            source_uid: 10,
            target_uid: -1,
            threshold: 7,
            delta: 6,
            skill_id: 31090114,
        },
    )
    .unwrap();
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31090111,
    }
    .into();
    invocation.card_index = 3;
    invocation.target = SkillTarget::Explicit(11);
    invocation.mode = SkillExecutionMode::Active;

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

    let attack = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(31090111))
        .expect("the attack projects a step");
    let children = attack
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect::<Vec<_>>();
    assert!(children.iter().all(|step| step.act_id != Some(31090144)));
    let reuse_index = children
        .iter()
        .position(|step| step.act_id == Some(312301701))
        .expect("Ezio reacts to the marked target");
    let flutter_index = children
        .iter()
        .position(|step| step.act_id == Some(31050141))
        .expect("Flutterpage also reacts to the attack");
    assert!(flutter_index < reuse_index);
    let reuse = children[reuse_index];
    let follow_up = reuse
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .find(|step| step.act_id == Some(312301711))
        .expect("Ezio performs the follow-up action");
    let shell = follow_up
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .filter(|step| step.act_id == Some(31090144))
        .collect::<Vec<_>>();
    assert_eq!(shell.len(), 1);
    assert_eq!(shell[0].to_id, Some(11));
    assert_eq!(
        shell[0]
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .filter(|step| step.act_id == Some(31090114) && step.to_id == Some(-1))
            .count(),
        1
    );
}

#[test]
fn shell_necklace_cast_ignores_a_riposte_without_a_shell_receipt() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                passive_skill: vec![31090144],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31090111),
                    from_uid: Some(10),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..entity(10)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1),
                FightEntityInfo {
                    buffs: vec![BuffInfo {
                        uid: Some(30),
                        buff_id: Some(2292031),
                        from_uid: Some(-2),
                        duration: Some(3),
                        ..Default::default()
                    }],
                    ..entity(-2)
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31090111, 31090144, 312301621], []);
    crate::engine::mechanic::shell::execute(
        &mut managers,
        ShellCommand::AccumulateAndUseSkill {
            rule: ConfiguredRuleKey::new(31090144, 2, DefinitionKey::new(60135, "ShellUseSkill")),
            source_uid: 10,
            target_uid: -1,
            threshold: 7,
            delta: 6,
            skill_id: 31090114,
        },
    )
    .unwrap();
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31090111,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    invocation.mode = SkillExecutionMode::Active;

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

    let attack = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(31090111))
        .expect("the attack projects a step");
    let children = attack
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect::<Vec<_>>();
    let riposte = children
        .iter()
        .find(|step| step.act_id == Some(2292031))
        .expect("the attack causes the ally riposte");
    assert_eq!(
        children
            .iter()
            .filter(|step| step.act_id == Some(31090144))
            .count(),
        1
    );
    assert!(riposte.act_effect.iter().all(|effect| {
        effect.fight_step.as_ref().is_some_and(|step| {
            step.act_effect.iter().all(|effect| {
                effect
                    .fight_step
                    .as_ref()
                    .is_none_or(|step| step.act_id != Some(31090144))
            })
        }) || effect.fight_step.is_none()
    }));
}

pub(super) fn direct_use_passive(
    skill_id: i32,
    condition: i32,
    condition_target: i32,
    cast_skill_id: i32,
) -> ParsedSkillEffect {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(50008, "DirectUseSkill"),
            vec![cast_skill_id],
            Vec::new(),
        ),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: condition,
        type_name: "None".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(condition, "None", &[])
            .expect("registered condition"),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    slot.condition_target = TargetRequest {
        code: condition_target,
        raw: Vec::new(),
    };
    slot.limit = 1;
    ParsedSkillEffect {
        skill_id,
        slots: vec![slot],
    }
}

pub(super) fn attack_with_passives(
    attacker_passives: Vec<i32>,
    ally_passives: Vec<i32>,
    extra: Vec<ParsedSkillEffect>,
    extra_kind: Option<crate::engine::skill::condition::extra::ExtraSkillKind>,
) -> DrainResult {
    attack_with_passives_on(100_000, attacker_passives, ally_passives, extra, extra_kind)
}

pub(super) fn attack_with_passives_on(
    defender_hp: i32,
    attacker_passives: Vec<i32>,
    ally_passives: Vec<i32>,
    extra: Vec<ParsedSkillEffect>,
    extra_kind: Option<crate::engine::skill::condition::extra::ExtraSkillKind>,
) -> DrainResult {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    passive_skill: attacker_passives,
                    ..entity(10)
                },
                FightEntityInfo {
                    passive_skill: ally_passives,
                    ..entity(11)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                current_hp: Some(defender_hp),
                ..entity(-1)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31090111, 31050141], []);
    for effect in extra {
        catalog.insert(effect);
    }
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31090111,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    // A cast follow-up stays nested until dispatch settles it as an action.
    match extra_kind {
        Some(kind) => invocation.extra_skill_kind = Some(kind),
        None => invocation.mode = SkillExecutionMode::Active,
    }
    run_action(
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
    .unwrap()
}

fn assert_passive_cast_follows_the_attack(
    condition: i32,
    extra_kind: Option<crate::engine::skill::condition::extra::ExtraSkillKind>,
) {
    let result = attack_with_passives(
        vec![400],
        vec![31050141],
        vec![
            direct_use_passive(400, condition, 103, 401),
            ParsedSkillEffect {
                skill_id: 401,
                slots: Vec::new(),
            },
        ],
        extra_kind,
    );

    let attack = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(31090111))
        .expect("the attack projects a step");
    let children = attack
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect::<Vec<_>>();
    let ally_reaction = children
        .iter()
        .position(|step| step.act_id == Some(31050141))
        .expect("the ally-action reaction reacts to the attack");
    let passive = children.last().expect("the attack has reaction steps");
    let passive_children = passive
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .filter_map(|step| step.act_id)
        .collect::<Vec<_>>();
    assert!(ally_reaction < children.len() - 1);
    assert_eq!(passive.act_id, Some(400));
    assert_eq!(passive_children, vec![401]);
}

#[test]
fn a_passive_cast_during_an_action_follows_it_inside_one_passive_step() {
    assert_passive_cast_follows_the_attack(402, None);
}

#[test]
fn a_direct_cast_stays_with_its_action_when_an_ally_reaction_starts_an_action() {
    let result = attack_with_passives(
        vec![400],
        vec![500],
        vec![
            direct_use_passive(400, 402, 103, 401),
            ParsedSkillEffect {
                skill_id: 401,
                slots: Vec::new(),
            },
            direct_use_passive(500, 212, 101, 501),
            ParsedSkillEffect {
                skill_id: 501,
                slots: Vec::new(),
            },
        ],
        None,
    );

    let attack = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(31090111))
        .expect("the attack projects a step");
    let children = attack
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect::<Vec<_>>();

    assert!(children.iter().any(|step| step.act_id == Some(500)));
    let direct = children
        .iter()
        .find(|step| step.act_id == Some(400))
        .expect("the direct cast stays under its passive");
    assert!(direct.act_effect.iter().any(|effect| {
        effect
            .fight_step
            .as_ref()
            .is_some_and(|step| step.act_id == Some(401))
    }));
}

#[test]
fn a_passive_cast_as_a_cast_follow_up_attack_starts_follows_it() {
    assert_passive_cast_follows_the_attack(
        201,
        Some(crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp),
    );
}

#[test]
fn a_cast_from_a_completed_action_reaction_runs_at_once() {
    // Like Flutterpage's "after any ally takes an action" (212 on all allies).
    let result = attack_with_passives(
        Vec::new(),
        vec![300],
        vec![
            direct_use_passive(300, 212, 101, 301),
            ParsedSkillEffect {
                skill_id: 301,
                slots: Vec::new(),
            },
        ],
        None,
    );

    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::SkillAction(action) if action.skill_id == 301
    )));
}

#[test]
fn direct_use_skill_cast_names_its_destination_while_hitting_its_configured_target() {
    crate::test_support::init_config();
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-4, 1), entity(-5, 2), entity(-6, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(50008, "DirectUseSkill", vec![200]),
            TargetRequest {
                code: 233,
                raw: Vec::new(),
            },
        )],
    });
    catalog.insert_logic_target(100, 1);
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_logic_target(200, 222);
    catalog.insert_damage_rate(200, 1_000);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-5);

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
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let child = steps
        .iter()
        .flat_map(|step| {
            std::iter::once(step).chain(
                step.act_effect
                    .iter()
                    .filter_map(|effect| effect.fight_step.as_ref()),
            )
        })
        .find(|step| step.act_id == Some(200))
        .unwrap();

    assert_eq!(child.to_id, Some(-5));
    assert_eq!(
        child
            .act_effect
            .iter()
            .filter(|effect| effect.hurt_info.is_some())
            .filter_map(|effect| effect.target_id)
            .collect::<Vec<_>>(),
        vec![-4]
    );
}

#[test]
fn explicitly_self_targeted_reward_settles_when_no_enemies_remain() {
    use crate::engine::runtime::record::FrameItem;

    fn count_skill(frame: &SemanticFrame, skill_id: i32) -> usize {
        let direct =
            matches!(frame.owner, FrameOwner::Skill { skill_id: id, .. } if id == skill_id);
        usize::from(direct)
            + frame
                .items
                .iter()
                .filter_map(|item| match item {
                    FrameItem::Child(child) => Some(count_skill(child, skill_id)),
                    _ => None,
                })
                .sum::<usize>()
    }

    let passive = 435211;
    let reward = 435221;
    let lost_power_reward = 434725;
    let spend_reward = 434925;
    let offensive = 312451011;
    let halo = 312411442;
    let entity = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        battle_id: Some(120384100),
        cur_wave: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    passive_skill: vec![passive],
                    buffs: vec![BuffInfo {
                        buff_id: Some(halo),
                        uid: Some(20),
                        from_uid: Some(10),
                        layer: Some(1),
                        r#type: Some(1),
                        ..Default::default()
                    }],
                    ..entity(10, 100)
                },
                entity(11, 100),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let db = crate::test_support::game_data();
    let mut catalog = SkillEffectCatalog::from_fight(db, &fight);
    catalog.extend_roots(db, [offensive, lost_power_reward, spend_reward], []);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    assert!(catalog.is_attack(reward));
    assert!(catalog.is_attack(lost_power_reward));
    assert!(catalog.is_attack(spend_reward));
    assert!(managers.wave.has_next_wave());
    let context = TargetContext {
        battle_id: 120384100,
        current_round: 1,
        ..Default::default()
    };

    let cast_with_mode = |managers: &mut BattleManagers, skill_id, target_uid, mode| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        invocation.mode = mode;
        invocation.target = SkillTarget::Explicit(target_uid);
        run(
            managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            context,
            [RuleOp::Skill(invocation)],
        )
        .unwrap()
    };
    // Active/non-nested skills and nested offensive or enemy-targeted casts still skip.
    for (skill, target, mode) in [
        (offensive, -1, SkillExecutionMode::Active),
        (offensive, 10, SkillExecutionMode::Active),
        (offensive, 10, SkillExecutionMode::Nested),
        (reward, 10, SkillExecutionMode::Active),
        (lost_power_reward, -1, SkillExecutionMode::Nested),
    ] {
        assert!(
            cast_with_mode(&mut managers, skill, target, mode)
                .frames
                .is_empty()
        );
    }

    let settle = |managers: &mut BattleManagers, catalog: &SkillEffectCatalog| {
        let result = run_event(
            managers,
            &pool,
            catalog,
            &mut RoundDeterminism::default(),
            context,
            BattleEvent::AllyAction(ActionEvent {
                source_uid: 10,
                target_uid: -1,
                skill_id: offensive,
                is_attack: true,
                mode: SkillExecutionMode::Active,
                assassinate: true,
                damage_amount: 100,
                ..Default::default()
            }),
        )
        .unwrap();
        result
            .frames
            .iter()
            .map(|frame| count_skill(frame, reward))
            .sum::<usize>()
    };
    // Enemy-targeting effect slots remain skipped when no enemies remain.
    let mut enemy_slot_catalog = catalog.clone();
    let mut effect = enemy_slot_catalog.get(reward).unwrap().clone();
    effect.slots[0].target.code = 202;
    enemy_slot_catalog.insert(effect);
    assert_eq!(settle(&mut managers, &enemy_slot_catalog), 0);

    // Proven non-AssassinationReward nested zero-damage ally skills (434725, 434925) also settle
    // when zero enemies remain, targeting either self or another ally.
    for (skill, target) in [
        (lost_power_reward, 10),
        (lost_power_reward, 11),
        (spend_reward, 11),
    ] {
        let result = cast_with_mode(&mut managers, skill, target, SkillExecutionMode::Nested);
        assert_eq!(
            result
                .frames
                .iter()
                .map(|frame| count_skill(frame, skill))
                .sum::<usize>(),
            1,
            "expected nested non-enemy zero-damage skill {skill} targeting {target} to execute"
        );
    }

    assert_eq!(managers.buff.buff_id_amount(10, reward), 0);
    assert_eq!(managers.buff.buff_id_amount(11, reward), 0);
    assert_eq!(settle(&mut managers, &catalog), 1);
    assert_eq!(managers.buff.buff_id_amount(10, reward), 1);
    assert_eq!(managers.buff.buff_id_amount(11, reward), 1);

    assert!(managers.commit_terminal(crate::engine::round::outcome::BattleOutcome::Victory));
    assert_eq!(settle(&mut managers, &catalog), 0);
    assert!(
        cast_with_mode(&mut managers, spend_reward, 11, SkillExecutionMode::Nested)
            .frames
            .is_empty()
    );
    assert_eq!(managers.buff.buff_id_amount(10, reward), 1);
    assert_eq!(managers.buff.buff_id_amount(11, reward), 1);
}

#[test]
fn nested_active_recast_clears_triggered_buff_additions() {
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
    let fight = Fight {
        battle_id: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                passive_skill: vec![311101512],
                ..entity(10)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::from_roots(config::configs::get(), [311101512], []);
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![
            SkillEffectSlot::new(
                ParsedBehavior::new(1, "AddBuff", vec![31110141]),
                TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            ),
            SkillEffectSlot::new(
                ParsedBehavior::new(50008, "DirectUseSkill", vec![200]),
                TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            ),
        ],
    });
    catalog.insert_logic_target(100, 202);
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_logic_target(200, 202);
    catalog.insert_damage_rate(200, 1_000);

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                battle_id: 1,
                ..Default::default()
            },
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    // 311101512 (7042032#31110141 HaveTriggerBuff) fires once for parent cast 100,
    // which inflicted 31110141, and must NOT re-fire on chained 50008 recast 200.
    assert_eq!(managers.buff.buff_id_amount(10, 311101614), 2);
    assert_eq!(managers.ex_point.get(10), 1);
    let passive_steps = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .iter()
        .map(|step| count_steps_by_act_id(step, 311101512))
        .sum::<usize>();
    assert_eq!(passive_steps, 1);
}

#[test]
fn no_act_attack_skips_after_damage_and_bullet_hit_passives_but_consumes_attack_charge() {
    crate::test_support::init_config();
    let run = |mode: SkillExecutionMode| {
        let entity = |uid, team| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team),
            current_hp: Some(10_000),
            attr: Some(HeroAttribute {
                hp: Some(10_000),
                attack: Some(1_000),
                ..Default::default()
            }),
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            battle_id: Some(1),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        passive_skill: vec![7253803],
                        buffs: vec![
                            BuffInfo {
                                uid: Some(901),
                                buff_id: Some(91130038),
                                from_uid: Some(10),
                                count: Some(1),
                                ..Default::default()
                            },
                            BuffInfo {
                                uid: Some(902),
                                buff_id: Some(91130039),
                                from_uid: Some(10),
                                count: Some(1),
                                ..Default::default()
                            },
                        ],
                        ..entity(10, 1)
                    },
                    entity(11, 1),
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, 2)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog =
            SkillEffectCatalog::from_roots(config::configs::get(), [3180251, 7253803], []);
        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext {
                    battle_id: 1,
                    ..Default::default()
                },
            ),
            [],
            None,
            SkillInvocation {
                mode,
                target: SkillTarget::Explicit(-1),
                ..SkillRequest {
                    source_uid: 10,
                    skill_id: 3180251,
                }
                .into()
            },
        )
        .unwrap();
        let precision_steps: usize = crate::engine::packet::timeline::project_test(&result.frames)
            .unwrap()
            .iter()
            .map(|step| count_steps_by_act_id(step, 7253803))
            .sum();
        (
            precision_steps,
            managers.buff.buff_id_amount(10, 91130038),
            managers.buff.buff_id_amount(10, 91130039),
        )
    };

    // NoAct skips 7253803 (73208 AfterDamage) and 91130038 (827 Bullet HitPassives),
    // while still consuming 91130039 (113#...#1 after_damage op).
    assert_eq!(run(SkillExecutionMode::NoAct), (0, 1, 0));
    // Active contrasting control fires 7253803 and consumes both 91130038 and 91130039.
    assert_eq!(run(SkillExecutionMode::Active), (1, 0, 0));
}

fn count_steps_by_act_id(step: &sonettobuf::FightStep, act_id: i32) -> usize {
    let here = usize::from(step.act_id == Some(act_id));
    let nested: usize = step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .map(|child| count_steps_by_act_id(child, act_id))
        .sum();
    here + nested
}
