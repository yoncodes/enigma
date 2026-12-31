use super::*;
use crate::engine::manager::card::{CardAddPrecast, selected_precast_card};
use sonettobuf::{ActEffect, FightStep, effect_type_enum::EffectType};

fn party(carrier: i32) -> Fight {
    let unit = |uid, pos, model, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(pos),
        model_id: Some(model),
        entity_type: Some(1),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1000),
            ..Default::default()
        }),
        ex_point: Some(0),
        ex_point_max: Some(5),
        ..Default::default()
    };
    let owner = FightEntityInfo {
        buffs: vec![BuffInfo {
            uid: Some(71),
            buff_id: Some(carrier),
            from_uid: Some(10),
            layer: Some(1),
            duration: Some(-1),
            ..Default::default()
        }],
        skill_group1: vec![31510111, 31510112, 31510113],
        ..unit(10, 1, 3151, 1)
    };
    let ally = FightEntityInfo {
        skill_group1: vec![30610111, 30610112, 30610113],
        ..unit(11, 2, 3061, 1)
    };
    Fight {
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![owner, ally],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 1, 1001, 2)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn card(managers: &mut BattleManagers, uid: i64, skill: i32) {
    managers
        .execute_card(CardCommand::AddSelectedPrecast(CardAddPrecast {
            origin: CARD_PLAY_ORIGIN,
            card: selected_precast_card(uid, if uid == 10 { 3151 } else { 3061 }, skill),
        }))
        .unwrap();
}

fn expire(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
) -> DrainResult {
    run(
        managers,
        pool,
        catalog,
        &mut RoundDeterminism::with_seed(421),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::ExpireTemporary {
                origin: CARD_PLAY_ORIGIN,
            },
        ))],
    )
    .unwrap()
}

fn effects(steps: &[FightStep], kind: EffectType) -> Vec<ActEffect> {
    let mut hits = Vec::new();
    for step in steps {
        for effect in &step.act_effect {
            if effect.effect_type == Some(kind as i32) {
                hits.push(effect.clone());
            }
            if let Some(child) = effect.fight_step.as_ref() {
                hits.extend(effects(std::slice::from_ref(child), kind));
            }
        }
    }
    hits
}

#[test]
fn refrigerator_tracks_expired_indices_and_returns_a_copy_to_its_original_owner_after_three_starts()
{
    let db = crate::test_support::game_data();
    for carrier in [31510141, 31510143, 115385001] {
        let fight = party(carrier);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(db, &fight);
        let mut managers = BattleManagers::seeded(&fight);
        card(&mut managers, 11, 30610111);
        let normal = CardInfo {
            uid: Some(11),
            skill_id: Some(30610113),
            ..Default::default()
        };
        managers.card.add_to_hand(normal.clone());
        card(&mut managers, 10, 31510113);
        card(&mut managers, 11, 30610112);
        expire(&mut managers, &pool, &catalog);
        assert_eq!(managers.ex_point.get(10), 0);
        managers.begin_round();
        let action = expire(&mut managers, &pool, &catalog);
        let packets = crate::engine::packet::timeline::project_test(&action.frames).unwrap();
        let removal = effects(&packets, EffectType::Cardremove);
        assert_eq!(removal.len(), 1);
        assert_eq!(removal[0].reserve_str.as_deref(), Some("1#3#4"));
        let meta: serde_json::Value =
            serde_json::from_str(removal[0].json_param.as_deref().unwrap()).unwrap();
        assert_eq!(meta["buffActActiveIds"], "10034#1,3");
        assert_eq!(managers.ex_point.get(10), 2);
        assert_eq!(managers.card.hand(), std::slice::from_ref(&normal));
        assert_eq!(managers.card.draw_pile().len(), 3);
        let mut replay = managers.clone();
        for round in 2..=5 {
            let advance = |managers: &mut BattleManagers| {
                if round > 2 {
                    managers.begin_round();
                }
                let result = run_round_start_card_event(
                    managers,
                    &pool,
                    &catalog,
                    &mut RoundDeterminism::with_seed(421),
                    TargetContext {
                        current_round: round,
                        ..Default::default()
                    },
                    &[10, 11],
                )
                .unwrap();
                crate::engine::packet::timeline::project_test(&result.frames).unwrap()
            };
            let live = advance(&mut managers);
            assert_eq!(live, advance(&mut replay));
            assert_eq!(managers.card, replay.card);
            let returned = effects(&live, EffectType::Addhandcard);
            assert_eq!(
                returned.len(),
                if round == 4 { 2 } else { 0 },
                "round {round}"
            );
            assert!(returned.iter().all(|e| e.reserve_id == Some(10034)));
        }
        let hand = managers.card.hand();
        assert_eq!(hand.len(), 3);
        assert_eq!(managers.card.normal_hand_len(), 1);
        assert!(!managers.card.has_stored_precasts(10, 71));
        for (returned, uid, skill) in [(&hand[1], 11, 30610112), (&hand[2], 10, 31510113)] {
            assert_eq!(
                (returned.uid, returned.skill_id, returned.temp_card),
                (Some(uid), Some(skill), Some(false))
            );
            let enchant = returned
                .enchants
                .iter()
                .find(|e| e.enchant_id == Some(10013))
                .unwrap();
            assert_eq!(enchant.duration, Some(3));
        }
    }
}

