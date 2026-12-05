use super::*;
use crate::engine::manager::{card::CardOpType, eureka::PowerType};
use sonettobuf::{AssistBossInfo, AssistBossSkillInfo, PowerInfo, effect_type_enum::EffectType};

#[test]
fn selected_assist_skill_spends_energon_after_deploying_its_array() {
    let fight = |power| Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                team_type: Some(1),
                ..Default::default()
            }],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-2),
                model_id: Some(5),
                current_hp: Some(1_000),
                team_type: Some(1),
                power_infos: vec![PowerInfo {
                    power_id: Some(PowerType::AssistBoss.id()),
                    num: Some(power),
                    max: Some(5),
                }],
                ..Default::default()
            }),
            assist_boss_info: Some(AssistBossInfo {
                skills: vec![AssistBossSkillInfo {
                    skill_id: Some(1251001),
                    need_power: Some(3),
                    power_low: Some(0),
                    power_high: Some(5),
                }],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1_000),
                team_type: Some(2),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let request = BeginRoundRequest {
        opers: vec![BeginRoundOper {
            oper_type: Some(CardOpType::AssistBoss.id()),
            param1: Some(1251001),
            to_id: Some(-2),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut active = runtime(fight(3));
    let round = active.advance_round(request.clone()).unwrap();
    let cast = round
        .fight_step
        .iter()
        .find(|step| step.act_id == Some(1251001))
        .expect("selected assist cast");
    let array = cast
        .act_effect
        .iter()
        .position(|effect| effect.effect_type == Some(EffectType::Magiccircleadd as i32))
        .expect("array deployed");
    let debits = cast
        .act_effect
        .iter()
        .enumerate()
        .filter(|(_, effect)| effect.effect_type == Some(EffectType::Powerchange as i32))
        .map(|(index, effect)| (index, effect.target_id, effect.effect_num))
        .collect::<Vec<_>>();
    assert_eq!(debits, vec![(array + 1, Some(-2), Some(-3))]);
    assert_eq!(
        active
            .managers
            .eureka
            .get(-2, PowerType::AssistBoss.id())
            .current,
        0
    );

    let mut underfilled = runtime(fight(2));
    assert!(
        underfilled
            .advance_round(request)
            .unwrap_err()
            .contains("InsufficientAssistBossPower")
    );
}
