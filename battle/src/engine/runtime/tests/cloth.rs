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

#[test]
fn configured_cloth_skills_drive_universal_and_redeal_card_rules() {
    crate::test_support::init_config();
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        card_effect: Some(1),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(6),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                skill_group1: vec![101, 102],
                skill_group2: vec![201, 202],
                ..Default::default()
            }],
            player_entity: Some(FightEntityInfo {
                uid: Some(0),
                current_hp: Some(100),
                ..Default::default()
            }),
            power: Some(99),
            cloth_id: Some(1),
            skill_infos: crate::engine::fight::team::Team::get_player_skills(Some(1)),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(30111002),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let make_runtime = |version: FightVersion, power, hand, draw_pile| {
        let mut fight = fight.clone();
        fight.version = Some(version.as_i32());
        fight.attacker.as_mut().unwrap().power = Some(power);
        let mut runtime = runtime(fight);
        runtime.managers.player.set_power(power);
        runtime.catalog =
            SkillEffectCatalog::from_roots(config::configs::get(), [30010201, 30010202], []);
        runtime
            .managers
            .execute_card(crate::engine::manager::card::CardCommand::Setup(
                CardSetup {
                    hand,
                    draw_pile,
                    deck_num: 16,
                },
            ))
            .unwrap();
        runtime
    };
    let mut runtime = make_runtime(
        FightVersion::V7,
        99,
        vec![card(101)],
        vec![card(101), card(201)],
    );
    let held_ultimates = vec![
        card(30280131),
        CardInfo {
            uid: Some(11),
            ..card(31571131)
        },
    ];
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::SetTeamCards(
            crate::engine::manager::card::CardSetTeamCards {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestTeamCards"),
                },
                cards: held_ultimates.clone(),
            },
        ))
        .unwrap();
    let defender_snapshot = runtime.managers.hero_sp_attributes(&runtime.fight);
    assert_eq!(defender_snapshot.len(), 1);
    runtime.round_state.hero_sp_attributes = defender_snapshot.clone();
    let universal = runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010201),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap();
    assert_eq!(
        runtime.card_hand().last().unwrap().skill_id,
        Some(30_000_001)
    );
    let universal = universal.round.unwrap();
    assert_eq!(universal.power, Some(59));
    assert_eq!(
        universal.hero_sp_attributes,
        [defender_snapshot.as_slice(), defender_snapshot.as_slice()].concat()
    );
    assert_eq!(
        universal.ex_point_info,
        runtime.managers.ex_point_info(&runtime.fight)
    );
    assert_eq!(
        universal
            .skill_infos
            .iter()
            .find(|skill| skill.skill_id == Some(30010201))
            .and_then(|skill| skill.need_power),
        Some(50)
    );
    let [grant, snapshot] = universal.fight_step.as_slice() else {
        panic!("expected Omni Card grant followed by settled hand");
    };
    let [added] = grant.act_effect.as_slice() else {
        panic!("expected one Omni Card grant");
    };
    assert_eq!(added.effect_type, Some(EffectType::Universalcard as i32));
    assert_eq!(added.effect_num, Some(30_000_001));
    let [hand, deck] = snapshot.act_effect.as_slice() else {
        panic!("expected settled hand and deck count");
    };
    assert_eq!(hand.effect_type, Some(EffectType::Cardspush as i32));
    let visible: Vec<_> = hand
        .card_info_list
        .iter()
        .map(|card| (card.uid.unwrap(), card.skill_id.unwrap()))
        .collect();
    assert_eq!(
        visible,
        [(10, 101), (0, 30_000_001), (10, 30280131), (11, 31571131)]
    );
    assert_eq!(deck.effect_type, Some(EffectType::Carddecknum as i32));
    assert_eq!(deck.effect_num, Some(16));
    assert_eq!(runtime.managers.card.team_cards(), held_ultimates);

    let mut runtime = make_runtime(
        FightVersion::V6,
        59,
        runtime.card_hand().to_vec(),
        runtime.managers.card.draw_pile().to_vec(),
    );
    runtime.round_state.hero_sp_attributes = runtime.managers.hero_sp_attributes(&runtime.fight);
    runtime.determinism.enqueue_card_draws(vec![card(201)]);
    let redeal = runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010202),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap();
    let redeal = redeal.round.unwrap();
    assert_eq!(redeal.power, Some(34));
    assert!(redeal.hero_sp_attributes.is_empty());
    let v6_effect = &redeal.fight_step[0].act_effect[0];
    assert_eq!(
        v6_effect.effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Redealcard as i32)
    );
    assert_eq!(v6_effect.config_effect, Some(60012));
    assert_eq!(v6_effect.team_type, Some(0));
    assert!(v6_effect.card_info_list.is_empty());
    assert_eq!(runtime.card_hand()[0].skill_id, Some(201));
    assert_eq!(
        runtime.take_redeal_card_push().unwrap().card_group,
        runtime.card_hand()
    );

    let mut runtime = make_runtime(
        FightVersion::V7,
        34,
        runtime.card_hand().to_vec(),
        runtime.managers.card.draw_pile().to_vec(),
    );
    runtime.round_state.hero_sp_attributes = defender_snapshot.clone();
    let ultimate = card(30280131);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::SetTeamCards(
            crate::engine::manager::card::CardSetTeamCards {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestTeamCards"),
                },
                cards: vec![ultimate.clone()],
            },
        ))
        .unwrap();
    let mut observed = runtime.card_hand().to_vec();
    observed[0] = card(101);
    observed.push(card(301));
    assert_eq!(
        runtime.seed_observed_redeal(&observed).unwrap_err(),
        "captured redeal is not reachable: capture changes preserved team card 1"
    );
    observed.pop();
    let mut changed = ultimate.clone();
    changed.energy = Some(2);
    observed.push(changed);
    assert_eq!(
        runtime.seed_observed_redeal(&observed).unwrap_err(),
        "captured redeal is not reachable: capture changes preserved team card 1"
    );
    observed.last_mut().unwrap().energy = Some(0);
    assert_eq!(
        runtime.seed_observed_redeal(&observed[..2]).unwrap_err(),
        "captured redeal is not reachable: capture has 2 visible cards, replay has 2 ordinary and 1 team cards"
    );
    runtime.seed_observed_redeal(&observed).unwrap();
    let mut later_defeat = runtime.clone();
    let redeal = runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010202),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap()
        .round
        .unwrap();
    assert_eq!(redeal.power, Some(9));
    assert_eq!(
        redeal.hero_sp_attributes,
        [defender_snapshot.as_slice(), defender_snapshot.as_slice()].concat()
    );
    assert_eq!(
        redeal.ex_point_info,
        runtime.managers.ex_point_info(&runtime.fight)
    );
    assert_eq!(redeal.fight_step.len(), 2);
    assert_eq!(
        redeal.fight_step[0].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Afterredealcard as i32)
    );
    assert_eq!(redeal.fight_step[0].act_effect[0].team_type, Some(1));
    assert!(
        redeal.fight_step[0].act_effect[0]
            .card_info_list
            .iter()
            .map(|card| (card.uid, card.skill_id, card.temp_card.unwrap_or_default()))
            .eq(runtime.managers.card.visible_cards().map(|card| (
                card.uid,
                card.skill_id,
                card.temp_card.unwrap_or_default()
            )))
    );
    assert_eq!(
        redeal.fight_step[1].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Cardspush as i32)
    );
    assert_eq!(redeal.fight_step[1].act_effect[0].effect_num, Some(0));
    assert_eq!(redeal.fight_step[1].act_effect[0].effect_num1, Some(0));
    assert_eq!(redeal.fight_step[1].act_effect[0].team_type, Some(0));
    assert_eq!(
        redeal.fight_step[1].act_effect[1].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Carddecknum as i32)
    );
    assert_eq!(redeal.fight_step[1].act_effect[1].effect_num, Some(16));
    assert!(
        redeal.fight_step[1].act_effect[0]
            .card_info_list
            .iter()
            .map(|card| (card.uid, card.skill_id, card.temp_card.unwrap_or_default()))
            .eq(runtime.managers.card.visible_cards().map(|card| (
                card.uid,
                card.skill_id,
                card.temp_card.unwrap_or_default()
            )))
    );
    assert_eq!(runtime.managers.card.team_cards(), &[ultimate]);
    assert!(runtime.take_redeal_card_push().is_none());

    let mut effect = later_defeat.catalog.get(30010202).unwrap().clone();
    let mut defeat = SkillEffectSlot::new(
        ParsedBehavior::new(60015, "Kill", Vec::new()),
        TargetRequest::self_only(),
    );
    defeat.conditions = effect.slots[0].conditions.clone();
    defeat.compiled_route = effect.slots[0].compiled_route.clone();
    effect.slots.push(defeat);
    later_defeat.catalog.insert(effect);
    let redeal = later_defeat
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010202),
            from_id: Some(10),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap()
        .round
        .unwrap();
    assert_eq!(later_defeat.managers.hp.current(10), 0);
    assert!(later_defeat.managers.card.team_cards().is_empty());
    use sonettobuf::effect_type_enum::EffectType;
    let hand = |kind: EffectType| {
        &redeal
            .fight_step
            .iter()
            .flat_map(|step| &step.act_effect)
            .find(|effect| effect.effect_type == Some(kind as i32))
            .unwrap()
            .card_info_list
    };
    assert!(
        hand(EffectType::Afterredealcard)
            .iter()
            .any(|card| card.skill_id == Some(30280131))
    );
    assert!(
        hand(EffectType::Cardspush)
            .iter()
            .map(|card| (card.uid, card.skill_id))
            .eq(later_defeat
                .managers
                .card
                .visible_cards()
                .map(|card| (card.uid, card.skill_id)))
    );
}

