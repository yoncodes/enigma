use super::*;
use crate::engine::skill::{
    effect::{ParsedBehavior, SkillEffectSlot},
    rule::{CommandOrigin, DefinitionKey, RuleDomain},
    target::TargetRequest,
};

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
    let defender_snapshot = runtime
        .managers
        .hero_sp_attributes(&runtime.fight, runtime.wire.schema);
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
    assert_eq!(added.config_effect, Some(60002));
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
    runtime.round_state.hero_sp_attributes = runtime
        .managers
        .hero_sp_attributes(&runtime.fight, runtime.wire.schema);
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
    assert_eq!(
        &kinds[bound_buff + 1..=bound_buff + 6],
        &[
            sonettobuf::effect_type_enum::EffectType::None as i32,
            sonettobuf::effect_type_enum::EffectType::None as i32,
            sonettobuf::effect_type_enum::EffectType::Transferaddexpoint as i32,
            sonettobuf::effect_type_enum::EffectType::Cantgetexskill as i32,
            sonettobuf::effect_type_enum::EffectType::Becontrancted as i32,
            sonettobuf::effect_type_enum::EffectType::Monsterlabelbuff as i32,
        ],
        "bound buff 31000191 must emit feature markers in exact configured order 834|834|833|722|840|720"
    );
    assert_eq!(round.fight_step[0].from_id, Some(-1));
    assert_eq!(round.fight_step.len(), 2);
    assert!(round.fight_step[1].act_effect.iter().any(|effect| {
        effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Cardspush as i32)
    }));
}

#[test]
fn contract_selection_transfers_existing_common_moxie_from_bound_ally_to_owner() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    model_id: Some(3100),
                    position: Some(1),
                    team_type: Some(1),
                    career: Some(4),
                    ex_skill_level: Some(0),
                    ex_point: Some(0),
                    current_hp: Some(100),
                    passive_skill: vec![31000141],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3114),
                    position: Some(2),
                    team_type: Some(1),
                    career: Some(1),
                    ex_point: Some(3),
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

    assert_eq!(runtime.managers.ex_point.get(20), 0);
    assert_eq!(runtime.managers.ex_point.get(-1), 3);
    let effects = &round.fight_step[0].act_effect;
    let owner = effects
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Contranct as i32)
        })
        .unwrap();
    let lost = effects
        .iter()
        .position(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
                && effect.target_id == Some(20)
                && effect.effect_num == Some(-3)
        })
        .unwrap();
    let gained = effects
        .iter()
        .position(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
                && effect.target_id == Some(-1)
                && effect.effect_num == Some(3)
        })
        .unwrap();
    let bound_buff = effects
        .iter()
        .position(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31000191))
        .unwrap();
    assert!(owner < lost && lost < gained && gained < bound_buff);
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

#[test]
fn battle_selection_initializes_options_adds_card_and_commits_choice() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3025),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    let granted = runtime
        .managers
        .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
            crate::engine::manager::buff::BuffGrant {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 0,
                target_uid: 0,
                buff_id: 104331120,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))
        .unwrap();
    let added = granted.change.added.unwrap();
    let buff = added.buff;
    let buff_uid = buff.uid.unwrap();
    assert_eq!(buff.act_info.len(), 1);
    assert_eq!(buff.act_info[0].act_id, Some(1073));
    assert_eq!(buff.act_info[0].param, vec![3303014, 3303015, 0]);
    assert_eq!(added.pre_markers.len(), 1);
    assert_eq!(added.pre_markers[0].team_type, 0);

    // Unconfigured option on buff 104331120 is rejected.
    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                skill_id: Some(3303016),
                from_id: Some(0),
                to_id: Some(0),
                r#type: Some(ClothSkillType::BattleSelection as i32),
            })
            .is_none()
    );

    let reply = runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(3303014),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(ClothSkillType::BattleSelection as i32),
        })
        .unwrap()
        .round
        .unwrap();

    let card = runtime.card_hand().last().unwrap();
    assert_eq!(card.uid, Some(0));
    assert_eq!(card.hero_id, Some(0));
    assert_eq!(card.skill_id, Some(104331009));
    assert_eq!(card.temp_card, Some(false));
    assert_eq!(reply.fight_step.len(), 2);
    assert_eq!(reply.fight_step[0].from_id, Some(0));
    assert_eq!(reply.fight_step[0].to_id, Some(0));
    assert_eq!(
        reply.fight_step[0]
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap_or_default())
            .collect::<Vec<_>>(),
        [
            sonettobuf::effect_type_enum::EffectType::Addhandcard as i32,
            sonettobuf::effect_type_enum::EffectType::Buffactinfoupdate as i32,
        ]
    );
    assert_eq!(reply.fight_step[0].act_effect[0].team_type, Some(1));
    assert_eq!(reply.fight_step[0].act_effect[1].reserve_id, Some(buff_uid));
    assert_eq!(reply.fight_step[0].act_effect[1].team_type, Some(0));
    assert_eq!(
        reply.fight_step[0].act_effect[1]
            .buff_act_info
            .as_ref()
            .unwrap()
            .param,
        vec![3303014, 1]
    );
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
    assert_eq!(reply.fight_step[1].act_effect[1].team_type, Some(1));
    // Buff stays active with updated act_info, and duplicate selection is rejected.
    let updated = runtime.managers.buff.snapshot(0, buff_uid).unwrap();
    assert_eq!(updated.act_info[0].param, vec![3303014, 1]);
    assert!(
        runtime
            .use_cloth_skill(UseClothSkillRequest {
                skill_id: Some(3303015),
                from_id: Some(0),
                to_id: Some(0),
                r#type: Some(ClothSkillType::BattleSelection as i32),
            })
            .is_none()
    );
}

