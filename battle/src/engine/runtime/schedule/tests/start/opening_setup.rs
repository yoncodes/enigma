use super::*;
use crate::test_support::contains_skill;

#[test]
fn opening_cards_exist_before_card_setup_rules_run() {
    init_config();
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
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(60189, "AddEnergyToCard"),
            vec![1, -1, 2],
            Vec::new(),
        ),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 106,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::CardSetup),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });

    let (result, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(200),
                card_effect: Some(1),
                energy: Some(0),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 30,
        },
        1,
    )
    .unwrap();

    let card_outcomes = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Card(changes) => Some(changes.as_ref()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        card_outcomes
            .iter()
            .map(|change| change.kind)
            .collect::<Vec<_>>(),
        vec![
            crate::engine::manager::card::CardChangeKind::Setup,
            crate::engine::manager::card::CardChangeKind::EnergyChanged,
            crate::engine::manager::card::CardChangeKind::Composed,
        ]
    );
    assert_eq!(managers.card.hand()[0].energy, Some(2));
    assert_eq!(managers.card.deck_num(), 30);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(
        steps.first().unwrap().act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Enterfightdeal as i32)
    );
    assert_eq!(steps[1].act_effect.len(), 2);
    assert!(steps[1].act_effect.iter().all(|effect| {
        effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Carddecknum as i32)
            && effect.effect_num == Some(30)
    }));
    assert_eq!(
        steps.last().unwrap().act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Carddecknum as i32)
    );
}

#[test]
fn opening_raw_deal_uses_surplus_cards_to_refill_composed_slots() {
    init_config();
    let entity = |uid, position, first, second| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(1),
        current_hp: Some(100),
        skill_group1: vec![first, first + 1, first + 2],
        skill_group2: vec![second, second + 1, second + 2],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100, 200), entity(20, 2, 300, 400)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let raw_deal = vec![
        card(10, 200),
        card(10, 200),
        card(10, 200),
        card(20, 300),
        card(20, 300),
        card(20, 400),
        card(10, 200),
    ];
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let (_, dealt) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: raw_deal.clone(),
            draw_pile: Vec::new(),
            deck_num: 32,
        },
        5,
    )
    .unwrap();

    assert_eq!(dealt, raw_deal);
    assert_eq!(
        managers
            .card
            .refilled()
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![400, 200]
    );
    assert_eq!(managers.card.normal_hand_len(), 5);
    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![201, 200, 301, 400, 200]
    );
    assert_eq!(managers.card.deck_num(), 32);
}

#[test]
fn opening_ai_hand_compose_emits_bare_ex_point_after_opening_deal_and_before_final_deck_count() {
    use sonettobuf::effect_type_enum::EffectType;

    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![100, 101],
                skill_group2: vec![200, 201],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(100),
                ex_point: Some(0),
                skill_group1: vec![300, 301],
                skill_group2: vec![400, 401],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::DealAiHand(
            crate::engine::manager::card::CardDealAiHand {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "OpeningAiHand"),
                },
                cards: vec![
                    card(-1, 300),
                    card(-1, 300),
                    card(-1, 400),
                    card(-1, 300),
                    card(-1, 400),
                    card(-1, 300),
                    card(-1, 400),
                    card(-1, 300),
                ],
            },
        ))
        .unwrap();

    let (result, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: vec![card(10, 100), card(10, 200), card(10, 100), card(10, 200)],
            draw_pile: Vec::new(),
            deck_num: 16,
        },
        4,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-1), 1);
    assert_eq!(
        managers.card.ai_hand_len(),
        crate::engine::manager::card::DEFENDER_HAND_SIZE - 1
    );
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let enter_idx = steps
        .iter()
        .position(|step| {
            step.act_effect
                .iter()
                .any(|e| e.effect_type == Some(EffectType::Enterfightdeal as i32))
        })
        .expect("ENTERFIGHTDEAL step");
    let ex_idx = steps
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|e| {
                e.effect_type == Some(EffectType::Expointchange as i32)
                    && e.target_id == Some(-1)
                    && e.effect_num == Some(1)
            })
        })
        .expect("opening defender EXPOINTCHANGE step");
    let final_deck_idx = steps
        .iter()
        .rposition(|step| {
            step.act_effect
                .iter()
                .any(|e| e.effect_type == Some(EffectType::Carddecknum as i32))
        })
        .expect("final CARDDECKNUM step");
    assert!(enter_idx < ex_idx && ex_idx < final_deck_idx);
}

