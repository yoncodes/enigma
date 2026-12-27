use super::*;
use crate::engine::{
    manager::card::{CardCommand, CardSetTeamCards, CardSetup},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};
use sonettobuf::{
    BuffInfo, CardInfo, Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType,
};

#[test]
fn values_match_lua_fight_enum() {
    assert_eq!(ClothSkillType::try_from(1), Ok(ClothSkillType::HeroUpgrade));
    assert_eq!(ClothSkillType::try_from(2), Ok(ClothSkillType::Rouge));
    assert_eq!(
        ClothSkillType::try_from(8),
        Ok(ClothSkillType::BattleSelection)
    );
    assert_eq!(ClothSkillType::try_from(9), Ok(ClothSkillType::ExtraRound));
    assert_eq!(
        ClothSkillType::try_from(10),
        Ok(ClothSkillType::TwinsSelect)
    );
}

#[test]
fn crystal_selection_confirms_choice_and_reveals_existing_hand() {
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                model_id: Some(3134),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31340008),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = BattleRuntime::new(
        crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
        fight,
        Default::default(),
    )
    .unwrap();
    let card = CardInfo {
        uid: Some(10),
        skill_id: Some(31340111),
        ..Default::default()
    };
    let ultimate = CardInfo {
        uid: Some(10),
        skill_id: Some(31340131),
        hero_id: Some(3134),
        ..Default::default()
    };
    runtime
        .managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card.clone()],
            draw_pile: vec![card.clone()],
            deck_num: 64,
        }))
        .unwrap();
    runtime
        .managers
        .execute_card(CardCommand::SetTeamCards(CardSetTeamCards {
            origin: CommandOrigin {
                domain: RuleDomain::Lifecycle,
                key: DefinitionKey::new(0, "TestTeamCards"),
            },
            cards: vec![ultimate.clone()],
        }))
        .unwrap();
    let round = runtime
        .use_cloth_skill(UseClothSkillRequest {
            r#type: Some(ClothSkillType::SelectCrystal as i32),
            skill_id: Some(0),
            from_id: Some(10),
            to_id: Some(110),
        })
        .unwrap()
        .round
        .unwrap();
    assert_eq!(round.fight_step.len(), 2);
    let selection = &round.fight_step[0];
    assert_eq!(selection.from_id, Some(10));
    let [choice, marker] = selection.act_effect.as_slice() else {
        panic!("expected selection and updated crystal state");
    };
    assert_eq!(choice.effect_type, Some(EffectType::Crystalselect as i32));
    assert_eq!(choice.effect_num, Some(110));
    assert_eq!(choice.reserve_str.as_deref(), Some("110"));
    assert_eq!(
        marker.effect_type,
        Some(EffectType::Buffactinfoupdate as i32)
    );
    assert_eq!(marker.reserve_id, Some(20));
    assert_eq!(marker.buff_act_info.as_ref().unwrap().param, [2, 2, 1]);
    let [hand, deck] = round.fight_step[1].act_effect.as_slice() else {
        panic!("expected existing hand and deck count");
    };
    assert_eq!(hand.effect_type, Some(EffectType::Cardspush as i32));
    assert!(
        hand.card_info_list
            .iter()
            .map(|visible| (visible.uid, visible.skill_id, visible.hero_id))
            .eq([&card, &ultimate].into_iter().map(|visible| (
                visible.uid,
                visible.skill_id,
                visible.hero_id
            )))
    );
    assert_eq!(deck.effect_type, Some(EffectType::Carddecknum as i32));
    assert_eq!(deck.effect_num, Some(64));
    assert_eq!(runtime.managers.emanation.counts(10), [1, 1, 0]);
    assert_eq!(runtime.card_hand(), &[card]);
    assert_eq!(runtime.managers.card.team_cards(), &[ultimate]);
    assert_eq!(runtime.managers.card.deck_num(), 64);
}

