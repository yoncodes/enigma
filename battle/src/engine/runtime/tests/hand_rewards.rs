use super::*;
use crate::engine::{
    fight::rules::{ATTACKER_SIDE_UID, DEFENDER_SIDE_UID, OwnedBattleSkill},
    manager::{card::CardSetup, indicator::IndicatorCommand},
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
fn special_hand_card_fifth_action_grants_the_reward_after_the_cast() {
    let mut fight = fixture();
    let caster = &mut fight.attacker.as_mut().unwrap().entitys[0];
    caster.passive_skill = vec![41400043];
    caster.skill_group1 = vec![30230111];
    caster.attr = Some(sonettobuf::HeroAttribute {
        attack: Some(100),
        hp: Some(1000),
        ..Default::default()
    });
    fight.defender.as_mut().unwrap().entitys[0].current_hp = Some(100_000);
    let mut game = setup_game(fight, 41400041);
    let pool = TargetPool::from_fight(&game.fight);
    let mut rng = RoundDeterminism::with_seed(421);
    for n in 1..=6 {
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: 30230111,
        });
        cast.mode = SkillExecutionMode::Active;
        cast.target = crate::engine::skill::action::SkillTarget::Explicit(-1);
        let result = drain::run(
            &mut game.managers,
            &pool,
            &game.catalog,
            &mut rng,
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
            [RuleOp::Skill(cast)],
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let mut effects = Vec::new();
        crate::test_support::effects(&steps, &mut effects);
        assert_eq!(game.managers.indicator.value(4140004), n % 5, "cast {n}");
        assert_eq!(game.card_hand().len(), usize::from(n >= 5));
        if n == 5 {
            let reward: Vec<_> = effects.iter().filter(|effect| matches!(effect.effect_type, Some(t) if t == EffectType::Indicatorchange as i32 || t == EffectType::Spcardadd as i32)).map(|effect|effect.effect_num.unwrap_or_default()).collect();
            assert_eq!(reward, [5, 41400042, 0]);
        }
    }
}

#[test]
fn special_hand_card_action_stars_redeem_only_the_counter_that_was_raised() {
    use crate::engine::skill::rule::output::BattleCommand;

    let mut game = setup_game(fixture(), 41400041);
    let pool = TargetPool::from_fight(&game.fight);
    let mut replay = game.clone();
    for (id, amount, stars, count) in [
        (4140004, 4, 4, 0),
        (3, 5, 4, 0),
        (4140004, 1, 0, 1),
        (4140004, 1, 1, 1),
    ] {
        let award = |game: &mut BattleRuntime| {
            let change = IndicatorCommand {
                indicator_id: id,
                amount,
                config_effect: 60016,
            };
            let result = drain::run(
                &mut game.managers,
                &pool,
                &game.catalog,
                &mut RoundDeterminism::with_seed(421),
                TargetContext {
                    current_round: 2,
                    ..Default::default()
                },
                [RuleOp::Command(BattleCommand::Indicator(change))],
            )
            .unwrap();
            crate::engine::packet::timeline::project_test(&result.frames).unwrap()
        };
        assert_eq!(award(&mut game), award(&mut replay));
        assert_eq!(game.managers.indicator.value(4140004), stars);
        assert_eq!(game.card_hand(), replay.card_hand());
        assert_eq!(game.card_hand().len(), count);
        assert!(
            game.card_hand()
                .iter()
                .all(|card| card.skill_id == Some(41400042))
        );
    }
    assert_eq!(game.managers.indicator.value(3), 5);
}

#[test]
fn special_hand_card_star_threshold_uses_the_configured_stage_and_clears_only_its_counter() {
    for (rule, indicator, threshold, card, stage, priority) in [
        (4120970, 3, 5, 4120971, SetupStage::RoundStartCondition, 101),
        (6180215, 6181, 5, 6180221, SetupStage::CardSetup, 0),
        (6180216, 6182, 3, 6180222, SetupStage::CardSetup, 0),
    ] {
        for amount in [threshold - 1, threshold, threshold + 1] {
            let mut fight = fixture();
            let ally = &mut fight.attacker.as_mut().unwrap().entitys[0];
            ally.ex_point = Some(0);
            ally.ex_point_max = Some(5);
            let mut game = setup_game(fight, rule);
            for (indicator_id, amount) in [(indicator, amount), (9000, 9)] {
                game.managers
                    .indicator
                    .add(IndicatorCommand {
                        indicator_id,
                        amount,
                        config_effect: 60016,
                    })
                    .unwrap();
            }
            setup_phase(&mut game, SetupStage::RoundStartCondition, 102);
            assert!(game.card_hand().is_empty());
            let mut replay = game.clone();
            let steps = setup_phase(&mut game, stage, priority);
            assert_eq!(steps, setup_phase(&mut replay, stage, priority));
            assert_eq!(game.card_hand(), replay.card_hand());
            let earned = amount >= threshold;
            let expected: Vec<_> = earned.then_some(Some(card)).into_iter().collect();
            assert_eq!(
                game.card_hand()
                    .iter()
                    .map(|c| c.skill_id)
                    .collect::<Vec<_>>(),
                expected,
                "rule {rule} stars {amount}"
            );
            assert_eq!(
                game.managers.ex_point.get(10),
                i32::from(earned && rule == 4120970)
            );
            assert_eq!(
                game.managers.indicator.value(indicator),
                if earned { 0 } else { amount }
            );
            assert_eq!(game.managers.indicator.value(9000), 9);
            setup_phase(&mut game, stage, priority);
            assert_eq!(game.card_hand().len(), usize::from(earned));
        }
    }
}