#[test]
fn refrigerator_ritual_releases_only_stored_cards_once_and_obeys_capacity() {
    let db = crate::test_support::game_data();
    for (carrier, capacity) in [(31510141, 4), (31510143, 6)] {
        for skill in [31510131, 31510133, 31510134, 31510135, 115385002] {
            let fight = party(carrier);
            let pool = TargetPool::from_fight(&fight);
            let catalog = SkillEffectCatalog::from_roots(db, [skill], [carrier]);
            let mut managers = BattleManagers::seeded(&fight);
            for _ in 0..4 {
                card(&mut managers, 10, 31510111);
                card(&mut managers, 11, 30610111);
                managers.begin_round();
                expire(&mut managers, &pool, &catalog);
            }
            assert_eq!(managers.ex_point.get(10), capacity.min(5));
            card(&mut managers, 10, 31510111);
            for count in [capacity, 0] {
                let mut cast: SkillInvocation = SkillRequest {
                    source_uid: 10,
                    skill_id: skill,
                }
                .into();
                cast.mode = SkillExecutionMode::Active;
                cast.target = SkillTarget::Explicit(-1);
                let result = run_action(
                    BattleAccess::new(
                        &mut managers,
                        &pool,
                        &catalog,
                        &mut RoundDeterminism::with_seed(421),
                        TargetContext::default(),
                    ),
                    [],
                    None,
                    cast,
                )
                .unwrap();
                let packets =
                    crate::engine::packet::timeline::project_test(&result.frames).unwrap();
                let returned = effects(&packets, EffectType::Addhandcard);
                assert_eq!(returned.len(), count as usize, "{carrier} {skill}");
                assert!(returned.iter().all(|e| e.reserve_id == Some(10034)));
                assert_eq!(managers.card.hand().len(), 1 + capacity as usize);
                assert_eq!(managers.card.hand()[0].temp_card, Some(true));
            }
        }
    }
}

fn start(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    round: i32,
) -> Vec<FightStep> {
    let result = run_round_start_card_event(
        managers,
        pool,
        catalog,
        &mut RoundDeterminism::with_seed(421),
        TargetContext {
            current_round: round,
            ..Default::default()
        },
        &[10, 11],
    )
    .unwrap();
    crate::engine::packet::timeline::project_test(&result.frames).unwrap()
}

