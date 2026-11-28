use super::*;
use crate::engine::manager::card::{CardCommand, CardOpType};
use sonettobuf::BuffInfo;

#[test]
fn reduced_post_action_limit_still_deals_a_ready_exempt_ultimate() {
    let ultimate = 31370134;
    let fight = Fight {
        version: Some(7),
        cur_round: Some(1),
        max_round: Some(20),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3137),
                position: Some(1),
                current_hp: Some(10_000),
                ex_point: Some(4),
                ex_skill: Some(ultimate),
                skill_group1: vec![31370114, 31370115, 31370116],
                skill_group2: vec![31370181, 31370182, 31370183],
                buffs: [(31370171, -1), (31370133, 3)]
                    .into_iter()
                    .enumerate()
                    .map(|(index, (buff_id, duration))| BuffInfo {
                        uid: Some(20 + index as i64),
                        buff_id: Some(buff_id),
                        from_uid: Some(10),
                        duration: Some(duration),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1_000_000),
                position: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = |skill_id| CardInfo {
        uid: Some(10),
        hero_id: Some(3137),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    runtime
        .managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: [31370114, 31370181, 31370114, 31370181]
                .into_iter()
                .map(card)
                .collect(),
            draw_pile: vec![card(31370114)],
            deck_num: 1,
        }))
        .unwrap();

    let round = runtime
        .build_begin_round_from_schedule(&BeginRoundRequest {
            opers: vec![
                BeginRoundOper {
                    oper_type: Some(CardOpType::PlayCard.id()),
                    param1: Some(1),
                    to_id: Some(-1),
                    ..Default::default()
                };
                2
            ],
            ..Default::default()
        })
        .unwrap();

    assert_eq!(runtime.managers.ex_point.get(10), 5);
    assert_eq!(round.before_cards2.len(), 2);
    assert_eq!(round.team_a_cards2.len(), 1);
    assert_eq!(round.team_a_cards2[0].skill_id, Some(ultimate));
}
