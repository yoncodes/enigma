use super::*;
use sonettobuf::{ActEffect, CardEnchant};

#[test]
fn opening_enchant_requires_one_complete_known_selection() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [222103], []);
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        enchants: vec![CardEnchant {
            enchant_id: Some(10006),
            duration: Some(-1),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut round = FightRound {
        team_a_cards1: vec![card(10, 31260121), card(11, 31200114), card(12, 308801211)],
        fight_step: vec![FightStep {
            act_id: Some(222103),
            from_id: Some(0),
            act_effect: vec![ActEffect {
                effect_type: Some(EffectType::Cardeffectchange as i32),
                reserve_str: Some("2#1".to_owned()),
                team_type: Some(1),
                card_info_list: vec![card(11, 31200114), card(10, 31260121)],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(
        choices(&catalog, &round),
        [HandEnchantChoice {
            action: SkillRequest {
                source_uid: 0,
                skill_id: 222103
            },
            cards: vec![
                HandEnchantCard {
                    index: 1,
                    uid: 11,
                    skill_id: 31200114
                },
                HandEnchantCard {
                    index: 0,
                    uid: 10,
                    skill_id: 31260121
                },
            ],
        }],
    );
    let same = round.fight_step[0].clone();
    round.fight_step.push(same);
    assert!(choices(&catalog, &round).is_empty());
    round.fight_step.pop();
    round.team_a_cards1.swap(0, 1);
    assert!(choices(&catalog, &round).is_empty());
}

#[test]
fn remove_buff_to_enchant_choices_extracts_observed_card_indices() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31421151], []);
    let steps = vec![FightStep {
        act_id: Some(0),
        act_effect: vec![ActEffect {
            fight_step: Some(FightStep {
                act_id: Some(31421151),
                from_id: Some(10),
                act_effect: vec![ActEffect {
                    effect_type: Some(EffectType::Cardeffectchange as i32),
                    reserve_str: Some("3#7".to_owned()),
                    team_type: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    }];

    assert_eq!(
        remove_buff_to_enchant_choices(&catalog, &steps),
        vec![
            HandCardChoice {
                skill_id: 31421151,
                opcode: 60_285,
                hand_index: 2,
            },
            HandCardChoice {
                skill_id: 31421151,
                opcode: 60_285,
                hand_index: 6,
            },
        ]
    );
}
