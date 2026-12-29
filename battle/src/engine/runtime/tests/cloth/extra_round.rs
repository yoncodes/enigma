use super::*;

#[test]
fn owned_charge_starts_the_captured_extra_round_flow() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3146),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(10),
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(1008),
                    buff_id: Some(31460143),
                    from_uid: Some(10),
                    act_info: vec![sonettobuf::BuffActInfo {
                        act_id: Some(1139),
                        param: vec![102_000],
                        str_param: Some(String::new()),
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-100),
                model_id: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(crate::engine::manager::eureka::PowerType::AssistBoss.id()),
                    num: Some(5),
                    max: Some(5),
                }],
                ..Default::default()
            }),
            assist_boss_info: Some(sonettobuf::AssistBossInfo {
                skills: vec![sonettobuf::AssistBossSkillInfo {
                    skill_id: Some(104335001),
                    need_power: Some(5),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                model_id: Some(109390001),
                skill_group1: vec![109390002],
                current_hp: Some(100_000),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(1000),
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(31460121),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 59,
            },
        ))
        .unwrap();
    let enemy_card = CardInfo {
        uid: Some(-1),
        skill_id: Some(109390002),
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
                cards: vec![enemy_card.clone()],
            },
        ))
        .unwrap();

    let mut normal = runtime.clone();
    normal
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                    key: crate::engine::skill::rule::DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: Vec::new(),
            },
        ))
        .unwrap();
    let normal = normal.advance_round(BeginRoundRequest::default()).unwrap();
    let normal_change_round = normal
        .fight_step
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Changeround as i32)
            })
        })
        .unwrap();
    assert!(normal_change_round.act_effect.iter().all(|effect| {
        effect.effect_type
            != Some(sonettobuf::effect_type_enum::EffectType::Fightparamchange as i32)
    }));

    let round = runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(0),
            from_id: Some(10),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ExtraRound as i32),
        })
        .unwrap()
        .round
        .unwrap();

    let info = runtime
        .managers
        .buff
        .snapshot(10, 1008)
        .unwrap()
        .act_info
        .into_iter()
        .find(|info| info.act_id == Some(1139))
        .unwrap();
    assert_eq!(info.param, [2_000]);
    assert_eq!(round.fight_step.len(), 2);
    assert_eq!(round.fight_step[0].from_id, Some(10));
    assert_eq!(round.fight_step[0].to_id, Some(0));
    assert_eq!(
        round.fight_step[0]
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap_or_default())
            .collect::<Vec<_>>(),
        [
            sonettobuf::effect_type_enum::EffectType::Buffactinfoupdate as i32,
            sonettobuf::effect_type_enum::EffectType::Fightparamchange as i32,
        ]
    );
    assert!(round.fight_step[0].act_effect.iter().any(|effect| {
        effect.effect_type
            == Some(sonettobuf::effect_type_enum::EffectType::Buffactinfoupdate as i32)
            && effect.team_type == Some(0)
            && effect
                .buff_act_info
                .as_ref()
                .is_some_and(|info| info.act_id == Some(1139) && info.param == [2_000])
    }));
    assert!(round.fight_step[0].act_effect.iter().any(|effect| {
        effect.effect_type
            == Some(sonettobuf::effect_type_enum::EffectType::Fightparamchange as i32)
            && effect.reserve_str.as_deref() == Some("18#1")
    }));
    assert_eq!(
        round.fight_step[1]
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap_or_default())
            .collect::<Vec<_>>(),
        [
            sonettobuf::effect_type_enum::EffectType::Cardspush as i32,
            sonettobuf::effect_type_enum::EffectType::Carddecknum as i32,
        ]
    );
    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                skill_id: Some(0),
                from_id: Some(10),
                to_id: Some(0),
                r#type: Some(ClothSkillType::ExtraRound as i32),
            })
            .is_none()
    );
    let mut finisher = runtime.clone();
    finisher
        .managers
        .execute_hp(crate::engine::manager::hp::HpCommand::SetCurrent(
            crate::engine::manager::hp::CurrentHpSet {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                    key: crate::engine::skill::rule::DefinitionKey::new(0, "TestFinisher"),
                },
                source_uid: 10,
                target_uid: -1,
                value: 1,
                config_effect: 0,
                effect_type: 1,
            },
        ))
        .unwrap();
    let finished = finisher
        .advance_round(BeginRoundRequest::default())
        .unwrap();
    assert_eq!(finished.is_finish, Some(true));
    assert_eq!(finisher.meets_advanced_condition(5, 1), Some(true));

    let active_round = runtime.current_round();
    assert_eq!(round.ai_use_cards, vec![enemy_card.clone()]);
    runtime.seed_next_ai_cards(vec![enemy_card]);
    let before = runtime.managers.hp.current(-1);
    use crate::engine::manager::card::CardOpType;
    let extra = runtime
        .advance_round(BeginRoundRequest {
            opers: vec![
                BeginRoundOper {
                    oper_type: Some(CardOpType::AssistBoss.id()),
                    param1: Some(104335001),
                    to_id: Some(-100),
                    ..Default::default()
                },
                BeginRoundOper {
                    oper_type: Some(CardOpType::PlayCard.id()),
                    param1: Some(1),
                    to_id: Some(10),
                    ..Default::default()
                },
            ],
            ..Default::default()
        })
        .unwrap();
    assert_eq!(extra.cur_round, Some(active_round));
    let extra_use_card = &extra.fight_step[1];
    assert_eq!(extra_use_card.act_id, Some(0));
    let inner_effect = extra_use_card.act_effect[0].fight_step.as_ref().unwrap();
    assert_eq!(inner_effect.from_id, Some(10));
    assert_eq!(inner_effect.to_id, Some(10));
    assert_eq!(inner_effect.act_id, Some(31460143));
    assert_eq!(
        inner_effect.act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Addusecard as i32)
    );
    assert_eq!(inner_effect.act_effect[0].effect_num, Some(3));
    assert_eq!(inner_effect.act_effect[0].team_type, Some(1));
    assert_eq!(
        inner_effect.act_effect[0]
            .card_info
            .as_ref()
            .and_then(|card| card.skill_id),
        Some(31460183)
    );
    let change_round_step = extra
        .fight_step
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Changeround as i32)
            })
        })
        .unwrap();
    assert_eq!(
        change_round_step
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap_or_default())
            .collect::<Vec<_>>(),
        [
            sonettobuf::effect_type_enum::EffectType::Changeround as i32,
            sonettobuf::effect_type_enum::EffectType::Fightparamchange as i32,
        ]
    );
    assert_eq!(
        change_round_step.act_effect[1].reserve_str.as_deref(),
        Some("18#1")
    );
    let feast = extra
        .fight_step
        .iter()
        .filter(|step| step.act_id == Some(31460183))
        .collect::<Vec<_>>();
    let [cast] = feast.as_slice() else {
        panic!("the paid extra round casts its configured skill once");
    };
    assert_eq!(cast.from_id, Some(10));
    assert_eq!(cast.to_id, Some(-1));
    assert_eq!(cast.card_index, Some(3));
    let action_order = extra
        .fight_step
        .iter()
        .filter_map(|step| step.act_id)
        .filter(|skill| [104335001, 31460121, 31460183].contains(skill))
        .collect::<Vec<_>>();
    assert_eq!(action_order, [104335001, 31460121, 31460183]);
    assert!(runtime.managers.hp.current(-1) < before);
    assert_eq!(runtime.managers.hp.current(10), 100);
    let next = runtime.advance_round(BeginRoundRequest::default()).unwrap();
    assert!(
        next.fight_step
            .iter()
            .all(|step| step.act_id != Some(31460183))
    );
    assert!(
        next.fight_step
            .iter()
            .any(|step| { step.from_id == Some(-1) && step.act_id == Some(109390002) })
    );
    assert!(next.fight_step.iter().all(|step| {
        step.act_effect
            .iter()
            .all(|effect| effect.reserve_str.as_deref() != Some("18#1"))
    }));
}