#[test]
fn first_melody_redeal_preserves_basic_coverage_and_ranks() {
    crate::test_support::init_config();
    let card = |uid, skill_id, rank| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        card_effect: Some(rank),
        ..Default::default()
    };
    let entity = |uid, group1, group2| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        skill_group1: group1,
        skill_group2: group2,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    ex_skill: Some(30280131),
                    ..entity(10, vec![101, 102], vec![201, 202])
                },
                entity(20, vec![301, 302], vec![401, 402]),
                entity(30, vec![501, 502], vec![601, 602]),
            ],
            player_entity: Some(FightEntityInfo {
                uid: Some(0),
                current_hp: Some(100),
                ..Default::default()
            }),
            power: Some(99),
            cloth_id: Some(1),
            skill_infos: crate::engine::fight::team::Team::get_player_skills(Some(1)),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime.catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30010202], []);
    let repeated = card(10, 101, 1);
    let setup = || crate::engine::manager::card::CardSetup {
        hand: vec![
            card(10, 102, 2),
            repeated.clone(),
            card(10, 102, 2),
            card(10, 30280131, 1),
            repeated.clone(),
            repeated.clone(),
            repeated.clone(),
            repeated.clone(),
        ],
        draw_pile: vec![
            repeated.clone(),
            card(10, 201, 1),
            card(20, 301, 1),
            card(20, 401, 1),
            card(30, 501, 1),
            card(30, 601, 1),
        ],
        deck_num: 48,
    };
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(setup()))
        .unwrap();
    runtime
        .determinism
        .enqueue_card_draws(vec![repeated.clone(); 7]);

    runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010202),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap();

    let hand = runtime.card_hand();
    assert_eq!(
        hand.iter()
            .map(|card| (card.uid, card.skill_id))
            .collect::<Vec<_>>(),
        vec![
            (Some(10), Some(102)),
            (Some(10), Some(101)),
            (Some(30), Some(602)),
            (Some(10), Some(30280131)),
            (Some(20), Some(401)),
            (Some(10), Some(201)),
            (Some(30), Some(501)),
            (Some(20), Some(301)),
        ]
    );

    runtime.managers.register_entity(&FightEntityInfo {
        uid: Some(40),
        team_type: Some(1),
        position: Some(4),
        current_hp: Some(100),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(setup()))
        .unwrap();
    runtime
        .determinism
        .enqueue_card_draws(vec![repeated.clone(); 7]);
    runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010202),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap();

    assert_eq!(
        runtime
            .card_hand()
            .iter()
            .map(|card| (card.uid, card.skill_id))
            .collect::<Vec<_>>(),
        vec![
            (Some(10), Some(102)),
            (Some(10), Some(101)),
            (Some(10), Some(102)),
            (Some(10), Some(30280131)),
            (Some(10), Some(101)),
            (Some(10), Some(101)),
            (Some(10), Some(101)),
            (Some(10), Some(101)),
        ]
    );
}

