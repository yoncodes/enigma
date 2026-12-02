use sonettobuf::effect_type_enum::EffectType;

use super::*;
use crate::engine::manager::card::CARD_PLAY_ORIGIN;

#[test]
fn round_start_publishes_the_recycle_before_the_refill_count() {
    init_config();
    for version in [6, 7] {
        let unit = |uid, team_type| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team_type),
            position: Some(1),
            current_hp: Some(100),
            ..Default::default()
        };
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![unit(10, 1)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![unit(-1, 2)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let card = CardInfo {
            uid: Some(10),
            skill_id: Some(100),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: Vec::new(),
                draw_pile: vec![card.clone()],
                deck_num: 1,
            }))
            .unwrap();
        managers
            .execute_card(CardCommand::RefillOne(CardRefillOne {
                origin: CARD_PLAY_ORIGIN,
                card: card.clone(),
                stage: CardRefillStage::AfterActions,
                consume_draw_pile: true,
                consume_deck: true,
            }))
            .unwrap();
        managers
            .execute_card(CardCommand::Play(CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                choice: None,
                recorded_skill: None,
            }))
            .unwrap();
        assert_eq!(managers.card.deck_num(), 0);

        let (settlement, next_round, before, dealt) = run_round_start_after_ai_split(
            &mut managers,
            &TargetPool::from_fight(&fight),
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
            &[],
            1,
        )
        .unwrap();
        assert!(before.is_empty());
        assert_eq!(dealt, [card]);

        let counts = |result: DrainResult| {
            crate::engine::packet::timeline::project_test(&result.frames)
                .unwrap()
                .into_iter()
                .map(|step| {
                    step.act_effect
                        .into_iter()
                        .filter(|effect| effect.effect_type == Some(EffectType::Carddecknum as i32))
                        .map(|effect| effect.effect_num.unwrap())
                        .collect::<Vec<_>>()
                })
                .filter(|counts| !counts.is_empty())
                .collect::<Vec<_>>()
        };
        let settlement_counts = counts(settlement);
        let next_round_counts = counts(next_round);
        if version == 7 {
            assert_eq!(settlement_counts, [vec![1, 0]]);
            assert_eq!(next_round_counts, [vec![0]]);
        } else {
            assert_eq!(settlement_counts, [vec![0]]);
            assert_eq!(next_round_counts, [vec![1], vec![0]]);
        }
    }
}
