use super::*;

#[test]
fn version_seven_card_cleanup_follows_deferred_round_start_settlement() {
    init_config();
    let entity = |uid, team_type, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(current_hp),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                passive_skill: vec![100],
                ..entity(10, 1, 100)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let summon = managers
        .execute_entity(crate::engine::manager::entity::EntityCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60008, "Summon"),
            },
            source_uid: -1,
            target_uid: -1,
            operation: crate::engine::manager::entity::EntityOperation::SummonCombatant {
                model_id: 30111002,
                position: 2,
            },
        })
        .unwrap();
    let summon_uid = summon.entity.uid.unwrap();
    assert!(pool.entity(summon_uid).is_none());
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: [-1, summon_uid]
                    .into_iter()
                    .map(|uid| CardInfo {
                        uid: Some(uid),
                        skill_id: Some(100),
                        ..Default::default()
                    })
                    .collect(),
            },
        ))
        .unwrap();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
        TargetRequest {
            code: 202,
            raw: Vec::new(),
        },
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    managers
        .catalog()
        .extend_skill_entities(&mut catalog, [&summon.entity]);
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });

    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        0,
    )
    .unwrap();
    let position = |phase| {
        round
            .frames
            .iter()
            .position(|frame| frame.owner == FrameOwner::RoundPhase(phase))
            .expect("round phase is present")
    };

    assert!(position(RoundPhase::RoundStartSettlement) < position(RoundPhase::EntityCardCleanup));
    assert!(position(RoundPhase::RoundStartSync) < position(RoundPhase::EntityCardCleanup));
    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(managers.hp.current(summon_uid), 0);

    let steps = crate::engine::packet::timeline::project_test(&round.frames).unwrap();
    assert!(steps.iter().any(|step| skill_contains_effect(
        step,
        100,
        sonettobuf::effect_type_enum::EffectType::Dead as i32,
        -1,
    )));
    assert!(!steps.iter().any(|step| skill_contains_effect(
        step,
        100,
        sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
        -1,
    )));
    let cleanup = steps
        .iter()
        .position(|step| {
            contains_effect(
                step,
                sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
                -1,
            )
        })
        .expect("dead defender cards are cleaned in a standalone step");
    assert!(contains_effect(
        &steps[cleanup],
        sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
        summon_uid,
    ));
    assert!(!managers.card.has_uncleaned_ai_cards(-1));
    assert!(!managers.card.has_uncleaned_ai_cards(summon_uid));
    let deck_count = steps
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Carddecknum as i32)
            })
        })
        .expect("deck count follows round-start cleanup");
    assert!(cleanup < deck_count);
}

#[test]
fn defender_round_start_death_cleans_its_cards_in_the_death_action() {
    init_config();
    let fight = Fight {
        version: Some(7),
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
                passive_skill: vec![101],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![CardInfo {
                    uid: Some(-1),
                    skill_id: Some(100),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
        TargetRequest {
            code: crate::engine::skill::target::request::SOURCE_TARGET_CODE,
            raw: Vec::new(),
        },
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 101,
        slots: vec![slot],
    });

    let round = run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        2,
        &[],
        None,
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 0);
    assert!(!managers.card.has_uncleaned_ai_cards(-1));
    let steps = crate::engine::packet::timeline::project_test(&round.frames).unwrap();
    assert!(steps.iter().any(|step| skill_contains_effect(
        step,
        101,
        sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
        -1,
    )));
}

