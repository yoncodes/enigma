use super::*;
use crate::engine::skill::{
    effect::{ParsedBehavior, SkillEffectSlot},
    rule::{CommandOrigin, DefinitionKey, RuleDomain},
    target::TargetRequest,
};

#[test]
fn terminal_player_queue_credits_only_executed_card_uses() {
    use crate::engine::{
        manager::card::{CardCommand, CardOpType},
        skill::effect::ParsedSkillEffect,
    };

    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(1),
        current_hp: Some(100),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let skills = [9_900_101, 9_900_102, 9_900_103, 9_900_104];
    for (version, expected) in [(7, 27), (6, 31)] {
        let mut runtime = runtime(Fight {
            cur_round: Some(1),
            version: Some(version),
            attacker: Some(FightTeam {
                cloth_id: Some(1),
                entitys: vec![entity(10, 1)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, 2)],
                ..Default::default()
            }),
            ..Default::default()
        });
        runtime.catalog.insert(ParsedSkillEffect {
            skill_id: skills[0],
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::new(60015, "Kill", Vec::new()),
                TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            )],
        });
        runtime.managers.player.set_power(20);
        runtime
            .managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: skills
                    .iter()
                    .map(|skill_id| CardInfo {
                        uid: Some(10),
                        skill_id: Some(*skill_id),
                        ..Default::default()
                    })
                    .collect(),
                draw_pile: Vec::new(),
                deck_num: 0,
            }))
            .unwrap();
        let play = BeginRoundOper {
            oper_type: Some(CardOpType::PlayCard.id()),
            param1: Some(1),
            to_id: Some(-1),
            ..Default::default()
        };
        let round = runtime
            .build_begin_round_from_schedule(&BeginRoundRequest {
                opers: vec![
                    play.clone(),
                    play,
                    BeginRoundOper {
                        oper_type: Some(CardOpType::MoveCard.id()),
                        param1: Some(1),
                        param2: Some(2),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            })
            .unwrap();

        assert_eq!(round.is_finish, Some(true));
        assert_eq!(runtime.managers.player.power(), expected, "V{version}");
        assert_eq!(round.power, Some(expected), "V{version}");
    }
}

#[test]
fn energy_density_increases_the_cloth_cap_at_battle_start() {
    use crate::catalog::atomic::atomic_passive_skills;
    use crate::engine::fight::rules::ATTACKER_SIDE_UID;
    use sonettobuf::{CustomData, custom_data::CustomDataType, effect_type_enum::EffectType};

    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(10),
            power: Some(20),
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                skill_group1: vec![31280111],
                skill_group2: vec![31280121],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut control = runtime(fight.clone());
    assert_eq!(control.start_round(None).unwrap().power, Some(25));
    control.managers.player.grant_power(100).unwrap();
    assert_eq!(control.managers.player.power(), 49);

    fight.custom_data.push(CustomData {
        r#type: Some(CustomDataType::Atomic as i32),
        data: Some(
            r#"{"skillId2NodeIds":{"116385101":[1001,1003,1007],"116385301":[3002]}}"#.to_owned(),
        ),
    });
    let game = crate::test_support::game_data();
    assert!(atomic_passive_skills(game, &fight, &[1001, 3002, 1003]).is_err());
    let skills = atomic_passive_skills(game, &fight, &[1001, 3002, 1003, 1007]).unwrap();
    assert_eq!(
        skills
            .iter()
            .map(|skill| skill.skill_id)
            .collect::<Vec<_>>(),
        [116385303, 116385103, 116385113]
    );
    let mut battle = runtime(fight);
    battle.extend_battle_rule_skills(skills);
    let opening = battle.start_round(None).unwrap();
    assert_eq!(opening.power, Some(25));
    let mut effects = Vec::new();
    crate::test_support::effects(&opening.fight_step, &mut effects);
    let mut markers = effects
        .into_iter()
        .filter(|effect| effect.effect_type == Some(EffectType::Masterpowerchange as i32));
    let marker = markers.next().unwrap();
    assert!(markers.next().is_none());
    assert_eq!(marker.target_id, Some(ATTACKER_SIDE_UID));
    assert_eq!(marker.config_effect, Some(100032));
    assert_eq!(marker.effect_num, Some(25));
    battle.managers.player.grant_power(100).unwrap();
    assert_eq!(battle.managers.player.power(), 74);
}

