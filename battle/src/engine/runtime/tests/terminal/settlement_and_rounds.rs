use super::*;

mod preparation_and_cleanup;
mod round_progression;

pub(super) fn install_round_start_enemy_kill(
    runtime: &mut BattleRuntime,
    owner_uid: i64,
    skill_id: i32,
) {
    install_setup_enemy_kill(runtime, owner_uid, skill_id, 103, NoneMode::RoundStart);
}

pub(super) fn install_setup_enemy_kill(
    runtime: &mut BattleRuntime,
    owner_uid: i64,
    skill_id: i32,
    opcode: i32,
    timing: NoneMode,
) {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
        TargetRequest {
            code: 202,
            raw: Vec::new(),
        },
    );
    slot.conditions = vec![ParsedCondition {
        opcode,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(timing),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    runtime.catalog.insert(ParsedSkillEffect {
        skill_id,
        slots: vec![slot],
    });
    runtime.managers.battle_rule.extend_owned_skills([
        crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid,
            skill_id,
        },
    ]);
}

pub(super) fn install_be_attacked_enemy_kill(
    runtime: &mut BattleRuntime,
    owner_uid: i64,
    reaction_skill_id: i32,
    kill_skill_id: i32,
) {
    let mut reaction = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![kill_skill_id]),
        TargetRequest {
            code: 203,
            raw: Vec::new(),
        },
    );
    reaction.conditions = vec![ParsedCondition {
        opcode: 209,
        type_name: "None".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(209, "None", &[]).unwrap(),
        raw_args: Vec::new(),
    }];
    reaction.compiled_route = ConditionRoute::compile(&reaction.conditions, Default::default());

    runtime.catalog.insert(ParsedSkillEffect {
        skill_id: reaction_skill_id,
        slots: vec![reaction],
    });
    runtime.catalog.insert(ParsedSkillEffect {
        skill_id: kill_skill_id,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    runtime.managers.battle_rule.extend_owned_skills([
        crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid,
            skill_id: reaction_skill_id,
        },
    ]);
}

fn late_terminal_runtime(skill_id: i32) -> BattleRuntime {
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        position: Some(1),
        team_type: Some(team_type),
        current_hp: Some(100),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(Fight {
        battle_id: Some(0),
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.catalog = SkillEffectCatalog::default();
    install_round_start_enemy_kill(&mut runtime, 10, skill_id);
    runtime
}

pub(super) fn player_card(skill_id: i32) -> sonettobuf::CardInfo {
    sonettobuf::CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        temp_card: Some(false),
        energy: Some(0),
        ..Default::default()
    }
}

fn check_terminal_enemy_ai_queue(kill_at_round_end: bool) {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        position: Some(1),
        team_type: Some(team_type),
        current_hp: Some(100),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(Fight {
        version: Some(7),
        cur_round: Some(3),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let skill_id = 9_900_080;
    if kill_at_round_end {
        install_setup_enemy_kill(&mut runtime, 10, skill_id, 302, NoneMode::RoundEnd);
    } else {
        runtime.catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
                TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            )],
        });
    }
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![sonettobuf::CardInfo {
                    uid: Some(10),
                    skill_id: Some(skill_id),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 0,
            },
        ))
        .unwrap();
    let ai_card = sonettobuf::CardInfo {
        uid: Some(-1),
        skill_id: Some(100),
        target_uid: Some(10),
        ..Default::default()
    };
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                    key: crate::engine::skill::rule::DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![ai_card.clone()],
            },
        ))
        .unwrap();
    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest {
            opers: if kill_at_round_end {
                Vec::new()
            } else {
                vec![BeginRoundOper {
                    oper_type: Some(crate::engine::manager::card::CardOpType::PlayCard.id()),
                    param1: Some(1),
                    to_id: Some(-1),
                    ..Default::default()
                }]
            },
            ..Default::default()
        })
        .unwrap();

    assert_eq!(round.is_finish, Some(true));
    assert_eq!(runtime.managers.hp.current(-1), 0);
    assert_eq!(
        runtime.managers.card.ai_queue(),
        std::slice::from_ref(&ai_card)
    );
    assert_eq!(round.ai_use_cards, vec![ai_card]);
}

