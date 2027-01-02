use super::*;

#[test]
fn forbid_queues_and_invalidates_support_cards_but_preserves_locked_cards() {
    init_config();
    assert!(buff_act::registry::has_destination(406, "Forbid", &[]));
    assert_eq!(
        buff_act::wire::find(406, "Forbid")
            .unwrap()
            .markers(buff_act::wire::WirePhase::Add),
        &[sonettobuf::effect_type_enum::EffectType::Forbid as i32]
    );
    assert!(buff_act::forbid::blocks(
        crate::engine::skill::effect::catalog::SkillEffectTag::Debuff as i32,
        false,
    ));
    assert!(buff_act::forbid::blocks(
        crate::engine::skill::effect::catalog::SkillEffectTag::Buff as i32,
        false,
    ));
    assert!(buff_act::forbid::blocks(
        crate::engine::skill::effect::catalog::SkillEffectTag::CounterSpell as i32,
        false,
    ));
    assert!(buff_act::forbid::blocks(
        crate::engine::skill::effect::catalog::SkillEffectTag::Heal as i32,
        false,
    ));
    assert!(!buff_act::forbid::blocks(
        crate::engine::skill::effect::catalog::SkillEffectTag::RealityDamage as i32,
        false,
    ));
    assert!(!buff_act::forbid::blocks(
        crate::engine::skill::effect::catalog::SkillEffectTag::Buff as i32,
        true,
    ));

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(4062),
                    from_uid: Some(-1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(200),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(200),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_effect_tag(
        100,
        crate::engine::skill::effect::catalog::SkillEffectTag::Debuff as i32,
    );
    catalog.insert_effect_tag(
        200,
        crate::engine::skill::effect::catalog::SkillEffectTag::RealityDamage as i32,
    );

    let mut locked = managers.clone();
    locked
        .execute_card(CardCommand::InsertSovereign(
            crate::engine::manager::card::CardInsertSovereign {
                origin: CARD_PLAY_ORIGIN,
                target_uid: 10,
                skill_id: 100,
                hero_id: 3147,
                max_position: 1,
                team_type: 1,
            },
        ))
        .unwrap();
    let before = locked.card.clone();
    assert!(matches!(
        run_player_commands(
            BattleAccess::new(
                &mut locked,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [RoundCommand::PlayCard {
                card_index: 0,
                target_uid: None,
                chosen_skill_id: None,
                recorded_skill: None,
            }],
            1,
            crate::engine::manager::emitter::UID,
        ),
        Err(DrainError::Command(
            crate::engine::runtime::executor::RuleExecutionError::Card(
                crate::engine::manager::card::CardCommandError::PlayForbidden
            )
        ))
    ));
    assert_eq!(locked.card, before);

    let result = run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [RoundCommand::PlayCard {
            card_index: 0,
            target_uid: None,
            chosen_skill_id: None,
            recorded_skill: None,
        }],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    assert_eq!(managers.card.hand().len(), 2);
    assert!(
        managers
            .card
            .hand()
            .iter()
            .all(|card| card.skill_id == Some(200))
    );
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(
        steps[0].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Usecards as i32)
    );
    assert!(steps.iter().any(|step| {
        step.from_id == Some(10)
            && step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32)
                    && effect.effect_num == Some(1)
                    && effect.config_effect == Some(0)
                    && effect.team_type == Some(1)
            })
    }));
    assert!(!steps.iter().any(|step| step.act_id == Some(100)));

    run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [RoundCommand::PlayCard {
            card_index: 0,
            target_uid: None,
            chosen_skill_id: None,
            recorded_skill: None,
        }],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    assert_eq!(managers.card.hand().len(), 1);
    assert_eq!(managers.card.hand()[0].skill_id, Some(200));
}

#[test]
fn disarm_blocks_basic_attack_incantations_through_card_legality() {
    init_config();
    assert!(buff_act::registry::has_destination(405, "Disarm", &[]));
    assert_eq!(
        buff_act::wire::find(405, "Disarm")
            .unwrap()
            .markers(buff_act::wire::WirePhase::Add),
        &[sonettobuf::effect_type_enum::EffectType::Disarm as i32]
    );

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(4051),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_effect_tag(
        100,
        crate::engine::skill::effect::catalog::SkillEffectTag::RealityDamage as i32,
    );
    catalog.insert_effect_tag(
        200,
        crate::engine::skill::effect::catalog::SkillEffectTag::Buff as i32,
    );

    assert!(card_skill_is_blocked(&managers, &catalog, 10, 100));
    assert!(!card_skill_is_blocked(&managers, &catalog, 10, 200));
}