#[test]
fn conduit_selection_adds_the_configured_precast_and_commits_the_choice() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                current_hp: Some(100),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(1146),
                    buff_id: Some(31490013),
                    from_uid: Some(10),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    let reply = runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(0),
            from_id: Some(10),
            to_id: Some(4),
            r#type: Some(ClothSkillType::TwinsSelect as i32),
        })
        .unwrap()
        .round
        .unwrap();

    let card = runtime.card_hand().last().unwrap();
    assert_eq!(card.skill_id, Some(31446012));
    assert_eq!(card.temp_card, Some(true));
    assert_eq!(card.hero_id, Some(3149));
    assert_eq!(runtime.managers.card.normal_hand_len(), 0);
    assert!(reply.hero_sp_attributes.is_empty());
    assert_eq!(reply.fight_step.len(), 2);
    assert_eq!(reply.fight_step[0].from_id, Some(10));
    assert_eq!(reply.fight_step[0].to_id, Some(0));
    assert_eq!(reply.fight_step[1].from_id, Some(0));
    assert_eq!(reply.fight_step[1].to_id, Some(0));
    assert_eq!(
        reply.fight_step[1]
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap_or_default())
            .collect::<Vec<_>>(),
        [
            sonettobuf::effect_type_enum::EffectType::Cardspush as i32,
            sonettobuf::effect_type_enum::EffectType::Carddecknum as i32,
        ]
    );
    assert_eq!(
        reply.fight_step[1].act_effect[0].card_info_list,
        runtime.card_hand()
    );
    assert_eq!(reply.fight_step[1].act_effect[1].team_type, Some(1));
    assert_eq!(
        reply.fight_step[1].act_effect[1].effect_num,
        Some(runtime.managers.card.deck_num())
    );
    let effects = reply
        .fight_step
        .iter()
        .flat_map(|step| &step.act_effect)
        .collect::<Vec<_>>();
    assert!(effects.iter().any(|effect| {
        effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32)
            && effect.card_info.as_ref().and_then(|card| card.skill_id) == Some(31446012)
            && effect.card_info_list.is_empty()
            && effect.effect_num == Some(0)
            && effect.team_type == Some(1)
    }));
    assert!(effects.iter().any(|effect| {
        effect.effect_type
            == Some(sonettobuf::effect_type_enum::EffectType::Buffactinfoupdate as i32)
            && effect.buff_act_info.as_ref().is_some_and(|info| {
                info.act_id == Some(10030)
                    && info.param
                        == [
                            4, 1, 31495201, 31495211, 31446012, 31446022, 31446013, 31446023,
                        ]
            })
    }));
    let selection_update = effects
        .iter()
        .position(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Buffactinfoupdate as i32)
        })
        .unwrap();
    let carrier_delete = effects
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                && effect
                    .buff
                    .as_ref()
                    .is_some_and(|buff| buff.uid == Some(1146) && buff.duration == Some(0))
        })
        .unwrap();
    assert!(selection_update < carrier_delete);
    assert!(runtime.managers.buff.snapshot(10, 1146).is_none());
    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                skill_id: Some(0),
                from_id: Some(10),
                to_id: Some(2),
                r#type: Some(ClothSkillType::TwinsSelect as i32),
            })
            .is_none()
    );
}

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
fn contract_selection_uses_the_offered_uid_and_fight_const_buff_pair() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    career: Some(4),
                    ex_skill_level: Some(0),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    career: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime
        .managers
        .contract
        .execute(crate::engine::manager::contract::ContractCommand::Offer {
            origin: crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::Behavior,
                key: crate::engine::skill::rule::DefinitionKey::new(60092, "NotifyHeroContract"),
            },
            owner_uid: -1,
            candidates: vec![20],
        })
        .unwrap();

    let round = runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(0),
            from_id: Some(-1),
            to_id: Some(20),
            r#type: Some(ClothSkillType::Contract as i32),
        })
        .unwrap()
        .round
        .unwrap();

    assert_eq!(runtime.managers.contract.bound_uid(-1), Some(20));
    assert!(runtime.managers.buff.has_buff_id(-1, 31000221));
    assert!(runtime.managers.buff.has_buff_id(20, 31000191));
    let effects = round
        .fight_step
        .iter()
        .flat_map(|step| &step.act_effect)
        .collect::<Vec<_>>();
    let kinds = effects
        .iter()
        .map(|effect| effect.effect_type.unwrap_or_default())
        .collect::<Vec<_>>();
    let owner_buff = effects
        .iter()
        .position(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31000221))
        .unwrap();
    let owner = kinds
        .iter()
        .position(|kind| *kind == sonettobuf::effect_type_enum::EffectType::Contranct as i32)
        .unwrap();
    let bound = kinds
        .iter()
        .position(|kind| *kind == sonettobuf::effect_type_enum::EffectType::Becontrancted as i32)
        .unwrap();
    let bound_buff = effects
        .iter()
        .position(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31000191))
        .unwrap();
    assert!(owner_buff < owner && owner < bound_buff && bound_buff < bound);
}