#[test]
fn refrigerator_preparation_casts_all_six_ranks_then_returns_the_correct_portrait_group() {
    let db = crate::test_support::game_data();
    for (base, preparation) in [(31510111, 31510121), (31510114, 31510124)] {
        for rank in 0..3 {
            let skill_id = preparation + rank;
            let mut fight = party(31510141);
            let owner = &mut fight.attacker.as_mut().unwrap().entitys[0];
            owner.skill_group1 = (base..base + 3).collect();
            owner.skill_group2 = (preparation..preparation + 3).collect();
            let pool = TargetPool::from_fight(&fight);
            let catalog = SkillEffectCatalog::from_fight(db, &fight);
            let mut managers = BattleManagers::seeded(&fight);
            let mut cast: SkillInvocation = SkillRequest {
                source_uid: 10,
                skill_id,
            }
            .into();
            cast.mode = SkillExecutionMode::Active;
            cast.target = SkillTarget::Explicit(10);
            run_action(
                BattleAccess::new(
                    &mut managers,
                    &pool,
                    &catalog,
                    &mut RoundDeterminism::with_seed(421),
                    TargetContext {
                        current_round: 1,
                        ..Default::default()
                    },
                ),
                [],
                None,
                cast,
            )
            .unwrap();
            assert!(managers.buff.has_buff_id(10, skill_id));
            assert!(managers.card.hand().is_empty());
            start(&mut managers, &pool, &catalog, 2);
            assert_eq!(managers.card.hand().len(), 1, "{skill_id}");
            assert_eq!(managers.card.hand()[0].skill_id, Some(base + rank));
            assert_eq!(managers.card.hand()[0].temp_card, Some(true));
            managers.begin_round();
            let initial = managers.ex_point.get(10);
            expire(&mut managers, &pool, &catalog);
            assert_eq!(managers.ex_point.get(10), initial + 1);
            for round in 3..=5 {
                assert!(managers.card.hand().is_empty());
                start(&mut managers, &pool, &catalog, round);
                managers.begin_round();
            }
            let [returned] = managers.card.hand() else {
                panic!("{skill_id} should return one preserved copy")
            };
            assert_eq!(returned.skill_id, Some(base + (rank + 1).min(2)));
            assert_eq!(returned.temp_card, Some(false));
            assert_eq!(returned.enchants[0].enchant_id, Some(10013));
            expire(&mut managers, &pool, &catalog);
            assert_eq!(managers.ex_point.get(10), initial + 1);
        }
    }
}

