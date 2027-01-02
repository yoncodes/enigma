use super::*;
use crate::engine::{
    fight::rules::{ATTACKER_SIDE_UID, DEFENDER_SIDE_UID, OwnedBattleSkill},
    runtime::{determinism::RoundDeterminism, drain},
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest},
        rule::{SetupStage, output::RuleOp},
        target::{TargetContext, TargetPool},
    },
};
use sonettobuf::{CardInfo, Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType};

fn fixture() -> Fight {
    let team = |uid, side| FightTeam {
        entitys: vec![FightEntityInfo {
            uid: Some(uid),
            model_id: Some(3023),
            team_type: Some(side),
            position: Some(1),
            current_hp: Some(1000),
            ..Default::default()
        }],
        ..Default::default()
    };
    Fight {
        battle_id: Some(77),
        version: Some(7),
        attacker: Some(team(10, 1)),
        defender: Some(team(-1, 2)),
        ..Default::default()
    }
}

fn setup_game(fight: Fight, skill_id: i32) -> BattleRuntime {
    let mut game = runtime(fight);
    game.extend_battle_rule_skills([OwnedBattleSkill {
        owner_uid: ATTACKER_SIDE_UID,
        skill_id,
    }]);
    game
}

fn setup_phase(
    game: &mut BattleRuntime,
    stage: SetupStage,
    priority: i32,
) -> Vec<sonettobuf::FightStep> {
    let pool = TargetPool::from_fight(&game.fight);
    let result = drain::run_setup_stage(
        &mut game.managers,
        &pool,
        &game.catalog,
        &mut RoundDeterminism::with_seed(421),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        stage,
        priority,
    )
    .unwrap();
    crate::engine::packet::timeline::project_test(&result.frames).unwrap()
}

#[test]
fn spellbox_extract_consumes_the_remaining_real_stock_for_each_burn_threshold() {
    let ids = [
        30230111, 30230112, 30230113, 30230121, 30230122, 30230123, 30290111,
    ];
    for (rule, count) in [(6220009, 2), (6220010, 1), (6220011, 1)] {
        for layers in [9, 10, 19, 20, 29, 30] {
            let mut fight = fixture();
            fight.attacker.as_mut().unwrap().entitys[0].buffs = vec![sonettobuf::BuffInfo {
                uid: Some(9),
                buff_id: Some(4150001),
                layer: Some(layers),
                from_uid: Some(-1),
                duration: Some(2),
                ..Default::default()
            }];
            let mut game = runtime(fight);
            game.extend_battle_rule_skills([OwnedBattleSkill {
                owner_uid: DEFENDER_SIDE_UID,
                skill_id: rule,
            }]);
            let stock: Vec<_> = ids
                .iter()
                .map(|&skill_id| CardInfo {
                    uid: Some(10),
                    skill_id: Some(skill_id),
                    ..Default::default()
                })
                .collect();
            game.managers.card.reset(vec![], stock, ids.len() as i32);
            let mut replay = game.clone();
            let steps = setup_phase(&mut game, SetupStage::CardSetup, 0);
            assert_eq!(steps, setup_phase(&mut replay, SetupStage::CardSetup, 0));
            assert_eq!(game.card_hand(), replay.card_hand());
            assert_eq!(
                game.managers.card.draw_pile(),
                replay.managers.card.draw_pile()
            );
            let expected = (layers / 10) as usize * count;
            let drawn = game
                .card_hand()
                .iter()
                .map(|card| card.skill_id.unwrap())
                .collect::<Vec<_>>();
            assert_eq!(drawn.len(), expected, "rule {rule} layers {layers}");
            if rule == 6220010 {
                assert_eq!(drawn, ids[..expected]);
            }
            if rule == 6220011 {
                assert_eq!(
                    drawn,
                    ids.iter().rev().copied().take(expected).collect::<Vec<_>>()
                );
            }
            assert_eq!(game.managers.card.deck_num(), (ids.len() - expected) as i32);
            let mut all = drawn;
            all.extend(
                game.managers
                    .card
                    .draw_pile()
                    .iter()
                    .map(|c| c.skill_id.unwrap()),
            );
            all.sort_unstable();
            assert_eq!(all, ids);
            if expected > 0 {
                let mut effects = Vec::new();
                crate::test_support::effects(&steps, &mut effects);
                let last = effects
                    .iter()
                    .rfind(|e| e.effect_type == Some(EffectType::Carddecknum as i32))
                    .unwrap();
                assert_eq!(last.effect_num, Some(game.managers.card.deck_num()));
                let push = effects
                    .iter()
                    .rfind(|e| e.effect_type == Some(EffectType::Cardspush as i32))
                    .unwrap();
                assert_eq!(push.card_info_list.len(), expected);
            }
        }
    }
}