#[test]
fn returning_to_standard_round_after_extra_round_clears_flag_once() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3146),
                current_hp: Some(100_000),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(10),
                    hp: Some(100_000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(1008),
                    buff_id: Some(31460143),
                    from_uid: Some(10),
                    act_info: vec![sonettobuf::BuffActInfo {
                        act_id: Some(1139),
                        param: vec![102_000],
                        str_param: Some(String::new()),
                    }],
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
                model_id: Some(109390001),
                skill_group1: vec![109390002],
                current_hp: Some(100_000),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(10),
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(0),
            from_id: Some(10),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ExtraRound as i32),
        })
        .unwrap();

    // Extra round emits CHANGEROUND + 18#1 (flag: 1 -> 2).
    let extra = runtime.advance_round(BeginRoundRequest::default()).unwrap();
    let extra_change_round = extra
        .fight_step
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Changeround as i32)
            })
        })
        .unwrap();
    assert_eq!(
        extra_change_round
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap_or_default())
            .collect::<Vec<_>>(),
        [
            sonettobuf::effect_type_enum::EffectType::Changeround as i32,
            sonettobuf::effect_type_enum::EffectType::Fightparamchange as i32,
        ]
    );
    assert_eq!(
        extra_change_round.act_effect[1].reserve_str.as_deref(),
        Some("18#1")
    );

    // Returning to a standard round emits CHANGEROUND + 18#-2 (flag: 2 -> 0).
    let standard = runtime.advance_round(BeginRoundRequest::default()).unwrap();
    let standard_change_round = standard
        .fight_step
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Changeround as i32)
            })
        })
        .unwrap();
    assert_eq!(
        standard_change_round
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap_or_default())
            .collect::<Vec<_>>(),
        [
            sonettobuf::effect_type_enum::EffectType::Changeround as i32,
            sonettobuf::effect_type_enum::EffectType::Fightparamchange as i32,
        ]
    );
    assert_eq!(
        standard_change_round.act_effect[1].reserve_str.as_deref(),
        Some("18#-2")
    );

    // Subsequent standard round has no extra-round flag change.
    let next_standard = runtime.advance_round(BeginRoundRequest::default()).unwrap();
    let next_change_round = next_standard
        .fight_step
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Changeround as i32)
            })
        })
        .unwrap();
    assert!(next_change_round.act_effect.iter().all(|effect| {
        effect.effect_type
            != Some(sonettobuf::effect_type_enum::EffectType::Fightparamchange as i32)
    }));
}

