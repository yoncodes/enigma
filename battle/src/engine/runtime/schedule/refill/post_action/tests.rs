use super::*;
use sonettobuf::{BuffInfo, CardInfo, Fight, FightEntityInfo, FightTeam};

use crate::engine::manager::card::CardPlay;

#[test]
fn post_action_refill_keeps_the_committed_ultimate_size_exemption() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3127),
                team_type: Some(1),
                current_hp: Some(1_000),
                ex_point: Some(5),
                ex_skill: Some(31270132),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31390190),
                    from_uid: Some(10),
                    duration: Some(1),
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
                current_hp: Some(100_000),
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
            hand: [31270132, 31270111, 31270121, 31270111, 31270121, 31270111]
                .into_iter()
                .map(|skill_id| CardInfo {
                    uid: Some(10),
                    skill_id: Some(skill_id),
                    ..Default::default()
                })
                .collect(),
            draw_pile: Vec::new(),
            deck_num: 0,
        }))
        .unwrap();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31270132, 31270111], []);
    let play = RoundCommand::PlayCard {
        card_index: 0,
        target_uid: Some(-1),
        chosen_skill_id: None,
        recorded_skill: None,
    };
    let result = run_player_phase(
        &fight,
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [play.clone(), play],
        &[],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    assert!(managers.buff.snapshot(10, 20).is_none());
    assert!(
        managers
            .card
            .played()
            .iter()
            .all(|play| play.uses_action_point)
    );
    assert_eq!(result.refill_slots.replacements(&managers), 1);
    let limit = CardMechanic.refill_limit(5, &managers, &pool);
    assert_eq!(
        result
            .refill_slots
            .plan(&fight, &managers, &pool, &limit)
            .hand_size,
        5
    );
    managers.card.add_to_hand(CardInfo {
        uid: Some(10),
        skill_id: Some(31270111),
        ..Default::default()
    });
    let limit = CardMechanic.refill_limit(6, &managers, &pool);
    assert_eq!(
        result
            .refill_slots
            .plan(&fight, &managers, &pool, &limit)
            .hand_size,
        7
    );
}

#[test]
fn post_action_refill_respects_the_active_draw_limit_reduction() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3137),
                team_type: Some(1),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31370133),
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
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: (100..107).map(card).collect(),
            draw_pile: (200..203).map(card).collect(),
            deck_num: 3,
        }))
        .unwrap();
    for index in 1..=3 {
        managers
            .execute_card(CardCommand::Play(CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: 0,
                target_uid: None,
                chosen_skill_id: None,
                choice: None,
                recorded_skill: None,
            }))
            .unwrap();
        managers.card.record_action_point_use(index, true);
    }

    let slots = RefillSlots::capture(&managers, &pool);
    assert_eq!(slots.replacements(&managers), 3);
    let limit = CardMechanic.refill_limit(8, &managers, &pool);
    assert_eq!(limit.current(&fight, &managers).hand_size, 6);
    let target = slots.plan(&fight, &managers, &pool, &limit).hand_size;
    run_post_action_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        target,
        1,
    )
    .unwrap();

    assert_eq!(managers.card.refilled().len(), 2);
    assert_eq!(managers.card.hand().len(), 6);
}

