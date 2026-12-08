use sonettobuf::effect_type_enum::EffectType;

use super::*;
use crate::engine::{
    manager::card::CardOpeningDraw,
    runtime::schedule::refill::{OPENING_DRAW_ORIGIN, settle_opening_deal},
};

#[test]
fn opening_deal_settles_each_hand_before_counting_the_deck() {
    init_config();
    let hero = |uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        ex_skill: Some(900),
        skill_group1: vec![100, 101, 102],
        skill_group2: vec![200, 201],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![hero(10), hero(11)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        ..Default::default()
    };
    let other = CardInfo {
        skill_id: Some(200),
        ..card.clone()
    };
    let teammate = CardInfo {
        uid: Some(11),
        ..card.clone()
    };
    let point = (EffectType::Expointchange, 1);
    let compose = (EffectType::Cardscompose, 0);
    let count = |value| (EffectType::Carddecknum, value);
    for (hand, draw_pile, events, moxie_owners) in [
        (
            vec![card.clone(), card.clone()],
            vec![],
            vec![point, compose, count(9), count(9)],
            vec![10],
        ),
        (
            vec![card.clone(), card.clone(), teammate.clone(), teammate],
            vec![],
            vec![point, compose, point, compose, count(9), count(9)],
            vec![10, 11],
        ),
        (
            vec![card.clone(); 4],
            vec![],
            vec![
                point,
                compose,
                point,
                compose,
                point,
                compose,
                count(9),
                count(9),
            ],
            vec![10, 10, 10],
        ),
        (
            vec![card.clone()],
            vec![card.clone()],
            vec![count(9), point, compose, count(8)],
            vec![10],
        ),
        (
            vec![card.clone(), card.clone()],
            vec![other.clone()],
            vec![point, compose, count(9), count(8)],
            vec![10],
        ),
        (
            vec![card.clone(), other.clone()],
            vec![],
            vec![count(9), count(9)],
            vec![],
        ),
    ] {
        let mut managers = BattleManagers::seeded(&fight);
        let opening_cards = hand.iter().chain(&draw_pile).cloned().collect::<Vec<_>>();
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand,
                draw_pile: draw_pile.clone(),
                deck_num: 9,
            }))
            .unwrap();
        let draw = (!draw_pile.is_empty()).then_some(CardOpeningDraw {
            origin: OPENING_DRAW_ORIGIN,
            normal_deck_draws: draw_pile.len(),
            cards: draw_pile,
        });
        let (result, dealt_cards) = settle_opening_deal(
            BattleAccess::new(
                &mut managers,
                &pool,
                &SkillEffectCatalog::default(),
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            draw,
        )
        .unwrap();

        let frame = result
            .frames
            .iter()
            .find(|frame| {
                matches!(
                    &frame.owner,
                    FrameOwner::RoundPhase(RoundPhase::OpeningDeal)
                )
            })
            .unwrap();
        let projected =
            crate::engine::packet::timeline::project_test(std::slice::from_ref(frame)).unwrap();
        let effects = projected
            .iter()
            .flat_map(|step| &step.act_effect)
            .map(|effect| {
                (
                    EffectType::try_from(effect.effect_type.unwrap()).unwrap(),
                    effect.effect_num.unwrap_or_default(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(effects, events);
        let rewarded = projected
            .iter()
            .flat_map(|step| &step.act_effect)
            .filter(|effect| effect.effect_type == Some(EffectType::Expointchange as i32))
            .filter_map(|effect| effect.target_id)
            .collect::<Vec<_>>();
        assert_eq!(rewarded, moxie_owners);
        assert!(dealt_cards.starts_with(&opening_cards));
        assert!(
            managers
                .card
                .opening_deal()
                .unwrap()
                .starts_with(&opening_cards)
        );
        for uid in [10, 11] {
            let rewards = moxie_owners.iter().filter(|&&owner| uid == owner).count();
            assert_eq!(managers.ex_point.get(uid), i32::try_from(rewards).unwrap());
        }
    }
}