#[test]
fn action_queue_stops_when_the_configured_win_target_dies() {
    init_config();
    let entity = |uid, model_id, hp| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(hp),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        battle_id: Some(301110),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 30111001, 1), entity(-4, 30111002, 1_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_entity(crate::engine::manager::entity::EntityCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(40006, "MonsterChange"),
            },
            source_uid: -1,
            target_uid: -1,
            operation: crate::engine::manager::entity::EntityOperation::Transform {
                model_id: 30111005,
                parameters: [1_000, 0],
            },
        })
        .unwrap();
    assert_eq!(managers.entity.team_type(-1), Some(2));
    assert_eq!(managers.entity.identity(-1).unwrap().team_type, Some(2));
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        managers
            .entity
            .passive_skills(-1)
            .into_iter()
            .flatten()
            .copied(),
        std::iter::empty(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 999,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(999, 1_000);

    run_ai_actions(
        &fight,
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [
            AiSkillChoice {
                source_uid: 10,
                skill_id: 999,
                target_uid: -1,
            },
            AiSkillChoice {
                source_uid: 10,
                skill_id: 999,
                target_uid: -4,
            },
        ],
        &[],
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(managers.hp.current(-4), 1_000);
}

#[test]
fn lethal_skill_cost_settles_before_damage_and_stops_later_behaviors() {
    init_config();
    let mut fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [119381126], []);
    for version in [FightVersion::V6, FightVersion::V7] {
        fight.version = Some(version.as_i32());
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);

        let result = run_ai_actions(
            &fight,
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [AiSkillChoice {
                source_uid: -1,
                skill_id: 119381126,
                target_uid: 10,
            }],
            &[],
        )
        .unwrap();

        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let skill = steps
            .iter()
            .find_map(|step| find_skill(step, 119381126))
            .unwrap();
        let death = skill
            .act_effect
            .iter()
            .position(|effect| {
                effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Dead as i32)
                    && effect.target_id == Some(-1)
            })
            .unwrap();
        let damage = skill
            .act_effect
            .iter()
            .position(|effect| {
                matches!(
                    effect.effect_type,
                    Some(kind)
                        if kind == sonettobuf::effect_type_enum::EffectType::Damage as i32
                            || kind == sonettobuf::effect_type_enum::EffectType::Crit as i32
                ) && effect.target_id == Some(10)
            })
            .unwrap();

        assert!(death < damage);
        assert!(!skill.act_effect.iter().any(|effect| {
            effect
                .buff
                .as_ref()
                .and_then(|buff| buff.buff_id)
                .is_some_and(|buff_id| matches!(buff_id, 4101 | 5112))
        }));
        assert_eq!(
            contains_effect(
                skill,
                sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
                -1,
            ),
            version == FightVersion::V7
        );
    }
}

#[test]
fn prior_source_death_does_not_suppress_after_damage_behaviors() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(0),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [119381126], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 119381126,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.phase = Some(crate::engine::skill::action::SkillPhase::AfterDamage);
    invocation.target = SkillTarget::Explicit(10);
    let mut execution = SkillExecution::new(TargetContext::default());
    execution.record_targets([10]);
    execution.record_attacks([10]);

    let emission = crate::engine::runtime::skill::emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &crate::engine::runtime::skill::SkillOpTrigger::Active,
    )
    .unwrap();

    assert!(emission.ops.iter().any(|emission| matches!(
        &emission.op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
            if matches!(grant.buff_id, 4101 | 5112)
    )));
}

#[test]
fn version_seven_round_start_loss_death_cleans_cards_after_settlement_and_before_sync() {
    init_config();
    let buff = |uid, buff_id| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(10),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3120),
                team_type: Some(1),
                current_hp: Some(30_000),
                position: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(30_000),
                    ..Default::default()
                }),
                buffs: vec![
                    buff(101, 6270501),
                    buff(102, 31200184),
                    buff(103, 31200124),
                    buff(104, 31250151),
                ],
                passive_skill: vec![70],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(30_000),
                position: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(30_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let battle_catalog = crate::catalog::BattleCatalog::new(config::configs::get());
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: 31200192,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    let mut sync_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    sync_slot.conditions = vec![ParsedCondition {
        opcode: 19104,
        type_name: "HasBuffId".to_owned(),
        kind: ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![31200124],
        },
        raw_args: vec!["31200124".to_owned()],
    }];
    sync_slot.compiled_route = ConditionRoute::compile(&sync_slot.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 70,
        slots: vec![sync_slot],
    });
    let mut managers = BattleManagers::seeded_with_catalog(
        battle_catalog,
        &fight,
        crate::engine::fight::versions::FightVersion::V7,
    )
    .unwrap();
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![CardInfo {
                    uid: Some(-1),
                    skill_id: Some(100),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(953, "BloodPoolTag"),
            },
            crate::engine::mechanic::bloodtithe::rule::key(1),
            crate::engine::manager::gauge::GaugeOperation::Enable { max: Some(100) },
        ))
        .unwrap();
    assert_eq!(
        managers.advance_rule_progress(
            10,
            102,
            DefinitionKey::new(1009, "BloodValueUseSkill"),
            6000,
            5000
        ),
        0
    );
    let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);

    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        0,
    )
    .unwrap();
    let position = |phase| {
        round
            .frames
            .iter()
            .position(|frame| frame.owner == FrameOwner::RoundPhase(phase))
            .expect("round phase is present")
    };

    assert_eq!(managers.hp.current(-1), 0);
    assert!(position(RoundPhase::RoundStartSettlement) < position(RoundPhase::EntityCardCleanup));
    assert!(position(RoundPhase::EntityCardCleanup) < position(RoundPhase::RoundStartSync));

    let steps = crate::engine::packet::timeline::project_test(&round.frames).unwrap();
    let settlement_step = steps
        .iter()
        .find(|step| {
            skill_contains_effect(
                step,
                31200192,
                sonettobuf::effect_type_enum::EffectType::Dead as i32,
                -1,
            )
        })
        .expect("loss-reaction kill step is present");
    assert!(
        !round
            .frames
            .iter()
            .any(|frame| frame.owner == FrameOwner::RoundPhase(RoundPhase::RoundStartLossReactions)),
        "AfterLossBatch reaction should be merged into RoundStartSettlement instead of a separate root phase"
    );
    assert!(
        settlement_step.act_effect.iter().any(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Buffactinfoupdate as i32)
        }),
        "AfterLossBatch reaction and RoundStartSettlement capacity heal should share the same root EFFECT 0 step"
    );
    assert!(!steps.iter().any(|step| skill_contains_effect(
        step,
        31200192,
        sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
        -1,
    )));
    assert!(steps.iter().any(|step| contains_effect(
        step,
        sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
        -1,
    )));
    assert!(!managers.card.has_uncleaned_ai_cards(-1));
}