#[test]
fn extra_round_linked_skill_runs_in_extra_round_mode() {
    crate::test_support::init_config();
    fn has_act(steps: &[sonettobuf::FightStep], act_id: i32) -> bool {
        steps.iter().any(|step| {
            step.act_id == Some(act_id)
                || step.act_effect.iter().any(|effect| {
                    effect.config_effect == Some(act_id)
                        || effect
                            .fight_step
                            .as_ref()
                            .is_some_and(|nested| has_act(std::slice::from_ref(nested), act_id))
                })
        })
    }
    fn has_buff(steps: &[sonettobuf::FightStep], buff_id: i32) -> bool {
        steps.iter().any(|step| {
            step.act_effect.iter().any(|effect| {
                effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(buff_id)
                    || effect
                        .fight_step
                        .as_ref()
                        .is_some_and(|nested| has_buff(std::slice::from_ref(nested), buff_id))
            })
        })
    }

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    model_id: Some(3146),
                    current_hp: Some(100),
                    attr: Some(sonettobuf::HeroAttribute {
                        attack: Some(10),
                        hp: Some(100),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(1008),
                        buff_id: Some(31460143),
                        from_uid: Some(10),
                        act_info: vec![sonettobuf::BuffActInfo {
                            act_id: Some(1139),
                            param: vec![102_000],
                            str_param: Some(String::new()),
                        }],
                        ..Default::default()
                    }],
                    passive_skill: vec![436815],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(1),
                    model_id: Some(3066),
                    current_hp: Some(100),
                    attr: Some(sonettobuf::HeroAttribute {
                        attack: Some(10),
                        hp: Some(100),
                        ..Default::default()
                    }),
                    passive_skill: vec![306621481],
                    power_infos: vec![sonettobuf::PowerInfo {
                        power_id: Some(1),
                        num: Some(0),
                        max: Some(5),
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
                model_id: Some(109390001),
                skill_group1: vec![109390002],
                current_hp: Some(100_000),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(1000),
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(0),
            from_id: Some(10),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ExtraRound as i32),
        })
        .unwrap();

    let extra = runtime.advance_round(BeginRoundRequest::default()).unwrap();
    assert!(
        extra
            .fight_step
            .iter()
            .any(|step| step.from_id == Some(10) && step.act_id == Some(31460183))
    );
    assert!(has_act(&extra.fight_step, 306621481));
    assert!(!has_act(&extra.fight_step, 436815));
    assert!(!has_buff(&extra.fight_step, 436825));
}

#[test]
fn extra_round_add_use_card_precedes_action_queue_committed_expiry() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                model_id: Some(3146),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(10),
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![
                    sonettobuf::BuffInfo {
                        uid: Some(1008),
                        buff_id: Some(31460143),
                        from_uid: Some(10),
                        act_info: vec![sonettobuf::BuffActInfo {
                            act_id: Some(1139),
                            param: vec![102_000],
                            str_param: Some(String::new()),
                        }],
                        ..Default::default()
                    },
                    sonettobuf::BuffInfo {
                        uid: Some(1009),
                        buff_id: Some(306600112),
                        from_uid: Some(10),
                        duration: Some(1),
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
                model_id: Some(109390001),
                skill_group1: vec![109390002],
                current_hp: Some(100_000),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(1000),
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(31460121),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 10,
            },
        ))
        .unwrap();
    runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(0),
            from_id: Some(10),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ExtraRound as i32),
        })
        .unwrap();

    let extra = runtime
        .advance_round(BeginRoundRequest {
            opers: vec![sonettobuf::BeginRoundOper {
                oper_type: Some(1),
                param1: Some(1),
                to_id: Some(-1),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();

    let add_use_card_step = extra
        .fight_step
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|child| child.act_id == Some(31460143))
            })
        })
        .expect("extra-round ADDUSECARD step");
    let expiry_step = extra
        .fight_step
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                    && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(306600112)
            })
        })
        .expect("takeStage=107 BUFFDEL step");
    assert!(
        add_use_card_step < expiry_step,
        "expected ADDUSECARD ({add_use_card_step}) before BUFFDEL ({expiry_step})"
    );
}