#[test]
fn opening_setup_applies_the_configured_fourth_ally_limit_before_dealing() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: (0..4)
                .map(|index| FightEntityInfo {
                    uid: Some(index + 1),
                    position: Some(index as i32 + 1),
                    career: Some(if index == 3 { 101 } else { 6 }),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: (index == 3).then_some(40).into_iter().collect(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .battle_rule
        .extend_owned_skills([crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
            skill_id: 1163852001,
        }]);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![31490001]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 5,
        type_name: "EnterFight".to_owned(),
        kind: ParsedConditionKind::Lifecycle(
            crate::engine::skill::condition::lifecycle::LifecycleMode::EnterFight,
        ),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [1163852001], std::iter::empty());
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot],
    });
    let card = |skill_id| CardInfo {
        uid: Some(1),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let opening = [
        31070111, 31280121, 31070121, 31430121, 31430111, 31280111, 31070111, 31446011, 31446011,
        31070121, 31430111,
    ]
    .into_iter()
    .map(card)
    .collect::<Vec<_>>();
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_card_draws(opening[8..].to_vec());

    let (start, dealt) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        CardSetup {
            hand: opening[..8].to_vec(),
            draw_pile: opening[8..].to_vec(),
            deck_num: 48,
        },
        8,
    )
    .unwrap();

    assert!(
        managers
            .buff
            .active_for(4)
            .any(|buff| buff.buff_id == Some(1163852002))
    );
    assert_eq!(
        crate::engine::mechanic::card::CardMechanic.normal_hand_limit(8, &managers, &pool),
        11
    );
    assert_eq!(dealt, opening);
    assert_eq!(managers.card.normal_hand_len(), 11);
    assert_eq!(managers.card.deck_num(), 46);
    let steps = crate::engine::packet::timeline::project_test(&start.frames).unwrap();
    assert_eq!(
        steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .filter(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Carddecknum as i32)
            })
            .filter_map(|effect| effect.effect_num)
            .collect::<Vec<_>>(),
        vec![48, 46, 46]
    );
}

#[test]
fn start_schedule_runs_the_leading_round_start_lane() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![40],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 100,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot],
    });

    run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 1);
}