#[test]
fn post_action_refill_retires_spent_slots_from_the_previous_deal_bonus() {
    use crate::engine::{
        manager::card::{CardAddUniversal, CardHandLimitChange},
        mechanic::card::DealLimit,
        runtime::schedule::start::{deal_round_start, settle_round_start},
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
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
    let setup = |hand_end| {
        CardCommand::Setup(CardSetup {
            hand: (100..hand_end).map(card).collect(),
            draw_pile: (110..122).map(card).collect(),
            deck_num: 12,
        })
    };
    managers.execute_card(setup(108)).unwrap();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(40007, "AddActAndCardLimit"),
    };
    let grant = |delta| {
        CardCommand::ChangeHandLimit(CardHandLimitChange {
            origin,
            target_uid: 10,
            delta,
            resulting_limit: 8 + delta,
        })
    };
    let deal = |managers: &mut BattleManagers, limit: DealLimit| {
        let mut determinism = RoundDeterminism::default();
        let catalog = SkillEffectCatalog::default();
        let context = TargetContext::default();
        let started =
            settle_round_start(managers, &pool, &catalog, &mut determinism, context, &[]).unwrap();
        deal_round_start(
            managers,
            &pool,
            &catalog,
            &mut determinism,
            context,
            started,
            limit,
        )
        .unwrap();
    };
    let snapshot = |managers: &BattleManagers| {
        CardMechanic
            .refill_limit(8, managers, &pool)
            .round_start(&fight, managers)
            .after_expiry(&[])
    };
    let apply_plan = |managers: &mut BattleManagers, plan: PostActionRefillPlan| {
        if plan.needs_deal {
            run_post_action_refill(
                managers,
                &pool,
                &SkillEffectCatalog::default(),
                &mut RoundDeterminism::default(),
                TargetContext::default(),
                plan.hand_size,
                1,
            )
            .unwrap();
        }
        let mut limit = snapshot(managers);
        limit.borrowed = plan.borrowed_after_deal(managers, &pool);
        deal(managers, limit);
    };
    managers.execute_card(grant(2)).unwrap();
    let opening_limit = snapshot(&managers);
    managers.execute_card(grant(1)).unwrap();
    deal(&mut managers, opening_limit);
    assert_eq!(managers.card.dealt_hand_limit_bonus(), 2);
    assert_eq!(managers.card.hand_limit_bonus(), 0);

    let extra_card = CardCommand::AddUniversal(CardAddUniversal {
        origin,
        count: 1,
        rank: 1,
    });
    managers.execute_card(extra_card.clone()).unwrap();
    managers.begin_action_round();

    let plan = |managers: &BattleManagers| {
        let limit = CardMechanic.refill_limit(8, managers, &pool);
        RefillSlots::capture(managers, &pool).plan(&fight, managers, &pool, &limit)
    };
    let play = |managers: &mut BattleManagers, index| {
        managers
            .execute_card(CardCommand::Play(CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: 0,
                target_uid: None,
                chosen_skill_id: None,
                choice: None,
                recorded_skill: None,
            }))
            .unwrap();
        managers.card.record_action_point_use(index, true);
    };
    for index in 1..=4 {
        play(&mut managers, index);
        if index == 1 {
            assert_eq!(managers.card.hand().len(), 10);
            assert!(!plan(&managers).needs_deal);
        }
    }
    assert_eq!(plan(&managers).hand_size, 9);
    assert!(plan(&managers).needs_deal);
    managers.execute_card(grant(1)).unwrap();
    assert_eq!(plan(&managers).hand_size, 10);
    managers.execute_card(grant(1)).unwrap();
    assert_eq!(plan(&managers).hand_size, 11);

    let renewed = plan(&managers);
    apply_plan(&mut managers, renewed);
    assert_eq!(managers.card.dealt_hand_limit_bonus(), 2);
    managers.begin_action_round();
    managers.execute_card(grant(2)).unwrap();
    let renewed_without_plays = plan(&managers);
    assert!(!renewed_without_plays.needs_deal);
    apply_plan(&mut managers, renewed_without_plays);
    assert_eq!(managers.card.dealt_hand_limit_bonus(), 2);
    managers.begin_action_round();
    for index in 1..=4 {
        play(&mut managers, index);
    }
    assert_eq!(plan(&managers).hand_size, 9);
    let unmodified_limit = snapshot(&managers);
    deal(&mut managers, unmodified_limit);
    assert_eq!(managers.card.dealt_hand_limit_bonus(), 0);

    for played in [0, 4] {
        let mut managers = BattleManagers::seeded(&fight);
        managers.execute_card(setup(108)).unwrap();
        managers.execute_card(extra_card.clone()).unwrap();
        managers.begin_action_round();
        for index in 1..=played {
            play(&mut managers, index);
        }
        managers.execute_card(grant(2)).unwrap();
        let granted = plan(&managers);
        assert_eq!(granted.hand_size, 10);
        apply_plan(&mut managers, granted);
        assert_eq!(managers.card.dealt_hand_limit_bonus(), 1);
        managers.begin_action_round();
        for index in 1..=4 {
            play(&mut managers, index);
        }
        assert_eq!(plan(&managers).hand_size, 9);
    }
}