#[test]
fn v7_cloth_skill_emits_trailing_layer_halo_sync() {
    crate::test_support::init_config();
    let run_for_version = |version: i32| {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                cloth_id: Some(1),
                skill_infos: vec![sonettobuf::PlayerSkillInfo {
                    skill_id: Some(30010202),
                    cd: Some(0),
                    ..Default::default()
                }],
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    model_id: Some(3146),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(2043),
                        buff_id: Some(31460002),
                        from_uid: Some(10),
                        duration: Some(1),
                        layer: Some(1),
                        r#type: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut runtime = BattleRuntime::new(
            crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
            fight,
            Default::default(),
        )
        .unwrap();
        let card = CardInfo {
            uid: Some(10),
            skill_id: Some(31460111),
            ..Default::default()
        };
        runtime
            .managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![card.clone()],
                draw_pile: vec![card.clone(), card],
                deck_num: 30,
            }))
            .unwrap();
        runtime.managers.player.set_power(100);
        let round = runtime
            .use_cloth_skill(UseClothSkillRequest {
                r#type: Some(ClothSkillType::ClothSkill as i32),
                skill_id: Some(30010202),
                from_id: Some(0),
                to_id: Some(0),
            })
            .unwrap()
            .round
            .unwrap();
        round
            .next_round_begin_step
            .last()
            .map(|step| {
                step.act_effect
                    .iter()
                    .any(|effect| effect.effect_type == Some(EffectType::Layerhalosync as i32))
            })
            .unwrap_or(false)
    };

    assert!(run_for_version(7));
    assert!(!run_for_version(6));
}

#[test]
fn conduit_tuning_device_discard_removes_energy_card_and_draws_replacement() {
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(7),
            power: Some(20),
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                model_id: Some(3149),
                current_hp: Some(100),
                ..Default::default()
            }],
            skill_infos: vec![sonettobuf::PlayerSkillInfo {
                skill_id: Some(30010701),
                need_power: Some(0),
                cd: Some(0),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    assert!(catalog.is_device_discard_cloth_skill(Some(7), 30010701));
    assert!(!catalog.is_device_discard_cloth_skill(Some(7), 30010702));
    assert!(!catalog.is_device_discard_cloth_skill(Some(10), 116385100));

    let mut runtime = BattleRuntime::new(catalog, fight, Default::default()).unwrap();
    let discarded = CardInfo {
        uid: Some(10),
        skill_id: Some(31446011),
        hero_id: Some(3149),
        temp_card: Some(false),
        ..Default::default()
    };
    let kept = CardInfo {
        uid: Some(10),
        skill_id: Some(31446022),
        hero_id: Some(3149),
        temp_card: Some(false),
        ..Default::default()
    };
    let drawn = CardInfo {
        uid: Some(10),
        skill_id: Some(31446012),
        hero_id: Some(3149),
        temp_card: Some(false),
        ..Default::default()
    };
    let non_device = CardInfo {
        uid: Some(10),
        skill_id: Some(31490111),
        hero_id: Some(3149),
        temp_card: Some(false),
        ..Default::default()
    };
    runtime
        .managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![kept.clone(), discarded.clone(), non_device.clone()],
            draw_pile: vec![drawn.clone(), non_device.clone()],
            deck_num: 0,
        }))
        .unwrap();
    runtime.seed_card_draws(vec![drawn.clone()]);

    // Non-device target card and non-zero from_id are rejected without mutating state.
    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                r#type: Some(ClothSkillType::ClothSkill as i32),
                skill_id: Some(30010701),
                from_id: Some(0),
                to_id: Some(3),
            })
            .is_none()
    );
    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                r#type: Some(ClothSkillType::ClothSkill as i32),
                skill_id: Some(30010701),
                from_id: Some(10),
                to_id: Some(2),
            })
            .is_none()
    );

    let reply = runtime
        .use_cloth_skill(UseClothSkillRequest {
            r#type: Some(ClothSkillType::ClothSkill as i32),
            skill_id: Some(30010701),
            from_id: Some(0),
            to_id: Some(2),
        })
        .expect("valid energy card discard succeeds");
    let round = reply.round.unwrap();
    assert_eq!(round.fight_step.len(), 2);

    let step0 = &round.fight_step[0];
    assert_eq!(step0.act_effect.len(), 2);
    assert_eq!(
        step0.act_effect[0].effect_type,
        Some(EffectType::Cardremove as i32)
    );
    assert_eq!(step0.act_effect[0].effect_num, Some(1));
    assert_eq!(step0.act_effect[0].reserve_str.as_deref(), Some("2"));
    assert_eq!(step0.act_effect[0].team_type, Some(1));

    assert_eq!(
        step0.act_effect[1].effect_type,
        Some(EffectType::Addhandcard as i32)
    );
    assert_eq!(step0.act_effect[1].effect_num, Some(30010701));
    assert_eq!(
        step0.act_effect[1]
            .card_info
            .as_ref()
            .and_then(|card| card.skill_id),
        Some(31446012)
    );
    assert_eq!(step0.act_effect[1].team_type, Some(1));

    let step1 = &round.fight_step[1];
    assert_eq!(step1.act_effect.len(), 2);
    assert_eq!(
        step1.act_effect[0].effect_type,
        Some(EffectType::Cardspush as i32)
    );
    assert_eq!(
        step1.act_effect[0]
            .card_info_list
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![31446022, 31490111, 31446012]
    );
    assert_eq!(
        step1.act_effect[1].effect_type,
        Some(EffectType::Carddecknum as i32)
    );
    assert_eq!(step1.act_effect[1].effect_num, Some(0));
}