#[test]
fn opening_includes_defender_buff_maintenance_only() {
    init_config();
    let defender = |uid, skill_id, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(100),
        passive_skill: vec![skill_id],
        buffs,
        ..Default::default()
    };
    for version in [6, 7] {
        let fight = Fight {
            version: Some(version),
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
                entitys: vec![
                    defender(-1, 116371016, Vec::new()),
                    defender(-2, 40, Vec::new()),
                    defender(-3, 41, Vec::new()),
                    defender(-4, 42, Vec::new()),
                    defender(
                        -5,
                        43,
                        vec![BuffInfo {
                            uid: Some(50),
                            buff_id: Some(116371017),
                            from_uid: Some(-5),
                            layer: Some(1),
                            duration: Some(-1),
                            ..Default::default()
                        }],
                    ),
                    defender(-6, 116320000, Vec::new()),
                    defender(-7, 116320000, Vec::new()),
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let source = || TargetRequest {
            code: 103,
            raw: Vec::new(),
        };
        let condition = |mode, buff_id| ParsedCondition {
            opcode: 19100,
            type_name: "HasBuffId".to_owned(),
            kind: ParsedConditionKind::BuffId {
                mode,
                buff_ids: vec![buff_id],
            },
            raw_args: vec![buff_id.to_string()],
        };
        let slot = |buff_id, target, conditions| {
            let mut slot =
                SkillEffectSlot::new(ParsedBehavior::new(1, "AddBuff", vec![buff_id]), target);
            slot.condition_target = source();
            slot.conditions = conditions;
            slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
            slot
        };
        let absent = BuffConditionMode::Absent;
        let mut catalog = SkillEffectCatalog::from_roots(
            config::configs::get(),
            [116371016, 116320000],
            std::iter::empty(),
        );
        for (skill_id, slot) in [
            (
                40,
                slot(116371018, source(), vec![condition(absent, 116371017)]),
            ),
            (
                41,
                slot(
                    116371017,
                    TargetRequest {
                        code: 1,
                        raw: Vec::new(),
                    },
                    vec![condition(absent, 116371017)],
                ),
            ),
            (
                42,
                slot(
                    116371017,
                    source(),
                    vec![condition(absent, 116371017), condition(absent, 116371018)],
                ),
            ),
            (
                43,
                slot(
                    116371017,
                    source(),
                    vec![condition(BuffConditionMode::Present, 116371017)],
                ),
            ),
        ] {
            catalog.insert(ParsedSkillEffect {
                skill_id,
                slots: vec![slot],
            });
        }
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);

        let (opening, _) = run_start(
            managers.catalog(),
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            CardSetup {
                hand: Vec::new(),
                draw_pile: Vec::new(),
                deck_num: 0,
            },
            0,
        )
        .unwrap();

        fn skill_count(step: &sonettobuf::FightStep, skill_id: i32) -> usize {
            usize::from(step.act_id == Some(skill_id))
                + step
                    .act_effect
                    .iter()
                    .filter_map(|effect| effect.fight_step.as_ref())
                    .map(|child| skill_count(child, skill_id))
                    .sum::<usize>()
        }
        let steps = crate::engine::packet::timeline::project_test(&opening.frames).unwrap();
        assert_eq!(
            steps
                .iter()
                .map(|step| skill_count(step, 116371016))
                .sum::<usize>(),
            1
        );
        for skill_id in 40..=43 {
            assert_eq!(
                steps
                    .iter()
                    .map(|step| skill_count(step, skill_id))
                    .sum::<usize>(),
                0
            );
        }
        let grant_count = |target_uid, buff_id| {
            opening
                .outcomes
                .iter()
                .filter_map(|outcome| match outcome {
                    RuleOutcome::Buff(result) => Some(&result.change.added),
                    _ => None,
                })
                .flatten()
                .filter(|added| {
                    added.target_uid == target_uid && added.buff.buff_id == Some(buff_id)
                })
                .count()
        };
        assert_eq!(grant_count(-1, 116371017), 1);
        assert!(
            managers
                .buff
                .active_for(-1)
                .any(|buff| buff.buff_id == Some(116371017))
        );
        let side_uid = crate::engine::fight::rules::DEFENDER_SIDE_UID;
        assert_eq!(grant_count(side_uid, 116320000), 1);
        assert!(
            managers
                .buff
                .active_for(side_uid)
                .any(|buff| buff.buff_id == Some(116320000))
        );
    }
}

#[test]
fn opening_round_does_not_consume_a_timed_layered_buff() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3095),
                career: Some(5),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30950113),
                    duration: Some(3),
                    layer: Some(8),
                    from_uid: Some(10),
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
    let catalog = SkillEffectCatalog::default();

    run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let buff = managers.buff.snapshot(10, 20).unwrap();
    assert_eq!(buff.duration, Some(3));
    assert_eq!(buff.layer, Some(8));
}

#[test]
fn opening_round_advances_a_timed_buff_granted_during_setup() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![40],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![31280114, 1]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 5,
        type_name: "EnterFight".to_owned(),
        kind: ParsedConditionKind::Lifecycle(
            crate::engine::skill::condition::lifecycle::LifecycleMode::EnterFight,
        ),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot],
    });

    run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let buff = managers
        .buff
        .active_for(10)
        .find(|buff| buff.buff_id == Some(31280114))
        .unwrap();
    assert_eq!(buff.duration, Some(3));
}