#[test]
fn seal_blocks_only_ultimate_incantations() {
    init_config();
    assert_eq!(
        buff_act::registry::destination(None, 407, "Seal", &[], None),
        Some(buff_act::registry::BuffActDestination::StateConsumer)
    );

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(4071),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let catalog = crate::engine::skill::effect::catalog::global();

    assert!(card_skill_is_blocked(&managers, catalog, 10, 30480131));
    assert!(!card_skill_is_blocked(&managers, catalog, 10, 30480111));
}

#[test]
fn incapacitating_control_buffs_block_card_actions() {
    init_config();
    for (buff_id, kind) in [
        (4011, buff_act::registry::BuffActKind::Dizzy),
        (4020, buff_act::registry::BuffActKind::Petrified),
        (4040, buff_act::registry::BuffActKind::Frozen),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(buff_id),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::default();
        assert!(managers.buff.has_buff_act_kind(10, kind));
        assert!(card_skill_is_blocked(&managers, &catalog, 10, 1));
    }
}

#[test]
fn charm_disables_the_holder_including_rituals_and_special_cards() {
    use crate::engine::manager::buff::{BuffCommand, BuffRemove, BuffRemoveSelector};

    init_config();
    let catalog = crate::engine::skill::effect::catalog::global();
    for buff_id in [31000121, 31000122, 22300211, 22300212] {
        let mut managers = control_holder(buff_id);
        let skills = [30990111, 30990121, 30990131, 30990151];
        for skill in skills {
            assert!(
                card_skill_is_blocked(&managers, catalog, 10, skill),
                "charm {buff_id} skill {skill}"
            );
            assert!(!card_skill_is_blocked(&managers, catalog, 11, skill));
        }
        managers
            .execute_buff(BuffCommand::Remove(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: crate::engine::skill::behavior::registry::FORCE_DISPEL_KEY,
                },
                target_uid: 10,
                selector: BuffRemoveSelector::ExactId(buff_id),
            }))
            .unwrap();
        for skill in skills {
            assert!(!card_skill_is_blocked(&managers, catalog, 10, skill));
        }
    }
}

fn control_holder(buff_id: i32) -> BattleManagers {
    let unit = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        position: Some(position),
        current_hp: Some(1000),
        ..Default::default()
    };
    let mut holder = unit(10, 1);
    holder.buffs.push(BuffInfo {
        uid: Some(101),
        from_uid: Some(11),
        buff_id: Some(buff_id),
        duration: Some(1),
        layer: Some(1),
        ..Default::default()
    });
    BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![holder, unit(11, 2)],
            ..Default::default()
        }),
        ..Default::default()
    })
}

#[test]
fn channeling_blocks_regular_and_ultimate_card_actions() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(30830131),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let catalog = crate::engine::skill::effect::catalog::global();

    for skill_id in [30830121, 30830131] {
        assert!(card_skill_is_blocked(&managers, catalog, 10, skill_id));
    }
}

#[test]
fn contract_channeling_blocks_binder_and_bound_card_actions() {
    init_config();
    for (buff_id, kind) in [
        (
            31_000_141,
            buff_act::registry::BuffActKind::ContractCastChannel,
        ),
        (31_000_151, buff_act::registry::BuffActKind::NoneCastChannel),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(buff_id),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);

        assert!(managers.buff.has_buff_act_kind(10, kind));
        assert!(card_skill_is_blocked(
            &managers,
            &SkillEffectCatalog::default(),
            10,
            100,
        ));
    }
}

#[test]
fn unsupported_contract_channel_shapes_do_not_block_card_actions() {
    init_config();
    for (buff_id, raw, kind) in [
        (
            31_000_141,
            "836#1#-1#31000151#31000171",
            buff_act::registry::BuffActKind::ContractCastChannel,
        ),
        (
            31_000_151,
            "837#1",
            buff_act::registry::BuffActKind::NoneCastChannel,
        ),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(buff_id),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers.buff.replace_buff_features_for_test(10, raw);

        assert!(!managers.buff.has_buff_act_kind(10, kind));
        assert!(!card_skill_is_blocked(
            &managers,
            &SkillEffectCatalog::default(),
            10,
            100,
        ));
    }
}

#[test]
fn sleep_blocks_every_active_card_action() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(4031),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    assert!(card_skill_is_blocked(
        &BattleManagers::seeded(&fight),
        &SkillEffectCatalog::default(),
        10,
        100,
    ));
}