#[test]
fn refrigerator_skips_consumed_composed_persisted_unowned_and_opposing_cards() {
    use crate::engine::manager::card::{CardPersistTemporary, CardPlay};
    let db = crate::test_support::game_data();
    let fight = party(31510141);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    let mut managers = BattleManagers::seeded(&fight);
    for uid in [10, 10, 11, 10, -1] {
        card(
            &mut managers,
            uid,
            if uid == 10 { 31510111 } else { 30610111 },
        );
    }
    managers.begin_round();
    managers
        .execute_card(CardCommand::ComposeAdjacent {
            origin: CARD_PLAY_ORIGIN,
        })
        .unwrap();
    assert_eq!(managers.card.hand()[0].skill_id, Some(31510112));
    managers
        .execute_card(CardCommand::Play(CardPlay {
            origin: CARD_PLAY_ORIGIN,
            hand_index: 1,
            target_uid: Some(-1),
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }))
        .unwrap();
    managers
        .execute_card(CardCommand::PersistTemporary(CardPersistTemporary {
            origin: CARD_PLAY_ORIGIN,
            indices: vec![1],
        }))
        .unwrap();
    managers.card.add_temp_card(31510111);
    let result = expire(&mut managers, &pool, &catalog);
    let packets = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let removed = effects(&packets, EffectType::Cardremove);
    assert_eq!(removed[0].reserve_str.as_deref(), Some("3#4"));
    assert_eq!(
        removed[0].json_param.as_deref(),
        Some(r#"{"buffActActiveIds":""}"#)
    );
    assert_eq!(managers.card.hand().len(), 2);
    assert_eq!(managers.ex_point.get(10), 0);
    assert!(!managers.card.has_stored_precasts(10, 71));
}

#[test]
fn refrigerator_round_requests_rebuild_storage_from_the_opening_and_reject_invalid_plays() {
    use crate::engine::{
        manager::card::{CardOpType, CardSetup},
        runtime::BattleRuntime,
    };
    use sonettobuf::{BeginRoundOper, BeginRoundRequest};
    let db = crate::test_support::game_data();
    let mut fight = party(31510141);
    let owner = &mut fight.attacker.as_mut().unwrap().entitys[0];
    owner.buffs.clear();
    owner.passive_skill = vec![31510141];
    owner.skill_group2 = vec![31510121, 31510122, 31510123];
    let new_game = || {
        let mut runtime = BattleRuntime::new(
            crate::catalog::BattleCatalog::new(db),
            fight.clone(),
            Default::default(),
        )
        .unwrap();
        runtime.determinism = RoundDeterminism::with_seed(421);
        runtime
            .build_start_steps(CardSetup {
                hand: vec![CardInfo {
                    uid: Some(10),
                    hero_id: Some(3151),
                    skill_id: Some(31510123),
                    temp_card: Some(false),
                    ..Default::default()
                }],
                draw_pile: vec![],
                deck_num: 0,
            })
            .unwrap();
        assert!(runtime.managers.buff.has_buff_id(10, 31510141));
        runtime
    };
    let play = |index| BeginRoundRequest {
        opers: vec![BeginRoundOper {
            oper_type: Some(CardOpType::PlayCard.id()),
            param1: Some(index),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut live = new_game();
    let mut replay = new_game();
    for step in 1..=5 {
        let request = if step == 1 {
            play(1)
        } else {
            BeginRoundRequest::default()
        };
        if step == 3 {
            let before = live.managers.card.clone();
            assert!(live.advance_round(play(999)).is_err());
            assert_eq!(live.managers.card, before);
        }
        let reply = live.advance_round(request.clone()).unwrap();
        assert_eq!(reply, replay.advance_round(request).unwrap());
        assert_eq!(live.reconnect_state(), replay.reconnect_state());
        assert_eq!(
            live.reconnect_card_info_push(),
            replay.reconnect_card_info_push()
        );
        let matches = live
            .card_hand()
            .iter()
            .filter(|c| c.uid == Some(10) && c.skill_id == Some(31510113))
            .collect::<Vec<_>>();
        // The original also enters the refill pile. Only the returned copy
        // carries Preserve, even when both instances have the same rank.
        let preserved = matches
            .iter()
            .filter(|card| card.enchants.iter().any(|e| e.enchant_id == Some(10013)))
            .collect::<Vec<_>>();
        assert_eq!(
            matches
                .iter()
                .filter(|card| card.temp_card == Some(true))
                .count(),
            usize::from(step == 1)
        );
        assert_eq!(preserved.len(), usize::from(step >= 4), "step {step}");
        if step >= 4 {
            assert_eq!(preserved[0].temp_card, Some(false));
            assert_eq!(preserved[0].enchants[0].duration, Some(7 - step));
        }
        let adds = effects(&reply.next_round_begin_step, EffectType::Addhandcard);
        assert_eq!(
            adds.iter().filter(|e| e.reserve_id == Some(10034)).count(),
            usize::from(step == 4)
        );
    }
}

#[test]
fn refrigerator_holds_through_wave_change_and_does_not_release_departed_owners() {
    use crate::engine::manager::card::CardRemoveOwner;
    let db = crate::test_support::game_data();
    let mut fight = party(31510141);
    fight.battle_id = Some(2514);
    fight.cur_wave = Some(1);
    let mut managers = BattleManagers::seeded(&fight);
    card(&mut managers, 11, 30610111);
    card(&mut managers, 10, 31510111);
    managers.begin_round();
    expire(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &SkillEffectCatalog::from_fight(db, &fight),
    );
    assert!(managers.advance_wave(&mut fight, 2).unwrap().is_some());
    assert_eq!(fight.cur_wave, Some(2));
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    for (removed, expected) in [(0, 2), (10, 0), (11, 1)] {
        let mut current = managers.clone();
        if removed != 0 {
            current
                .execute_card(CardCommand::RemoveOwner(CardRemoveOwner {
                    origin: CARD_PLAY_ORIGIN,
                    owner_uid: removed,
                    team_type: 1,
                }))
                .unwrap();
        }
        for round in 2..=4 {
            let packets = start(&mut current, &pool, &catalog, round);
            let returned = effects(&packets, EffectType::Addhandcard);
            assert_eq!(
                returned.len(),
                if round == 4 { expected } else { 0 },
                "{round}, removed {removed}"
            );
            assert!(returned.iter().all(|e| e.target_id != Some(removed)));
            assert!(
                effects(
                    &start(&mut current, &pool, &catalog, round),
                    EffectType::Addhandcard
                )
                .is_empty()
            );
            current.begin_round();
        }
    }
}