#[test]
fn opening_round_does_not_advance_a_buff_granted_by_round_start() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3095),
                career: Some(5),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![40],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![30950113, 8]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 104,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot],
    });

    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let buff = managers
        .buff
        .active_for(10)
        .find(|buff| buff.buff_id == Some(30950113))
        .unwrap();
    assert_eq!(buff.duration, Some(3));
    let steps = crate::engine::packet::timeline::project_test(&start.frames).unwrap();
    assert!(!steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffupdate as i32)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(30950113)
        })
    }));
}

#[test]
fn version_seven_opening_orders_immunity_duration_and_buff_gate() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![40, 31430171],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31430144),
                    from_uid: Some(10),
                    act_info: vec![sonettobuf::BuffActInfo {
                        act_id: Some(1126),
                        param: vec![1],
                        str_param: Some(String::new()),
                    }],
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
    let mut enter_fight = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![31280114, 1]),
        TargetRequest::self_only(),
    );
    enter_fight.conditions = vec![ParsedCondition {
        opcode: 5,
        type_name: "EnterFight".to_owned(),
        kind: ParsedConditionKind::Lifecycle(
            crate::engine::skill::condition::lifecycle::LifecycleMode::EnterFight,
        ),
        raw_args: Vec::new(),
    }];
    enter_fight.compiled_route =
        ConditionRoute::compile(&enter_fight.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31430171], []);
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![enter_fight],
    });

    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let immunity_reset = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::BuffActInfoMarker(marker)
                    if marker.target_uid == 10
                        && marker.buff_uid == 20
                        && marker.act_id == 1126
                        && marker.params == [4]
            )
        })
        .expect("opening resets the configured team immunity allowance");
    let duration_refresh = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::BuffBatch(changes)
                    if changes.iter().any(|change| {
                        change.origin.key.opcode
                            == crate::engine::skill::buff_act::effect_time::ROUND_START_DURATION
                            && change.change.refreshed.iter().any(|refresh| {
                                refresh.after.buff_id == Some(31280114)
                                    && refresh.after.duration == Some(3)
                            })
                    })
            )
        })
        .expect("opening advances the pre-existing duration snapshot");
    let buff_gate = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Buff(changes)
                    if changes.change.added.iter().any(|added| {
                        added.buff.buff_id == Some(31430171)
                    })
            )
        })
        .expect("opening emits the configured BuffGate output");

    assert!(immunity_reset < duration_refresh && duration_refresh < buff_gate);
    assert_eq!(
        managers
            .buff
            .active_for(10)
            .find(|buff| buff.buff_id == Some(31280114))
            .and_then(|buff| buff.duration),
        Some(3)
    );
    assert_eq!(
        managers
            .buff
            .active_for(10)
            .find(|buff| buff.buff_id == Some(31430171))
            .and_then(|buff| buff.duration),
        Some(2)
    );
}

#[test]
fn version_seven_opening_interleaves_round_start_and_buff_gate_skills_by_owner() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![40],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    position: Some(2),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![50],
                    buffs: vec![BuffInfo {
                        uid: Some(2),
                        buff_id: Some(30810305),
                        from_uid: Some(20),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(30),
                    position: Some(3),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![60],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let slot = |condition| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![condition];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    let round_start = || ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot(round_start())],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 50,
        slots: vec![slot(ParsedCondition {
            opcode: 19103,
            type_name: "HasBuffId".to_owned(),
            kind: ParsedConditionKind::BuffId {
                mode: BuffConditionMode::Present,
                buff_ids: vec![30810305],
            },
            raw_args: vec!["30810305".to_owned()],
        })],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 60,
        slots: vec![slot(round_start())],
    });

    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let target_uids = start
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::ExPoint(crate::engine::manager::ex_point::ExPointChanges::Value {
                change,
                ..
            }) => Some(change.target_uid),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(target_uids, [10, 20, 30]);
}