#[test]
fn configured_upgrade_and_contract_prompts_resolve_in_opening_order() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3086),
                    position: Some(1),
                    team_type: Some(1),
                    career: Some(6),
                    current_hp: Some(100),
                    passive_skill: vec![30864156, 30864112],
                    enhance_info_box: Some(sonettobuf::EnhanceInfoBox {
                        uid: Some(10),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3100),
                    position: Some(2),
                    team_type: Some(1),
                    career: Some(4),
                    ex_skill_level: Some(0),
                    current_hp: Some(100),
                    passive_skill: vec![31000141],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(30),
                    position: Some(3),
                    team_type: Some(1),
                    career: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    let opening = runtime.start_round(None).unwrap();
    let upgrade = sonettobuf::effect_type_enum::EffectType::Notifyupgradehero as i32;
    let contract = sonettobuf::effect_type_enum::EffectType::Notifiyherocontract as i32;
    fn collect_prompts(
        effect: &sonettobuf::ActEffect,
        upgrade: i32,
        contract: i32,
        prompts: &mut Vec<(i32, i64)>,
    ) {
        if effect
            .effect_type
            .is_some_and(|kind| kind == upgrade || kind == contract)
        {
            prompts.push((
                effect.effect_type.unwrap(),
                effect.target_id.unwrap_or_default(),
            ));
        }
        if let Some(step) = &effect.fight_step {
            for nested in &step.act_effect {
                collect_prompts(nested, upgrade, contract, prompts);
            }
        }
    }
    let mut prompts = Vec::new();
    for effect in opening.fight_step.iter().flat_map(|step| &step.act_effect) {
        collect_prompts(effect, upgrade, contract, &mut prompts);
    }
    let contract_prompt = prompts
        .iter()
        .position(|prompt| *prompt == (contract, 20))
        .unwrap();
    assert!(contract_prompt > 0);
    assert!(
        prompts[..contract_prompt]
            .iter()
            .all(|prompt| *prompt == (upgrade, 10))
    );
    assert_eq!(&prompts[contract_prompt..], &[(contract, 20)]);

    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                skill_id: Some(308665),
                from_id: Some(10),
                to_id: Some(3086515),
                r#type: Some(ClothSkillType::HeroUpgrade as i32),
            })
            .is_some()
    );
    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                skill_id: Some(0),
                from_id: Some(20),
                to_id: Some(30),
                r#type: Some(ClothSkillType::Contract as i32),
            })
            .is_some()
    );
    assert_eq!(runtime.managers.upgrade.selected_option(10), Some(3086515));
    assert_eq!(runtime.managers.contract.bound_uid(20), Some(30));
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