#[test]
fn tuning_removes_the_first_non_ultimate_and_grants_capped_moxie() {
    use crate::engine::manager::card::CardCommand;

    crate::test_support::init_config();
    let mut runtime = runtime(Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(6),
            skill_infos: crate::engine::fight::team::Team::get_player_skills(Some(6)),
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_skill: Some(31280131),
                team_type: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let cards: Vec<_> = [31280131, 31280111, 31280121]
        .map(|skill_id| CardInfo {
            uid: Some(10),
            skill_id: Some(skill_id),
            ..Default::default()
        })
        .into();
    runtime
        .managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: cards.clone(),
            draw_pile: Vec::new(),
            deck_num: 12,
        }))
        .unwrap();
    let request = |source_uid| UseClothSkillRequest {
        r#type: Some(0),
        skill_id: Some(30010502),
        from_id: Some(source_uid),
        ..Default::default()
    };
    runtime.managers.player.set_power(61);
    let terms = runtime.fight.attacker.as_ref().unwrap().skill_infos.clone();
    assert!(runtime.use_cloth_skill(request(10)).is_none());
    assert_eq!(runtime.managers.player.power(), 61);
    assert_eq!(runtime.managers.card.hand(), cards);
    assert_eq!(runtime.fight.attacker.as_ref().unwrap().skill_infos, terms);
    assert_eq!(runtime.managers.cloth_skill.uses(30010502), 0);

    for (power, expected) in [(61, 71), (99, 99)] {
        use sonettobuf::effect_type_enum::EffectType;
        let mut runtime = runtime.clone();
        runtime.managers.player.set_power(power);
        let round = runtime.use_cloth_skill(request(0)).unwrap().round.unwrap();
        assert_eq!(
            runtime.managers.card.hand(),
            &[cards[0].clone(), cards[2].clone()]
        );
        assert_eq!(runtime.managers.card.deck_num(), 12);
        assert_eq!(runtime.managers.player.power(), expected);
        assert_eq!(
            runtime.fight.attacker.as_ref().unwrap().power,
            Some(expected)
        );
        assert_eq!(round.power, Some(expected));
        let effects = &round.fight_step[0].act_effect;
        assert_eq!(effects.len(), 2);
        assert_eq!(
            effects[0].effect_type,
            Some(EffectType::Mastercardremove as i32)
        );
        assert_eq!(
            effects[1].effect_type,
            Some(EffectType::Masterpowerchange as i32)
        );
        assert_eq!(effects[1].config_effect, Some(60026));
        assert_eq!(effects[1].effect_num, Some(10));
        assert_eq!(effects[1].target_id, Some(0));
    }
}