#[test]
fn version_seven_opening_groups_sync_and_late_setup() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![40, 50],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31270413),
                    from_uid: Some(10),
                    duration: Some(3),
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
    let slot = |condition| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![condition];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot(ParsedCondition {
            opcode: 19104,
            type_name: "HasBuffId".to_owned(),
            kind: ParsedConditionKind::BuffId {
                mode: BuffConditionMode::Present,
                buff_ids: vec![31270413],
            },
            raw_args: vec!["31270413".to_owned()],
        })],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 50,
        slots: vec![slot(ParsedCondition {
            opcode: 104,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::RoundStart),
            raw_args: Vec::new(),
        })],
    });

    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&start.frames).unwrap();
    let sync = steps
        .iter()
        .position(|step| contains_skill(step, 40))
        .unwrap();
    let late = steps
        .iter()
        .position(|step| contains_skill(step, 50))
        .unwrap();

    assert_eq!(sync, late);
    assert_eq!(
        steps[sync]
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .flat_map(|step| &step.act_effect)
            .filter_map(|effect| effect.fight_step.as_ref())
            .filter_map(|step| step.act_id)
            .collect::<Vec<_>>(),
        [40, 50]
    );
}

#[test]
fn lingering_glow_opening_grants_team_attributes_under_its_opening_owner() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3134),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![31340141, 31340142, 31340143, 31340140],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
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

    let (opening, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            crate::engine::skill::effect::catalog::global(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let granted = opening
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Buff(result) => result.change.added.as_ref(),
            _ => None,
        })
        .filter(|added| added.buff.buff_id == Some(31340007))
        .map(|added| added.target_uid)
        .collect::<Vec<_>>();
    assert_eq!(granted, [10, 11]);

    fn contains_attribute_grant(frame: &SemanticFrame) -> bool {
        frame.items.iter().any(|item| match item {
            FrameItem::Change(change) => matches!(
                change.as_ref(),
                BattleChange::Buff(result)
                    if result
                        .change
                        .added
                        .iter()
                        .any(|added| added.buff.buff_id == Some(31340007))
            ),
            FrameItem::Child(child) => contains_attribute_grant(child),
            FrameItem::Cue(_) => false,
        })
    }
    let settlement = opening
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::RoundPhase(RoundPhase::RoundStartSettlement)
            )
        })
        .expect("opening has a round-start settlement owner");
    let owner = settlement.items.iter().find_map(|item| match item {
        FrameItem::Child(frame)
            if matches!(frame.owner, FrameOwner::SetupMechanic)
                && matches!(
                    frame.trigger,
                    FrameTrigger::Setup {
                        stage: SetupStage::OpeningBuffGate,
                        priority: 0,
                    }
                ) =>
        {
            Some(frame)
        }
        FrameItem::Change(_) | FrameItem::Cue(_) | FrameItem::Child(_) => None,
    });
    assert!(owner.is_some_and(|frame| contains_attribute_grant(frame)));
}