#[test]
fn spellbox_extract_by_skill_only_draws_available_copies_and_spends_the_pending_marker() {
    for (rule, first, second, second_count) in [
        (6230208, 6230222, 6230221, 1),
        (6230209, 6230223, 6230224, 2),
    ] {
        let mut fight = fixture();
        fight.attacker.as_mut().unwrap().entitys[0].passive_skill = vec![rule];
        let mut game = runtime(fight);
        let card = |skill_id| CardInfo {
            uid: Some(0),
            skill_id: Some(skill_id),
            ..Default::default()
        };
        let stock = [second, 760011, first, second, first, first].map(card);
        game.managers.card.reset(vec![], stock.to_vec(), 6);
        setup_phase(&mut game, SetupStage::CardSetup, 0);
        assert!(game.card_hand().is_empty());
        game.managers
            .buff
            .add(&game.managers.hp, 10, 10, 6230701, 0)
            .unwrap();
        let mut replay = game.clone();
        assert_eq!(
            setup_phase(&mut game, SetupStage::CardSetup, 0),
            setup_phase(&mut replay, SetupStage::CardSetup, 0)
        );
        let mut expected = vec![card(first), card(first)];
        expected.extend(vec![card(second); second_count]);
        assert_eq!(game.card_hand(), expected);
        assert_eq!(game.managers.card.deck_num(), 6 - expected.len() as i32);
        assert!(!game.managers.buff.has_buff_id(10, 6230701));
        setup_phase(&mut game, SetupStage::CardSetup, 0);
        assert_eq!(game.card_hand(), expected);
    }
}

#[test]
fn spellbox_extract_by_skill_leaves_non_matches_and_does_not_create_missing_copies() {
    let mut fight = fixture();
    fight.attacker.as_mut().unwrap().entitys[0].passive_skill = vec![6230208];
    let mut game = runtime(fight);
    let card = |id| CardInfo {
        uid: Some(0),
        skill_id: Some(id),
        ..Default::default()
    };
    game.managers
        .card
        .reset(vec![], vec![card(760011), card(6230222)], 2);
    game.managers
        .buff
        .add(&game.managers.hp, 10, 10, 6230701, 0)
        .unwrap();
    setup_phase(&mut game, SetupStage::CardSetup, 0);
    assert_eq!(game.card_hand(), [card(6230222)]);
    assert_eq!(game.managers.card.draw_pile(), [card(760011)]);
    assert_eq!(game.managers.card.deck_num(), 1);
    assert!(!game.managers.buff.has_buff_id(10, 6230701));
}

#[test]
fn spellbox_extract_after_round_start_preserves_original_cards_and_device_weights() {
    let mut game = setup_game(fixture(), 6230202);
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    game.managers.card.reset(
        vec![card(30230111)],
        vec![card(31446062), card(30230121)],
        1,
    );
    setup_phase(&mut game, SetupStage::AfterRoundStart, 0);
    assert_eq!(game.card_hand(), [card(30230111), card(30230121)]);
    assert_eq!(game.managers.card.draw_pile(), [card(31446062)]);
    assert_eq!(game.managers.card.deck_num(), 0);
    let steps = setup_phase(&mut game, SetupStage::AfterRoundStart, 0);
    let mut effects = Vec::new();
    crate::test_support::effects(&steps, &mut effects);
    assert!(
        !effects
            .iter()
            .any(|e| e.effect_type == Some(EffectType::Cardspush as i32))
    );
    assert_eq!(game.managers.card.draw_pile(), [card(31446062)]);
}