#[test]
fn cloth_skill_preserves_nonzero_request_to_id_on_fight_step() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(1),
            power: Some(99),
            skill_infos: crate::engine::fight::team::Team::get_player_skills(Some(1)),
            player_entity: Some(FightEntityInfo {
                uid: Some(0),
                current_hp: Some(100),
                ..Default::default()
            }),
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3032),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                skill_group1: vec![30320111],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                model_id: Some(900030302),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime.managers.player.set_power(99);
    runtime.catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [30010201, 30010202], []);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(30320111),
                    hero_id: Some(3032),
                    ..Default::default()
                }],
                draw_pile: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(30320111),
                    hero_id: Some(3032),
                    ..Default::default()
                }],
                deck_num: 16,
            },
        ))
        .unwrap();

    let targeted = runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010201),
            from_id: Some(0),
            to_id: Some(-2),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap()
        .round
        .unwrap();
    assert_eq!(targeted.fight_step[0].act_id, Some(30010201));
    assert_eq!(targeted.fight_step[0].to_id, Some(-2));

    let untargeted = runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010202),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap()
        .round
        .unwrap();
    assert_eq!(untargeted.fight_step[0].act_id, Some(30010202));
    assert_eq!(untargeted.fight_step[0].to_id, Some(0));
}