#[test]
fn redeal_excludes_carrier_with_redeal_card_exclude_buff_when_allies_exist() {
    crate::test_support::init_config();
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        card_effect: Some(1),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3137),
                    team_type: Some(1),
                    current_hp: Some(100),
                    skill_group1: vec![31370111, 31370112, 31370113],
                    skill_group2: vec![31370121, 31370122, 31370123],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3097),
                    team_type: Some(1),
                    current_hp: Some(100),
                    skill_group1: vec![30970111, 30970112, 30970113],
                    skill_group2: vec![30970121, 30970122, 30970123],
                    ..Default::default()
                },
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
    let mut runtime = runtime(fight);
    runtime.managers.player.set_power(99);
    runtime.catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30010202], []);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![
                    card(10, 31370111),
                    card(10, 31370121),
                    card(20, 30970111),
                    card(20, 30970121),
                ],
                draw_pile: vec![
                    card(10, 31370111),
                    card(10, 31370121),
                    card(20, 30970111),
                    card(20, 30970121),
                ],
                deck_num: 16,
            },
        ))
        .unwrap();
    runtime
        .managers
        .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
            crate::engine::manager::buff::BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 31370133,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))
        .unwrap();

    runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010202),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap();

    assert_eq!(runtime.card_hand().len(), 4);
    assert!(
        runtime.card_hand().iter().all(|card| card.uid == Some(20)),
        "expected redealt hand to exclude carrier 10 under ReDealCardExclude, got {:?}",
        runtime.card_hand()
    );

    // Observed redeal seeding rejects an excluded carrier's card when non-excluded allies exist.
    assert!(
        runtime
            .seed_observed_redeal(&[
                card(10, 31370111),
                card(20, 30970111),
                card(20, 30970121),
                card(20, 30970111),
            ])
            .is_err()
    );
    assert!(
        runtime
            .seed_observed_redeal(&[
                card(20, 30970111),
                card(20, 30970121),
                card(20, 30970111),
                card(20, 30970121),
            ])
            .is_ok()
    );
}

#[test]
fn redeal_falls_back_to_carrier_when_all_living_allies_have_redeal_card_exclude() {
    crate::test_support::init_config();
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        card_effect: Some(1),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3137),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![31370111, 31370112, 31370113],
                skill_group2: vec![31370121, 31370122, 31370123],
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
    let mut runtime = runtime(fight);
    runtime.managers.player.set_power(99);
    runtime.catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30010202], []);
    runtime
        .managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            CardSetup {
                hand: vec![card(10, 31370111), card(10, 31370121)],
                draw_pile: vec![card(10, 31370111), card(10, 31370121)],
                deck_num: 16,
            },
        ))
        .unwrap();
    runtime
        .managers
        .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
            crate::engine::manager::buff::BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 31370133,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))
        .unwrap();

    runtime
        .use_cloth_skill(UseClothSkillRequest {
            skill_id: Some(30010202),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(ClothSkillType::ClothSkill as i32),
        })
        .unwrap();

    assert_eq!(runtime.card_hand().len(), 2);
    assert!(runtime.card_hand().iter().all(|card| card.uid == Some(10)));
}