#[test]
fn spellbox_deletion_uses_the_remaining_stock_and_preserves_hand_and_replay() {
    let stock = [30230111, 30230112, 30230121, 30230122, 30230113];
    let card = |skill_id| CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        temp_card: Some(false),
        ..Default::default()
    };
    for (rule, size, removed) in [
        (6220005, 5, 2),
        (6220006, 5, 3),
        (6220007, 5, 3),
        (6220008, 5, 5),
        (6220006, 1, 1),
        (6220007, 0, 0),
    ] {
        let mut game = setup_game(fixture(), rule);
        let original = stock[..size].iter().copied().map(card).collect::<Vec<_>>();
        let hand = vec![card(30230131)];
        game.managers
            .card
            .reset(hand.clone(), original.clone(), size as i32);
        let mut replay = game.clone();
        let steps = setup_phase(&mut game, SetupStage::RoundStartLate, 0);
        assert_eq!(
            steps,
            setup_phase(&mut replay, SetupStage::RoundStartLate, 0)
        );
        let remaining = game.managers.card.draw_pile();
        assert_eq!(remaining, replay.managers.card.draw_pile());
        assert_eq!(game.card_hand(), hand);
        assert_eq!(
            game.managers.card.deck_num(),
            (size - removed) as i32,
            "rule {rule}"
        );
        assert_eq!(remaining.len(), size - removed);
        match rule {
            6220006 => assert_eq!(remaining, &original[removed..]),
            6220007 => assert_eq!(remaining, &original[..size - removed]),
            _ => {}
        }
        let mut effects = Vec::new();
        crate::test_support::effects(&steps, &mut effects);
        let deleted: Vec<_> = effects
            .iter()
            .filter(|e| e.effect_type == Some(EffectType::Carddeckdelete as i32))
            .collect();
        assert_eq!(deleted.len(), usize::from(removed > 0));
        if let Some(effect) = deleted.first() {
            assert_eq!(effect.card_info_list.len(), removed);
            let mut all: Vec<_> = remaining
                .iter()
                .chain(&effect.card_info_list)
                .map(|c| c.skill_id.unwrap())
                .collect();
            all.sort_unstable();
            let mut expected = stock[..size].to_vec();
            expected.sort_unstable();
            assert_eq!(all, expected);
        }
    }
}

#[test]
fn spellbox_deletion_second_round_uses_the_enemy_stock_once_and_excludes_device_weights() {
    use crate::engine::skill::rule::setup_priority::ROUND_START_INTERVAL;

    let mut fight = fixture();
    fight.defender.as_mut().unwrap().entitys[0].passive_skill = vec![6220022];
    let mut game = runtime(fight);
    let device = CardInfo {
        uid: Some(10),
        hero_id: Some(3145),
        skill_id: Some(31446062),
        ..Default::default()
    };
    let mut stock = vec![
        CardInfo {
            uid: Some(10),
            skill_id: Some(30230111),
            ..Default::default()
        };
        3
    ];
    stock.insert(1, device.clone());
    game.managers.card.reset(vec![], stock, 3);
    for _ in 0..2 {
        setup_phase(&mut game, SetupStage::RoundStartLate, ROUND_START_INTERVAL);
        assert_eq!(game.managers.card.deck_num(), 1);
        assert_eq!(game.managers.card.draw_pile().len(), 2);
        assert!(game.managers.card.draw_pile().contains(&device));
    }
}

#[test]
fn spellbox_deletion_routes_enemy_actions_and_player_reactions_to_the_affected_team() {
    use crate::engine::skill::action::SkillTarget;
    for (source, owner, passive, expected_stock) in [
        (-1, 10, 34250050, 5),
        (-1, -1, 34250120, 4),
        (10, 10, 34250120, 6),
        (10, 10, 98763112, 1),
    ] {
        let mut fight = fixture();
        for team in [&mut fight.attacker, &mut fight.defender] {
            let unit = &mut team.as_mut().unwrap().entitys[0];
            unit.attr = Some(sonettobuf::HeroAttribute {
                hp: Some(1_000),
                attack: Some(100),
                ..Default::default()
            });
            if unit.uid == Some(source) {
                unit.skill_group1 = vec![30230111];
            }
            if unit.uid == Some(owner) {
                unit.passive_skill = vec![passive];
            }
        }
        let mut game = runtime(fight);
        let pool = TargetPool::from_fight(&game.fight);
        let stock = vec![
            CardInfo {
                uid: Some(10),
                skill_id: Some(30230111),
                ..Default::default()
            };
            6
        ];
        game.managers.card.reset(vec![], stock, 6);
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: source,
            skill_id: 30230111,
        });
        cast.mode = SkillExecutionMode::Active;
        cast.target = SkillTarget::Explicit(if source == 10 { -1 } else { 10 });
        drain::run(
            &mut game.managers,
            &pool,
            &game.catalog,
            &mut RoundDeterminism::with_seed(421),
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
            [RuleOp::Skill(cast)],
        )
        .unwrap();
        assert_eq!(
            game.managers.card.deck_num(),
            expected_stock,
            "source {source} passive {passive}"
        );
        assert_eq!(
            game.managers.card.draw_pile().len(),
            expected_stock as usize
        );
    }
}