#[test]
fn version_seven_round_start_settlement_loss_banks_threshold_cast_for_sync() {
    init_config();
    let buff = |uid, buff_id, layer| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(10),
        layer,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3120),
                team_type: Some(1),
                current_hp: Some(30_000),
                position: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(30_000),
                    ..Default::default()
                }),
                buffs: vec![
                    buff(101, 6270501, None),
                    buff(102, 31200184, None),
                    buff(103, 31200124, None),
                    buff(104, 31260121, Some(6)),
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(30_000),
                position: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(30_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let battle_catalog = crate::catalog::BattleCatalog::new(config::configs::get());
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: 31200192,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    let mut managers = BattleManagers::seeded_with_catalog(
        battle_catalog,
        &fight,
        crate::engine::fight::versions::FightVersion::V7,
    )
    .unwrap();
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![CardInfo {
                    uid: Some(-1),
                    skill_id: Some(100),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(953, "BloodPoolTag"),
            },
            crate::engine::mechanic::bloodtithe::rule::key(1),
            crate::engine::manager::gauge::GaugeOperation::Enable { max: Some(100) },
        ))
        .unwrap();
    assert_eq!(
        managers.advance_rule_progress(
            10,
            102,
            DefinitionKey::new(1009, "BloodValueUseSkill"),
            6000,
            5000
        ),
        0
    );
    let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);

    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        0,
    )
    .unwrap();
    let position = |phase| {
        round
            .frames
            .iter()
            .position(|frame| frame.owner == FrameOwner::RoundPhase(phase))
            .expect("round phase is present")
    };

    assert_eq!(managers.hp.current(-1), 0);
    assert!(position(RoundPhase::RoundStartSettlement) < position(RoundPhase::RoundStartSync));
    assert!(position(RoundPhase::RoundStartSync) < position(RoundPhase::EntityCardCleanup));

    let sync_frame = &round.frames[position(RoundPhase::RoundStartSync)];
    assert!(
        sync_frame.items.iter().any(|item| matches!(
            item,
            crate::engine::runtime::record::FrameItem::Child(child)
                if matches!(child.owner, FrameOwner::BuffAct { buff_id: 31200184, .. })
        )),
        "banked 1009 BloodValueUseSkill cast must project directly as BuffAct 31200184 inside RoundStartSync"
    );
    let steps = crate::engine::packet::timeline::project_test(&round.frames).unwrap();
    assert!(!steps.iter().any(|step| skill_contains_effect(
        step,
        31200192,
        sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
        -1,
    )));
    assert!(steps.iter().any(|step| contains_effect(
        step,
        sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
        -1,
    )));
    assert!(!managers.card.has_uncleaned_ai_cards(-1));
}