#[test]
fn control_blocked_player_cards_queue_in_usecards_and_emit_card_invalid() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point: Some(5),
                    ex_skill: Some(308801322),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(4072),
                        from_uid: Some(-1),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point_type: Some(1),
                    buffs: vec![BuffInfo {
                        uid: Some(2),
                        buff_id: Some(4031),
                        from_uid: Some(-1),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(12),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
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
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(308801322),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(11),
                    skill_id: Some(31200231),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(12),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [308801322, 31200231, 31260121], []);

    let result = run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(11),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    // Sealed ultimate (10) is NOT restored to hand and keeps its 5 Moxie;
    // sleeping card (11) is consumed without Moxie gain.
    assert!(managers.card.hand().is_empty());
    assert_eq!(managers.ex_point.get(10), 5);
    assert_eq!(managers.ex_point.get(11), 0);

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let use_cards = steps[0]
        .act_effect
        .iter()
        .find(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Usecards as i32)
        })
        .expect("all three submitted cards must be queued in USECARDS");
    let queued_skills: Vec<Option<i32>> = use_cards
        .card_info_list
        .iter()
        .map(|card| card.skill_id)
        .collect();
    assert_eq!(
        queued_skills,
        vec![Some(308801322), Some(31200231), Some(31260121)]
    );
    assert!(!steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32)
        })
    }));
    let invalids: Vec<(Option<i64>, Option<i32>, Option<i32>)> = steps
        .iter()
        .flat_map(|step| {
            step.act_effect.iter().filter_map(move |effect| {
                (effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32))
                .then_some((step.from_id, effect.effect_num, effect.config_effect))
            })
        })
        .collect();
    assert_eq!(
        invalids,
        vec![(Some(10), Some(1), Some(0)), (Some(11), Some(2), Some(0))]
    );
    let cast_step = steps
        .iter()
        .find(|step| step.act_id == Some(31260121))
        .expect("third card executes normally after earlier blocked cards");
    assert_eq!(cast_step.card_index, Some(3));
}

#[test]
fn cleansing_control_buff_before_execution_unblocks_later_queued_card() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(2),
                        buff_id: Some(4031),
                        from_uid: Some(-1),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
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
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(30010101),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(11),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30010101, 31260121], []);

    let result = run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(11),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    assert!(!managers.buff.has_active_buff_id(11, 4031));
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert!(!steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32)
        })
    }));
    let cast_step = steps
        .iter()
        .find(|step| step.act_id == Some(31260121))
        .expect("cleansed ally's queued card must execute normally");
    assert_eq!(cast_step.card_index, Some(2));
}

#[test]
fn forbidden_effects_preserve_dream_rituals_and_only_restrict_the_named_spell_categories() {
    init_config();
    let catalog = crate::engine::skill::effect::catalog::global();
    let holder_with_restriction = |buff_id| {
        let unit = |uid, position| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(1),
            position: Some(position),
            current_hp: Some(1000),
            ..Default::default()
        };
        let mut holder = unit(10, 1);
        holder.buffs.push(BuffInfo {
            uid: Some(101),
            from_uid: Some(11),
            buff_id: Some(buff_id),
            duration: Some(1),
            layer: Some(1),
            ..Default::default()
        });
        BattleManagers::seeded(&Fight {
            attacker: Some(FightTeam {
                entitys: vec![holder, unit(11, 2)],
                ..Default::default()
            }),
            ..Default::default()
        })
    };
    // A real mental attack and an ordinary buff share the same legality
    // path as an ultimate. Tag 11 occurs both with and without isBigSkill.
    assert_eq!(catalog.effect_tag(30610111), 2);
    assert_eq!(catalog.effect_tag(30990121), 4);
    assert_eq!(catalog.effect_tag(30990131), 4);
    assert!(!catalog.is_big_skill(30990121));
    assert!(catalog.is_big_skill(30990131));
    assert_eq!(catalog.effect_tag(800001), 11);
    assert_eq!(catalog.effect_tag(31470131), 11);
    assert!(!catalog.is_big_skill(800001));
    assert!(catalog.is_big_skill(31470131));
    assert_eq!(catalog.effect_tag(31446011), 14);
    for buff_id in [30990132, 30990134, 22300961, 22300962, 22300963, 102310033] {
        let managers = holder_with_restriction(buff_id);
        for id in [
            30610111, 30990111, 30990112, 30990113, 30990121, 30990122, 30990123,
        ] {
            assert!(
                card_skill_is_blocked(&managers, catalog, 10, id),
                "buff {buff_id}, skill {id}"
            );
            assert!(!card_skill_is_blocked(&managers, catalog, 11, id));
        }
        for id in [30990131, 30990132, 30990151, 800001, 31470131, 31446011] {
            assert!(
                !card_skill_is_blocked(&managers, catalog, 10, id),
                "buff {buff_id}, skill {id}"
            );
        }
        assert!(!managers.buff.blocks_card(10, 0, false));
    }
}