#[test]
fn tuning_adds_each_precast_and_settles_composition_before_the_next() {
    use crate::engine::manager::card::CardCommand;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let mut runtime = runtime(Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(6),
            power: Some(99),
            skill_infos: crate::engine::fight::team::Team::get_player_skills(Some(6)),
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    model_id: Some(3132),
                    team_type: Some(1),
                    skill_group1: vec![31320111, 31320112],
                    skill_group2: vec![31320174, 31320175],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    team_type: Some(1),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime
        .managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(31320111),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 12,
        }))
        .unwrap();
    let request = |uid| UseClothSkillRequest {
        r#type: Some(0),
        skill_id: Some(30010501),
        from_id: Some(0),
        to_id: Some(uid),
    };
    let terms = runtime.fight.attacker.as_ref().unwrap().skill_infos.clone();
    let hand = runtime.managers.card.hand().to_vec();
    assert!(runtime.use_cloth_skill(request(11)).is_none());
    assert_eq!(runtime.managers.player.power(), 99);
    assert_eq!(runtime.managers.cloth_skill.uses(30010501), 0);
    assert_eq!(runtime.fight.attacker.as_ref().unwrap().skill_infos, terms);
    assert_eq!(runtime.managers.card.hand(), hand);
    let reply = runtime.use_cloth_skill(request(10)).unwrap();
    let round = reply.round.unwrap();
    let effects: Vec<_> = round.fight_step[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.effect_type)
        .collect();
    assert_eq!(
        effects,
        [
            EffectType::Masteraddhandcard,
            EffectType::Expointchange,
            EffectType::Cardscompose,
            EffectType::Masteraddhandcard
        ]
        .map(|effect| effect as i32)
    );
    let hand = runtime.managers.card.hand();
    assert_eq!(hand.len(), 2);
    assert_eq!(
        (hand[0].skill_id, hand[0].temp_card),
        (Some(31320112), Some(false))
    );
    assert_eq!(
        (hand[1].skill_id, hand[1].temp_card),
        (Some(31320174), Some(true))
    );
    assert_eq!(runtime.managers.card.deck_num(), 12);
    assert_eq!(runtime.managers.ex_point.get(10), 1);
    runtime
        .managers
        .execute_card(CardCommand::ExpireTemporary {
            origin: CommandOrigin {
                domain: RuleDomain::Lifecycle,
                key: DefinitionKey::new(0, "TestExpiry"),
            },
        })
        .unwrap();
    assert_eq!(runtime.managers.card.hand().len(), 1);
    assert_eq!(runtime.managers.card.hand()[0].skill_id, Some(31320112));
}

#[test]
fn rejects_unknown_cloth_skill_type_at_runtime_boundary() {
    crate::test_support::init_config();
    let mut runtime = runtime(Fight::default());
    runtime.pending_redeal = Some(RedealCardInfoPush::default());

    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                r#type: Some(-1),
                ..Default::default()
            })
            .is_none()
    );
    assert!(runtime.pending_redeal.is_some());
}

#[test]
fn selected_tuning_passive_keeps_the_extra_slot_through_round_refill() {
    use crate::engine::manager::card::{CardCommand, CardHandLimitChange, CardOpType};

    crate::test_support::init_config();
    for (cloth_id, hand_limit) in [(1, 4), (6, 5)] {
        let mut runtime = runtime(Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                cloth_id: Some(cloth_id),
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    skill_group1: vec![31280111],
                    skill_group2: vec![31280121],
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
        });

        runtime.start_round(None).unwrap();
        assert_eq!(runtime.card_info_push().card_group.len(), hand_limit);
        let next = runtime
            .advance_round(BeginRoundRequest {
                opers: vec![BeginRoundOper {
                    oper_type: Some(CardOpType::PlayCard.id()),
                    param1: Some(1),
                    to_id: Some(-1),
                    ..Default::default()
                }],
                ..Default::default()
            })
            .unwrap();
        assert_eq!(next.team_a_cards2.len(), 1);
        assert_eq!(runtime.managers.card.normal_hand_len(), hand_limit);
        assert_eq!(runtime.managers.card.dealt_hand_limit_bonus(), 0);
        assert_eq!(
            runtime.managers.card.tuning_hand_limit_bonus(),
            i32::from(cloth_id == 6)
        );

        runtime
            .managers
            .execute_card(CardCommand::ChangeHandLimit(CardHandLimitChange {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(40007, "AddActAndCardLimit"),
                },
                target_uid: 0,
                delta: 1,
                resulting_limit: i32::try_from(hand_limit).unwrap() + 1,
            }))
            .unwrap();
        runtime.advance_round(BeginRoundRequest::default()).unwrap();
        assert_eq!(runtime.managers.card.hand_limit_bonus(), 0);
        assert_eq!(
            runtime.managers.card.tuning_hand_limit_bonus(),
            i32::from(cloth_id == 6)
        );
    }
}
