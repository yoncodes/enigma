use super::*;
use crate::engine::{
    manager::{
        card::CardSetTeamCards,
        ex_point::{ExPointChange, ExPointCommand},
    },
    mechanic::card::DealLimit,
    runtime::schedule::start::{deal_round_start, settle_round_start},
};

#[test]
fn round_start_deals_a_ready_draw_exempt_ultimate_into_a_full_hand() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3120),
                current_hp: Some(100),
                ex_point: Some(5),
                ex_skill: Some(31200133),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31200146),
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
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let spare = card(31200114);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card(312001215)],
            draw_pile: vec![spare.clone()],
            deck_num: 1,
        }))
        .unwrap();

    run_round_start_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        1,
        1,
    )
    .unwrap();

    let skills = |cards: &[CardInfo]| {
        cards
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>()
    };
    assert_eq!(skills(managers.card.hand()), [312001215, 31200133]);
    assert_eq!(skills(managers.card.refilled()), [31200133]);
    assert_eq!(managers.card.draw_pile(), &[spare]);
    assert_eq!(managers.card.deck_num(), 1);
}

#[test]
fn action_completion_carries_an_unplayed_draw_exempt_ultimate() {
    init_config();
    let holder = |uid, model_id, ultimate, buff_id: Option<i32>| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        current_hp: Some(100),
        ex_skill: Some(ultimate),
        buffs: buff_id
            .map(|buff_id| {
                vec![BuffInfo {
                    uid: Some(uid + 10),
                    from_uid: Some(uid),
                    buff_id: Some(buff_id),
                    ..Default::default()
                }]
            })
            .unwrap_or_default(),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                holder(10, 3120, 31200133, Some(31200146)),
                holder(11, 3140, 31402141, Some(31400010)),
                holder(12, 3146, 31460131, None),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestTeamCards"),
    };
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let existing = card(10, 31200114);
    let drawn = card(10, 312001215);
    let spare = card(11, 31402121);
    let mut unplayed = card(10, 31200133);
    unplayed.hero_id = Some(3120);
    let entity_exempt = card(11, 31402141);
    let non_exempt = card(12, 31460131);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![existing.clone()],
            draw_pile: vec![drawn.clone(), spare.clone()],
            deck_num: 2,
        }))
        .unwrap();
    managers
        .execute_card(CardCommand::SetTeamCards(CardSetTeamCards {
            origin,
            cards: vec![unplayed.clone(), entity_exempt.clone(), non_exempt.clone()],
        }))
        .unwrap();

    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_card_draws(vec![drawn.clone()]);
    let context = TargetContext {
        current_round: 2,
        ..Default::default()
    };
    run_action_phase_end(&mut managers, &pool, &catalog, &mut determinism, context, 1).unwrap();
    assert_eq!(
        managers.card.hand(),
        &[existing.clone(), unplayed.clone(), entity_exempt.clone()]
    );
    assert_eq!(managers.card.team_cards(), &[non_exempt]);

    run_post_action_refill(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        2,
        1,
    )
    .unwrap();
    assert_eq!(
        managers.card.post_action_refill(),
        Some((
            [existing.clone(), unplayed.clone(), entity_exempt.clone()].as_slice(),
            [drawn.clone()].as_slice(),
        ))
    );
    assert_eq!(
        managers.card.hand(),
        &[existing.clone(), unplayed, entity_exempt, drawn.clone()]
    );
    assert_eq!(managers.card.deck_num(), 1);

    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        &[],
    )
    .unwrap();
    deal_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        started,
        DealLimit {
            hand_size: 2,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(managers.card.team_cards().is_empty());
    managers.begin_action_round();
    for _ in 0..2 {
        managers
            .execute_card(CardCommand::Play(CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: 1,
                target_uid: None,
                chosen_skill_id: None,
                choice: None,
                recorded_skill: None,
            }))
            .unwrap();
    }
    managers.card.record_action_point_use(1, true);
    let refill = RefillSlots::capture(&managers, &pool);
    assert_eq!(refill.replacements(&managers), 0);
    let limit = crate::engine::mechanic::card::CardMechanic.refill_limit(2, &managers, &pool);
    assert_eq!(refill.plan(&fight, &managers, &pool, &limit).hand_size, 2);
    assert!(managers.card.played()[0].uses_action_point);

    run_action_phase_end(&mut managers, &pool, &catalog, &mut determinism, context, 1).unwrap();
    run_post_action_refill(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        2,
        1,
    )
    .unwrap();
    assert_eq!(managers.card.hand(), &[existing.clone(), drawn.clone()]);
    assert_eq!(managers.card.draw_pile(), &[spare]);
    assert_eq!(managers.card.deck_num(), 1);

    managers
        .execute_ex_point(
            ExPointCommand::Change(ExPointChange {
                origin,
                source_uid: 11,
                target_uid: 11,
                delta: 5,
                config_effect: 0,
                effect_type: 0,
            }),
            false,
        )
        .unwrap();
    let context = TargetContext {
        current_round: 3,
        ..context
    };
    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        &[],
    )
    .unwrap();
    let (_, _, before, dealt) = deal_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        started,
        DealLimit {
            hand_size: 2,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(before, [existing.clone(), drawn.clone()]);
    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        [31200114, 312001215, 31402141]
    );
    assert_eq!(
        dealt
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        [31402141]
    );
    assert!(managers.card.team_cards().is_empty());
    assert_eq!(managers.card.deck_num(), 1);
}

#[test]
fn round_start_deals_entity_exempt_ultimate_before_sp_temp_card_into_full_hand() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3114),
                team_type: Some(1),
                current_hp: Some(100),
                ex_point: Some(5),
                ex_skill: Some(311401351),
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31570005),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(311401431),
                        from_uid: Some(10),
                        layer: Some(1),
                        duration: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::default();
    let spare = CardInfo {
        uid: Some(10),
        skill_id: Some(311401211),
        ..Default::default()
    };
    let initial = CardInfo {
        uid: Some(10),
        skill_id: Some(31140111),
        ..Default::default()
    };
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![initial],
            draw_pile: vec![spare],
            deck_num: 1,
        }))
        .unwrap();

    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        current_round: 2,
        ..Default::default()
    };
    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        &[],
    )
    .unwrap();
    let (_, _, _, dealt) = deal_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        started,
        DealLimit {
            hand_size: 1,
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        [31140111, 311401351, 311401511]
    );
    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .map(|card| card.temp_card.unwrap_or_default())
            .collect::<Vec<_>>(),
        [false, false, true]
    );
    assert!(managers.card.team_cards().is_empty());
    assert_eq!(
        dealt
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        [311401351]
    );
    assert_eq!(managers.card.deck_num(), 1);
}