#[test]
fn v7_opening_interleaves_round_after_and_round_interval_per_defender_in_one_frame() {
    init_config();
    let defender = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(100),
        passive_skill: vec![116362110, 116400140],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender(-1, 1), defender(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [116362110, 116400140], []);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let (opening, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let defender_sides = opening
        .frames
        .iter()
        .filter(|frame| {
            frame.owner
                == FrameOwner::SetupSide(crate::engine::runtime::record::SetupSide::Defender)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        defender_sides.len(),
        1,
        "727100 and 45100 must share one Defender SetupSide frame at opening"
    );
    let entity_skills = defender_sides[0]
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(entity_frame) => match entity_frame.owner {
                FrameOwner::SetupEntity { owner_uid } => {
                    let skills = entity_frame
                        .items
                        .iter()
                        .filter_map(|child| match child {
                            FrameItem::Child(skill_frame) => match skill_frame.owner {
                                FrameOwner::Skill { skill_id, .. } => Some(skill_id),
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    Some((owner_uid, skills))
                }
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        entity_skills,
        vec![
            (-1, vec![116362110, 116400140]),
            (-2, vec![116362110, 116400140])
        ]
    );
    for uid in [-1, -2] {
        let reduction = managers.buff.buff_id_uid(uid, 116362001).unwrap();
        let high_tide = managers.buff.buff_id_uid(uid, 119391031).unwrap();
        assert!(reduction < high_tide);
    }
}

#[test]
fn v7_opening_runs_defender_side_stage_100_rule_before_attacker_entity_stage_100_rule() {
    use crate::engine::fight::rules::{DEFENDER_SIDE_UID, OwnedBattleSkill};

    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                passive_skill: vec![30650243],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-3),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let source = SkillEffectCatalog::from_roots(config::configs::get(), [30650243, 103374116], []);
    let mut catalog = source.clone();
    let mut side_rule = source.get(103374116).unwrap().slots[2].clone();
    side_rule.target = TargetRequest {
        code: 101,
        raw: Vec::new(),
    };
    catalog.insert(crate::engine::skill::effect::slot::ParsedSkillEffect {
        skill_id: 9001,
        slots: vec![side_rule],
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.battle_rule.extend_owned_skills([OwnedBattleSkill {
        owner_uid: DEFENDER_SIDE_UID,
        skill_id: 9001,
    }]);

    let (opening, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let side_grant = opening
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 103374118),
        )
        .expect("defender side Stage 100 rule must execute");
    let attacker_grant = opening
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 30650204),
        )
        .expect("attacker Marcus 514100 Stage 100 rule must execute");
    assert!(
        side_grant < attacker_grant,
        "side-owned Stage 100 rule must precede entity-owned Stage 100 rules at opening"
    );
}

#[test]
fn opening_after_round_start_precedes_ai_hand_compose_and_card_setup_follows() {
    use crate::engine::{
        manager::card::{CardCommand, CardDealAiHand},
        skill::{
            condition::parse_conditions,
            effect::{ParsedBehavior, ParsedSkillEffect, SkillEffectSlot},
            rule::route::ConditionRoute,
            target::TargetRequest,
        },
    };
    use sonettobuf::CardInfo;

    init_config();
    let db = config::configs::get();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                passive_skill: vec![9105, 9106],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(100),
                ex_point: Some(0),
                ex_point_type: Some(0),
                skill_group1: vec![300, 301],
                skill_group2: vec![400, 401],
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let make_slot = |condition_expr: &str, buff_id: i32| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![buff_id]),
            TargetRequest {
                code: 103,
                raw: Vec::new(),
            },
        );
        slot.condition_target = TargetRequest {
            code: 103,
            raw: Vec::new(),
        };
        slot.conditions = parse_conditions(db, condition_expr);
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 9105,
        slots: vec![make_slot("105", 30650204)],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 9106,
        slots: vec![make_slot("106", 103374118)],
    });

    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    // Two identical adjacent AI cards compose at opening, granting defender -1 +1 ExPoint.
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    managers
        .execute_card(CardCommand::DealAiHand(CardDealAiHand {
            origin: CommandOrigin {
                domain: RuleDomain::Lifecycle,
                key: DefinitionKey::new(0, "OpeningAiHand"),
            },
            cards: vec![
                card(-1, 300),
                card(-1, 300),
                card(-1, 400),
                card(-1, 300),
                card(-1, 400),
                card(-1, 300),
                card(-1, 400),
                card(-1, 300),
            ],
        }))
        .unwrap();

    let (opening, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let stage_105 = opening
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 30650204),
        )
        .expect("Stage 105 (AfterRoundStart) rule must execute");
    let ai_compose_ex = opening
        .events
        .iter()
        .position(|event| {
            matches!(
                event,
                BattleEvent::ExPointChanged(change)
                    if change.target_uid == -1
                        && change.origin.key.type_name == "OpeningAiHandCompose"
            )
        })
        .expect("opening AI hand composition must grant +1 ExPoint to defender");
    let stage_106 = opening
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 103374118),
        )
        .expect("Stage 106 (CardSetup) rule must execute");

    assert!(
        stage_105 < ai_compose_ex && ai_compose_ex < stage_106,
        "expected AfterRoundStart (105) < opening AI compose ExPoint < CardSetup (106), got {stage_105}, {ai_compose_ex}, {stage_106}"
    );
}