#[test]
fn conduit_tuning_precast_cloth_skill_projects_add_sp_hand_card_and_v7_snapshot() {
    for (version, expect_snapshot) in [(7, true), (6, false)] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                cloth_id: Some(7),
                power: Some(50),
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    model_id: Some(3149),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                skill_infos: vec![sonettobuf::PlayerSkillInfo {
                    skill_id: Some(30010702),
                    need_power: Some(30),
                    cd: Some(0),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut runtime = BattleRuntime::new(catalog, fight, Default::default()).unwrap();
        let initial = CardInfo {
            uid: Some(10),
            skill_id: Some(31490111),
            hero_id: Some(3149),
            temp_card: Some(false),
            ..Default::default()
        };
        runtime
            .managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![initial],
                draw_pile: Vec::new(),
                deck_num: 12,
            }))
            .unwrap();

        let reply = runtime
            .use_cloth_skill(UseClothSkillRequest {
                r#type: Some(ClothSkillType::ClothSkill as i32),
                skill_id: Some(30010702),
                from_id: Some(0),
                to_id: Some(0),
            })
            .expect("precast cloth skill succeeds");
        let round = reply.round.unwrap();
        assert_eq!(round.fight_step.len(), if expect_snapshot { 2 } else { 1 });

        let step0 = &round.fight_step[0];
        assert_eq!(step0.act_id, Some(30010702));
        assert_eq!(step0.from_id, Some(0));
        assert_eq!(step0.to_id, Some(0));
        assert_eq!(step0.act_effect.len(), 1);
        let add = &step0.act_effect[0];
        assert_eq!(add.effect_type, Some(EffectType::Addsphandcard as i32));
        assert_eq!(add.target_id, Some(0));
        assert_eq!(add.effect_num, Some(31446062));
        assert_eq!(add.config_effect, Some(60300));
        assert_eq!(add.buff_act_id, Some(0));
        assert_eq!(add.reserve_id, Some(0));
        assert_eq!(add.team_type, Some(1));
        assert_eq!(add.effect_num1, Some(30010702));
        let card = add.card_info.as_ref().unwrap();
        assert_eq!(card.uid, Some(0));
        assert_eq!(card.skill_id, Some(31446062));
        assert_eq!(card.temp_card, Some(true));

        if expect_snapshot {
            let step1 = &round.fight_step[1];
            assert_eq!(step1.act_effect.len(), 2);
            assert_eq!(
                step1.act_effect[0].effect_type,
                Some(EffectType::Cardspush as i32)
            );
            assert_eq!(
                step1.act_effect[0]
                    .card_info_list
                    .iter()
                    .filter_map(|card| card.skill_id)
                    .collect::<Vec<_>>(),
                vec![31490111, 31446062]
            );
            assert_eq!(
                step1.act_effect[1].effect_type,
                Some(EffectType::Carddecknum as i32)
            );
            assert_eq!(step1.act_effect[1].effect_num, Some(12));
        }
    }
}