#[test]
fn special_hand_card_opening_rule_generates_each_configured_slot_once() {
    let db = crate::test_support::game_data();
    let mut game = runtime(fixture());
    game.extend_battle_rule_skills([OwnedBattleSkill {
        owner_uid: ATTACKER_SIDE_UID,
        skill_id: 420001045,
    }]);
    let initial = CardSetup {
        hand: vec![CardInfo {
            uid: Some(10),
            skill_id: Some(30230111),
            ..Default::default()
        }],
        draw_pile: vec![],
        deck_num: 0,
    };
    let mut replay = game.clone();
    let steps = game.build_start_steps(initial.clone()).unwrap();
    assert_eq!(steps, replay.build_start_steps(initial).unwrap());
    assert_eq!(game.card_hand(), replay.card_hand());
    assert_eq!(
        game.card_hand()
            .iter()
            .filter(|c| c.skill_id == Some(420001044))
            .count(),
        2
    );
    let mut effects = Vec::new();
    crate::test_support::effects(&steps, &mut effects);
    assert_eq!(
        effects
            .iter()
            .filter(|e| e.effect_type == Some(EffectType::Spcardadd as i32)
                && e.effect_num == Some(420001044))
            .count(),
        2
    );
    assert!(db.skill.get(420001044).is_some());
    assert!(game.catalog.get(420001044).is_some());
}

#[test]
fn special_hand_card_actions_project_permanent_unowned_cards_and_reject_bad_parameters() {
    let db = crate::test_support::game_data();
    for (source, team) in [
        (10, 1),
        (ATTACKER_SIDE_UID, 1),
        (-1, 2),
        (DEFENDER_SIDE_UID, 2),
    ] {
        let fight = fixture();
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_roots(db, [700701], []);
        let mut managers = BattleManagers::seeded(&fight);
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: source,
            skill_id: 700701,
        });
        cast.mode = SkillExecutionMode::Active;
        let result = drain::run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::with_seed(421),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            [RuleOp::Skill(cast)],
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let mut effects = Vec::new();
        crate::test_support::effects(&steps, &mut effects);
        assert!(
            !effects
                .iter()
                .any(|e| e.effect_type == Some(EffectType::Changetotempcard as i32))
        );
        if team == 1 {
            let hand = managers.card.hand();
            assert_eq!(hand.len(), 1);
            assert_eq!(
                (hand[0].uid, hand[0].skill_id, hand[0].temp_card),
                (Some(0), Some(760061), Some(false))
            );
            assert!(catalog.get(760061).is_some());
            let receipt = effects
                .iter()
                .find(|e| e.effect_type == Some(EffectType::Spcardadd as i32))
                .unwrap();
            assert_eq!(
                (receipt.team_type, receipt.effect_num, receipt.target_id),
                (Some(1), Some(760061), Some(source))
            );
        } else {
            assert!(managers.card.hand().is_empty());
            assert_eq!(managers.card.ai_hand_len(), 1);
            assert!(effects.iter().any(|effect| effect.effect_type
                == Some(EffectType::Spcardadd as i32)
                && effect.team_type == Some(2)
                && effect.effect_num == Some(760061)));
        }
    }
    for ids in [vec![], vec![-1], vec![0], vec![760061, 2]] {
        let behavior = crate::engine::skill::effect::ParsedBehavior::new(60006, "AddSpCard", ids);
        assert!(!crate::engine::skill::behavior::is_supported(&behavior));
    }
}

#[test]
fn special_hand_card_all_configured_skills_are_retained_by_the_catalog() {
    let db = crate::test_support::game_data();
    let mut count = 0;
    let mut ids = std::collections::BTreeSet::new();
    for effect in db.skill_effect.iter() {
        let row = serde_json::to_value(effect).unwrap();
        for slot in 1..=20 {
            let Some(id) = row[format!("behavior{slot}")]
                .as_str()
                .and_then(|raw| raw.strip_prefix("60006#"))
            else {
                continue;
            };
            let id = id.parse::<i32>().unwrap();
            assert!(db.skill.get(id).is_some());
            let behavior =
                crate::engine::skill::effect::ParsedBehavior::new(60006, "AddSpCard", vec![id]);
            assert!(crate::engine::skill::behavior::is_supported(&behavior));
            let definition = crate::engine::skill::behavior::registry::find(&behavior).unwrap();
            assert_eq!((definition.references)(&behavior).skills, [id]);
            count += 1;
            ids.insert(id);
        }
    }
    assert_eq!((count, ids.len()), (112, 87));
}