fn assert_deferred_round_end_defender_card_cleanup(entity_settlement_passive: bool) {
    crate::test_support::init_config();

    let entity = |uid, team_type, position, current_hp, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(current_hp),
        buffs,
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let attacker_buffs = if entity_settlement_passive {
        Vec::new()
    } else {
        vec![sonettobuf::BuffInfo {
            uid: Some(100),
            buff_id: Some(31280115),
            layer: Some(1),
            duration: Some(2),
            from_uid: Some(10),
            ..Default::default()
        }]
    };
    let mut runtime = runtime(Fight {
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 100, attacker_buffs)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, 1, 10, Vec::new()),
                entity(-2, 2, 2, 100, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let kill_slot = |conditions: Vec<ParsedCondition>| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(60015, "Kill"), Vec::new(), Vec::new()),
            TargetRequest {
                code: 210,
                raw: Vec::new(),
            },
        );
        slot.conditions = conditions;
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    let skill_id = if entity_settlement_passive {
        let skill_id = 9_900_082;
        runtime.catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![kill_slot(vec![ParsedCondition {
                opcode: 303,
                type_name: "None".to_owned(),
                kind: ParsedConditionKind::None(NoneMode::RoundEndEntitySettlement),
                raw_args: Vec::new(),
            }])],
        });
        runtime.managers.battle_rule.extend_owned_skills([
            crate::engine::fight::rules::OwnedBattleSkill {
                owner_uid: 10,
                skill_id,
            },
        ]);
        skill_id
    } else {
        let skill_id = 31280151;
        runtime.catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![kill_slot(Vec::new())],
        });
        skill_id
    };
    runtime.catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: Vec::new(),
                draw_pile: vec![sonettobuf::CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                }],
                deck_num: 1,
            },
        ))
        .unwrap();
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                    key: crate::engine::skill::rule::DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: [-1, -2]
                    .into_iter()
                    .map(|uid| sonettobuf::CardInfo {
                        uid: Some(uid),
                        skill_id: Some(100),
                        target_uid: Some(10),
                        ..Default::default()
                    })
                    .collect(),
            },
        ))
        .unwrap();

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest::default())
        .unwrap();

    fn collect_effects(step: &sonettobuf::FightStep, out: &mut Vec<(Option<i32>, Option<i64>)>) {
        for effect in &step.act_effect {
            out.push((effect.effect_type, effect.target_id));
            if let Some(nested) = effect.fight_step.as_ref() {
                collect_effects(nested, out);
            }
        }
    }

    fn step_has_effect(
        step: &sonettobuf::FightStep,
        kind: sonettobuf::effect_type_enum::EffectType,
        target_uid: i64,
    ) -> bool {
        step.act_effect.iter().any(|effect| {
            (effect.effect_type == Some(kind as i32) && effect.target_id == Some(target_uid))
                || effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|nested| step_has_effect(nested, kind, target_uid))
        })
    }

    fn find_skill_step(
        step: &sonettobuf::FightStep,
        skill_id: i32,
    ) -> Option<&sonettobuf::FightStep> {
        if step.act_type == Some(1) && step.act_id == Some(skill_id) {
            return Some(step);
        }
        step.act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find_map(|nested| find_skill_step(nested, skill_id))
    }

    let kill_step = round
        .fight_step
        .iter()
        .find_map(|step| find_skill_step(step, skill_id))
        .expect("round-end kill skill executes");
    assert!(step_has_effect(
        kill_step,
        sonettobuf::effect_type_enum::EffectType::Dead,
        -1
    ));
    assert!(!step_has_effect(
        kill_step,
        sonettobuf::effect_type_enum::EffectType::Removeentitycards,
        -1
    ));

    let mut effects = Vec::new();
    for step in &round.fight_step {
        collect_effects(step, &mut effects);
    }
    let deal = effects
        .iter()
        .position(|&(kind, _)| {
            kind == Some(sonettobuf::effect_type_enum::EffectType::Dealcard2 as i32)
        })
        .expect("round emits DEALCARD2 before EntityCardCleanup");
    let remove_cards = effects
        .iter()
        .position(|&(kind, target)| {
            kind == Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
                && target == Some(-1)
        })
        .expect("round emits deferred REMOVEENTITYCARDS for defeated defender");
    assert!(deal < remove_cards);
    assert_eq!(runtime.managers.hp.current(-1), 0);
    assert!(runtime.managers.hp.current(-2) > 0);
    assert!(!effects.iter().any(|&(kind, target)| {
        kind == Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
            && target == Some(-2)
    }));
}