#[test]
fn contract_binding_shares_hp_from_original_values_and_releases_on_partner_death() {
    use crate::engine::{
        manager::{
            contract::ContractCommand,
            hp::{HpCommand, HpKill},
        },
        runtime::{determinism::RoundDeterminism, drain::run_command_group},
        skill::{
            effect::SkillEffectCatalog,
            rule::output::{BattleCommand, RuleOp},
            target::{TargetContext, TargetPool},
        },
    };
    use sonettobuf::HeroAttribute;
    let db = crate::test_support::game_data();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60092, "NotifyHeroContract"),
    };
    for career in [5, 6, 1, 2, 3, 4, 101] {
        for portrait in 0..=5 {
            let passive = if portrait < 4 { 31000141 } else { 31000142 };
            let entity = |uid, pos, hp, atk, kind| FightEntityInfo {
                uid: Some(uid),
                team_type: Some(if uid > 0 { 1 } else { 2 }),
                position: Some(pos),
                career: Some(kind),
                current_hp: Some(hp),
                attr: Some(HeroAttribute {
                    hp: Some(hp),
                    attack: Some(atk),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let fight = Fight {
                version: Some(7),
                attacker: Some(FightTeam {
                    entitys: vec![
                        FightEntityInfo {
                            model_id: Some(3100),
                            ex_skill_level: Some(portrait),
                            passive_skill: vec![passive],
                            ..entity(10, 1, 10000, 1000, 4)
                        },
                        entity(20, 2, 20000, 2000, career),
                    ],
                    ..Default::default()
                }),
                defender: Some(FightTeam {
                    entitys: vec![entity(-1, 1, 50000, 500, 1)],
                    ..Default::default()
                }),
                ..Default::default()
            };
            let mut battle = runtime(fight.clone());
            battle
                .managers
                .contract
                .execute(ContractCommand::Offer {
                    origin,
                    owner_uid: 10,
                    candidates: vec![20],
                })
                .unwrap();
            let request = UseClothSkillRequest {
                skill_id: Some(0),
                from_id: Some(10),
                to_id: Some(20),
                r#type: Some(ClothSkillType::Contract as i32),
            };
            battle.use_cloth_skill(request.clone()).unwrap();
            assert!(battle.use_cloth_skill(request).is_none());
            let (owner, partner) = battle
                .managers
                .catalog()
                .contract_binding_buffs(portrait, career)
                .unwrap();
            assert!(battle.managers.buff.has_buff_id(10, owner));
            assert!(battle.managers.buff.has_buff_id(20, partner));
            let rate = if !matches!(career, 5 | 6) {
                0
            } else if portrait < 4 {
                4
            } else {
                8
            };
            assert_eq!(
                battle.managers.hp.max(10),
                10000 + 200 * rate,
                "career {career}, portrait {portrait}"
            );
            assert_eq!(battle.managers.hp.max(20), 20000 + 100 * rate);
            assert_eq!(
                battle
                    .managers
                    .origin_attribute(10, crate::engine::entity::attr::AttrId::Attack),
                1000 + 20 * rate
            );
            assert_eq!(
                battle
                    .managers
                    .origin_attribute(20, crate::engine::entity::attr::AttrId::Attack),
                2000 + 10 * rate
            );
            let result = run_command_group(
                &mut battle.managers,
                &TargetPool::from_fight(&fight),
                &SkillEffectCatalog::from_fight(db, &fight),
                &mut RoundDeterminism::with_seed(421),
                TargetContext::default(),
                [RuleOp::Command(BattleCommand::Hp(HpCommand::Kill(
                    HpKill {
                        origin,
                        source_uid: -1,
                        target_uid: 20,
                        config_effect: 60015,
                    },
                )))],
            )
            .unwrap();
            crate::engine::packet::timeline::project_test(&result.frames).unwrap();
            assert_eq!(battle.managers.hp.max(10), 10000);
            assert_eq!(battle.managers.hp.max(20), 20000);
            assert_eq!(battle.managers.hp.current(20), 0);
            assert_eq!(
                battle
                    .managers
                    .origin_attribute(10, crate::engine::entity::attr::AttrId::Attack),
                1000
            );
            assert_eq!(battle.managers.contract.bound_uid(10), None);
        }
    }
}

#[test]
fn shared_hp_granted_without_selection_reverts_the_snapshot_on_direct_removal() {
    use crate::engine::{
        manager::{
            buff::{BuffCommand, BuffGrant, BuffRemove, BuffRemoveSelector},
            hp::{HpCommand, MaxHpAdjust},
        },
        runtime::{determinism::RoundDeterminism, drain::run_command_group},
        skill::{
            effect::SkillEffectCatalog,
            rule::output::{BattleCommand, RuleOp},
            target::{TargetContext, TargetPool},
        },
    };
    let entity = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(if uid > 0 { 1 } else { 2 }),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 10000), entity(20, 20000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 20000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60092, "NotifyHeroContract"),
    };
    let catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
    let mut battle = runtime(fight.clone());
    let run = |managers: &mut crate::engine::manager::BattleManagers, command| {
        run_command_group(
            managers,
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::with_seed(421),
            TargetContext::default(),
            [RuleOp::Command(BattleCommand::Buff(command))],
        )
        .unwrap();
    };
    // Temporary capacity must not inflate the amount shared with the holder.
    let managers = &mut battle.managers;
    managers
        .execute_hp(HpCommand::AdjustCapacity(MaxHpAdjust {
            origin,
            source_uid: 10,
            target_uid: 10,
            delta: 1000,
        }))
        .unwrap();
    run(
        managers,
        BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 20,
            buff_id: 31000171,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }),
    );
    assert_eq!((managers.hp.max(10), managers.hp.max(20)), (11800, 20400));
    managers
        .execute_hp(HpCommand::AdjustMax(MaxHpAdjust {
            origin,
            source_uid: 20,
            target_uid: 20,
            delta: 5000,
        }))
        .unwrap();
    run(
        managers,
        BuffCommand::Remove(BuffRemove {
            origin,
            target_uid: 20,
            selector: BuffRemoveSelector::ExactId(31000171),
        }),
    );
    assert_eq!((managers.hp.max(10), managers.hp.max(20)), (11000, 25000));
}