#[test]
fn draw_allowance_survives_defeat_between_refills() {
    use crate::engine::{
        manager::card::{CardHandLimitChange, CardRemoveOwner},
        runtime::schedule::start::{deal_round_start, settle_round_start},
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: (10..14)
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(1),
                    position: Some((uid - 9) as i32),
                    current_hp: Some(100),
                    skill_group1: if uid == 10 {
                        vec![100, 109]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(40007, "AddActAndCardLimit"),
    };
    for (front, remaining, expected_hand, expected_bonus) in [
        ([card(11, 100), card(11, 101), card(11, 102)], 7, 7, 1),
        ([card(10, 100), card(11, 101), card(10, 100)], 9, 8, 2),
    ] {
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: front
                    .into_iter()
                    .chain((103..108).map(|id| card(10, id)))
                    .collect(),
                draw_pile: (110..115).map(|skill_id| card(10, skill_id)).collect(),
                deck_num: 5,
            }))
            .unwrap();
        let slots = RefillSlots::capture(&managers, &pool);
        managers
            .execute_card(CardCommand::ChangeHandLimit(CardHandLimitChange {
                origin,
                target_uid: 10,
                delta: 2,
                resulting_limit: 10,
            }))
            .unwrap();
        let limit = CardMechanic.refill_limit(8, &managers, &pool);
        let plan = slots.plan(&fight, &managers, &pool, &limit);
        let catalog = SkillEffectCatalog::default();
        let mut rng = RoundDeterminism::default();
        let context = TargetContext::default();
        run_post_action_refill(
            &mut managers,
            &pool,
            &catalog,
            &mut rng,
            context,
            plan.hand_size,
            1,
        )
        .unwrap();
        assert_eq!(managers.card.hand().len(), 10);
        let borrowed = plan.borrowed_after_deal(&managers, &pool);
        managers.hp.lose(11, 100, 0, None);
        managers
            .execute_card(CardCommand::RemoveOwner(CardRemoveOwner {
                origin: CARD_PLAY_ORIGIN,
                owner_uid: 11,
                team_type: 1,
            }))
            .unwrap();
        assert_eq!(managers.card.hand().len(), remaining);
        let mut limit = limit.round_start(&fight, &managers).after_expiry(&[]);
        assert_eq!(limit.hand_size, 8);
        assert_eq!(limit.round_start_hand_size(), 8);
        limit.borrowed = borrowed;
        assert_eq!(limit.round_start_hand_size(), 6);
        let started =
            settle_round_start(&mut managers, &pool, &catalog, &mut rng, context, &[]).unwrap();
        deal_round_start(
            &mut managers,
            &pool,
            &catalog,
            &mut rng,
            context,
            started,
            limit,
        )
        .unwrap();
        assert_eq!(managers.card.hand().len(), expected_hand);
        assert_eq!(managers.card.dealt_hand_limit_bonus(), expected_bonus);
    }
}

#[test]
fn round_start_merge_after_borrowed_deal_does_not_redraw_bonus_slot() {
    use crate::engine::{
        manager::card::CardHandLimitChange,
        runtime::schedule::start::{deal_round_start, settle_round_start},
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: (10..14)
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(1),
                    position: Some((uid - 9) as i32),
                    current_hp: Some(100),
                    skill_group1: if uid == 10 {
                        vec![100, 109]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(40007, "AddActAndCardLimit"),
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: (101..109).map(|id| card(10, id)).collect(),
            draw_pile: vec![card(10, 100), card(10, 100), card(10, 110)],
            deck_num: 3,
        }))
        .unwrap();
    let slots = RefillSlots::capture(&managers, &pool);
    managers
        .execute_card(CardCommand::ChangeHandLimit(CardHandLimitChange {
            origin,
            target_uid: 10,
            delta: 2,
            resulting_limit: 10,
        }))
        .unwrap();
    let limit = CardMechanic.refill_limit(8, &managers, &pool);
    let plan = slots.plan(&fight, &managers, &pool, &limit);
    let catalog = SkillEffectCatalog::default();
    let mut rng = RoundDeterminism::default();
    let context = TargetContext::default();
    // Simulate DEALCARD2 filling to 10 (two borrowed slots) followed by a RoundStart merge to 9.
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: (101..109)
                .map(|id| card(10, id))
                .chain([card(10, 100), card(10, 100)])
                .collect(),
            draw_pile: vec![card(10, 110)],
            deck_num: 1,
        }))
        .unwrap();
    let borrowed = plan.borrowed_after_deal(&managers, &pool);
    managers
        .execute_card(CardCommand::ComposeAdjacent { origin })
        .unwrap();
    assert_eq!(managers.card.hand().len(), 9);

    let mut round_start_limit = limit.round_start(&fight, &managers).after_expiry(&[]);
    round_start_limit.borrowed = borrowed;
    assert_eq!(round_start_limit.hand_size, 10);
    assert_eq!(round_start_limit.round_start_hand_size(), 8);
    let started =
        settle_round_start(&mut managers, &pool, &catalog, &mut rng, context, &[]).unwrap();
    let (_, _, _, dealt) = deal_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut rng,
        context,
        started,
        round_start_limit,
    )
    .unwrap();
    assert!(dealt.is_empty());
    assert_eq!(managers.card.hand().len(), 9);
    assert_eq!(managers.card.deck_num(), 1);
    assert_eq!(managers.card.dealt_hand_limit_bonus(), 1);
}

#[test]
fn tutorial_chapter_episodes_skip_post_action_refill_while_story_episodes_run_it() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::global();
    let fight_for = |episode_id: i32| Fight {
        version: Some(7),
        episode_id: Some(episode_id),
        ..Default::default()
    };

    for tutorial_episode in [10001, 10002, 10003] {
        let fight = fight_for(tutorial_episode);
        assert!(
            !runs_post_action_refill(catalog, &fight),
            "tutorial chapter episode {tutorial_episode} should skip post-action refill"
        );
    }

    for non_tutorial_episode in [10101, 493701] {
        let fight = fight_for(non_tutorial_episode);
        assert!(
            runs_post_action_refill(catalog, &fight),
            "episode {non_tutorial_episode} should run post-action refill"
        );
    }
}