#[test]
fn spellbox_deletion_checks_the_rank_of_the_completed_action() {
    use crate::engine::skill::action::SkillTarget;
    for (skill, expected_stock) in [(30230111, 1), (30230112, 6), (30230113, 6)] {
        let mut fight = fixture();
        let caster = &mut fight.attacker.as_mut().unwrap().entitys[0];
        caster.passive_skill = vec![34250040];
        caster.skill_group1 = vec![30230111, 30230112, 30230113];
        caster.attr = Some(sonettobuf::HeroAttribute {
            attack: Some(100),
            hp: Some(1000),
            ..Default::default()
        });
        let mut game = runtime(fight);
        let pool = TargetPool::from_fight(&game.fight);
        let draw_pile = vec![
            CardInfo {
                uid: Some(10),
                skill_id: Some(30230111),
                ..Default::default()
            };
            6
        ];
        game.managers.card.reset(vec![], draw_pile, 6);
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: skill,
        });
        cast.mode = SkillExecutionMode::Active;
        cast.target = SkillTarget::Explicit(-1);
        drain::run(
            &mut game.managers,
            &pool,
            &game.catalog,
            &mut RoundDeterminism::with_seed(421),
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
            [RuleOp::Skill(cast)],
        )
        .unwrap();
        assert_eq!(
            game.managers.card.deck_num(),
            expected_stock,
            "skill {skill}"
        );
    }
}

#[test]
fn spellbox_same_batch_deletes_replan_after_extraction_or_deletion() {
    use crate::engine::skill::action::SkillModifiers;
    use crate::engine::skill::{
        behavior::{self, BehaviorOpContext},
        effect::ParsedBehavior,
    };
    let card = |id| CardInfo {
        uid: Some(10),
        skill_id: Some(id),
        temp_card: Some(false),
        ..Default::default()
    };
    for (opcode, name) in [(60097, "CardDeckExtract"), (60098, "CardDeckDelete")] {
        let mut game = setup_game(fixture(), 6220005);
        let stock = vec![card(30230111), card(30230112), card(30230113)];
        game.managers.card.reset(vec![], stock.clone(), 4);
        let pool = TargetPool::from_fight(&game.fight);
        let mut rng = RoundDeterminism::with_seed(421);
        let mut ops = Vec::new();
        for (id, kind) in [
            (opcode, name),
            (60098, "CardDeckDelete"),
            (60098, "CardDeckDelete"),
            (60098, "CardDeckDelete"),
        ] {
            ops.extend(
                behavior::rule_ops(
                    BehaviorOpContext {
                        source_uid: 10,
                        source_team: 1,
                        target_uid: 10,
                        active_skill_id: 6220005,
                        transfer_count: 1,
                        event: None,
                        managers: &game.managers,
                        pool: &pool,
                        determinism: &mut rng,
                        modifiers: &mut SkillModifiers::default(),
                        target: &mut TargetContext::default(),
                    },
                    &ParsedBehavior::new(id, kind, vec![2, 1]),
                )
                .unwrap(),
            );
        }
        drain::run(
            &mut game.managers,
            &pool,
            &game.catalog,
            &mut rng,
            TargetContext::default(),
            ops,
        )
        .unwrap();
        assert!(game.managers.card.draw_pile().is_empty());
        if opcode == 60097 {
            assert_eq!(game.card_hand(), &stock[2..]);
        } else {
            assert!(game.card_hand().is_empty());
        }
    }
}