#[test]
fn entity_card_cleanup_emits_composition_ex_point_after_all_removals() {
    init_config();
    let entity = |uid, team_type, hp, skills: Vec<i32>| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(hp),
        ex_point: Some(0),
        ex_point_max: Some(5),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        skill_group1: skills,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100, vec![30010111, 30010112])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, 100, vec![109400109, 109400110]),
                entity(-2, 2, 0, Vec::new()),
                entity(-3, 2, 0, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestCleanupComposeOrder"),
    };
    let card = |uid, skill_id| sonettobuf::CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    managers
        .execute_card(CardCommand::DealAiHand(
            crate::engine::manager::card::CardDealAiHand {
                origin,
                cards: vec![
                    card(-1, 109400109),
                    card(-2, 109400109),
                    card(-1, 109400109),
                    card(-3, 109400109),
                ],
            },
        ))
        .unwrap();

    let cleanup = run_entity_card_cleanup(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [-2, -3],
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&cleanup.frames).unwrap();
    let mut sequence = Vec::new();
    for effect in &steps[0].act_effect {
        if effect.effect_type
            == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
        {
            sequence.push(format!("EX@{}", effect.target_id.unwrap_or_default()));
        } else if let Some(child) = effect.fight_step.as_ref() {
            for nested in &child.act_effect {
                if nested.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
                {
                    sequence.push(format!("REMOVE@{}", nested.target_id.unwrap_or_default()));
                }
            }
        }
    }
    assert_eq!(sequence, vec!["REMOVE@-2", "REMOVE@-3", "EX@-1"]);
}

#[test]
fn version_seven_round_start_pre_sync_card_cleanup_uses_roster_order() {
    init_config();
    let buff = |uid, buff_id| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(10),
        ..Default::default()
    };
    let defender = |uid, position, current_hp, max_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(current_hp),
        position: Some(position),
        attr: Some(HeroAttribute {
            hp: Some(max_hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3120),
                team_type: Some(1),
                current_hp: Some(30_000),
                position: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(30_000),
                    ..Default::default()
                }),
                buffs: vec![
                    buff(101, 6270501),
                    buff(102, 31200184),
                    buff(103, 31200124),
                    buff(104, 31250151),
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                defender(-1, 1, 300, 300),
                defender(-2, 2, 100, 100),
                defender(-3, 3, 500, 500),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let battle_catalog = crate::catalog::BattleCatalog::new(config::configs::get());
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    // Kill position 3 (-3) then position 1 (-1) so death order is [-3, -1] while roster order is [-1, -3].
    catalog.insert(ParsedSkillEffect {
        skill_id: 31200192,
        slots: vec![
            SkillEffectSlot::new(
                ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
                TargetRequest {
                    code: 224,
                    raw: Vec::new(),
                },
            ),
            SkillEffectSlot::new(
                ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
                TargetRequest {
                    code: 222,
                    raw: Vec::new(),
                },
            ),
        ],
    });
    let mut managers = BattleManagers::seeded_with_catalog(
        battle_catalog,
        &fight,
        crate::engine::fight::versions::FightVersion::V7,
    )
    .unwrap();
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![
                    CardInfo {
                        uid: Some(-1),
                        skill_id: Some(100),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(100),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-3),
                        skill_id: Some(100),
                        ..Default::default()
                    },
                ],
            },
        ))
        .unwrap();
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(953, "BloodPoolTag"),
            },
            crate::engine::mechanic::bloodtithe::rule::key(1),
            crate::engine::manager::gauge::GaugeOperation::Enable { max: Some(100) },
        ))
        .unwrap();
    assert_eq!(
        managers.advance_rule_progress(
            10,
            102,
            DefinitionKey::new(1009, "BloodValueUseSkill"),
            6000,
            5000
        ),
        0
    );
    let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);

    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        0,
    )
    .unwrap();
    assert_eq!(managers.hp.current(-1), 0);
    assert!(managers.hp.current(-2) > 0);
    assert_eq!(managers.hp.current(-3), 0);

    let steps = crate::engine::packet::timeline::project_test(&round.frames).unwrap();
    let mut dead_order = Vec::new();
    fn collect_dead(step: &sonettobuf::FightStep, out: &mut Vec<i64>) {
        for effect in &step.act_effect {
            if effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Dead as i32)
                && let Some(uid) = effect.target_id
            {
                out.push(uid);
            }
            if let Some(child) = effect.fight_step.as_ref() {
                collect_dead(child, out);
            }
        }
    }
    for step in &steps {
        collect_dead(step, &mut dead_order);
    }
    assert_eq!(dead_order, vec![-3, -1]);
    let cleanup_step = steps
        .iter()
        .find(|step| {
            contains_effect(
                step,
                sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
                -1,
            )
        })
        .expect("pre-sync cleanup step is present");
    let removed_order: Vec<i64> = cleanup_step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .flat_map(|child| child.act_effect.iter())
        .filter(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
        })
        .filter_map(|effect| effect.target_id)
        .collect();
    assert_eq!(removed_order, vec![-1, -3]);
}
