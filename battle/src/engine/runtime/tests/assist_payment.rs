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
                passive_skill: vec![1252009],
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
                cd_cfg: Some(4),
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
    let reaction = cast
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(1252009))
        })
        .expect("timed array talent activated");
    assert!(reaction < array);
    let debits = cast
        .act_effect
        .iter()
        .enumerate()
        .filter(|(_, effect)| effect.effect_type == Some(EffectType::Powerchange as i32))
        .map(|(index, effect)| (index, effect.target_id, effect.effect_num))
        .collect::<Vec<_>>();
    assert_eq!(debits, vec![(array + 1, Some(-2), Some(-3))]);
    let cooldowns = |round: &sonettobuf::FightRound| {
        round
            .fight_step
            .iter()
            .flat_map(|step| &step.act_effect)
            .filter(|effect| effect.effect_type == Some(EffectType::Assistbossskillcd as i32))
            .map(|effect| effect.effect_num.unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(cast.act_effect[array + 2].effect_num, Some(4));
    assert_eq!(cooldowns(&round), vec![4, 3]);
    assert_eq!(active.managers.assist_cooldown.remaining(), 3);
    assert_eq!(
        active
            .managers
            .eureka
            .get(-2, PowerType::AssistBoss.id())
            .current,
        0
    );

    active
        .managers
        .eureka
        .set(-2, PowerType::AssistBoss.id(), 3);
    assert!(
        active
            .advance_round(request.clone())
            .unwrap_err()
            .contains("AssistBossCoolingDown")
    );
    assert_eq!(active.managers.assist_cooldown.remaining(), 3);
    for remaining in [2, 1, 0] {
        let round = active.advance_round(BeginRoundRequest::default()).unwrap();
        assert_eq!(cooldowns(&round), vec![remaining]);
        assert_eq!(active.managers.assist_cooldown.remaining(), remaining);
    }

    let mut underfilled = runtime(fight(2));
    assert!(
        underfilled
            .advance_round(request)
            .unwrap_err()
            .contains("InsufficientAssistBossPower")
    );
}

#[test]
fn authored_after_hit_assist_cost_is_paid_after_the_opening_buff() {
    let fight = Fight {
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
                    num: Some(5),
                    max: Some(5),
                }],
                ..Default::default()
            }),
            assist_boss_info: Some(AssistBossInfo {
                skills: vec![AssistBossSkillInfo {
                    skill_id: Some(104335012),
                    need_power: Some(5),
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
    let mut active = runtime(fight);
    let round = active
        .advance_round(BeginRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(CardOpType::AssistBoss.id()),
                param1: Some(104335012),
                to_id: Some(-2),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();
    let cast = round
        .fight_step
        .iter()
        .find(|step| step.act_id == Some(104335012))
        .expect("assist cast");
    let effects = cast
        .act_effect
        .iter()
        .filter(|effect| effect.fight_step.is_none())
        .map(|effect| (effect.effect_type, effect.effect_num))
        .collect::<Vec<_>>();
    assert_eq!(
        effects,
        vec![
            (Some(EffectType::Buffadd as i32), Some(104335006)),
            (Some(EffectType::Powerchange as i32), Some(-5)),
        ]
    );
    assert_eq!(
        active
            .managers
            .eureka
            .get(-2, PowerType::AssistBoss.id())
            .current,
        0
    );
}

#[test]
fn non_authored_assist_boss_cost_settles_after_before_action_passives() {
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                team_type: Some(1),
                ..Default::default()
            }],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                model_id: Some(123),
                passive_skill: vec![12310015, 12720032],
                current_hp: Some(1_000),
                team_type: Some(1),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    defense: Some(100),
                    mdefense: Some(100),
                    technic: Some(100),
                    ..Default::default()
                }),
                power_infos: vec![PowerInfo {
                    power_id: Some(PowerType::AssistBoss.id()),
                    num: Some(70),
                    max: Some(100),
                }],
                ..Default::default()
            }),
            assist_boss_info: Some(AssistBossInfo {
                skills: vec![AssistBossSkillInfo {
                    skill_id: Some(12310012),
                    need_power: Some(50),
                    power_low: Some(50),
                    power_high: Some(99),
                }],
                cd_cfg: Some(3),
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                current_hp: Some(10_000),
                team_type: Some(2),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(100),
                    defense: Some(100),
                    mdefense: Some(100),
                    technic: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut active = runtime(fight);
    let round = active
        .advance_round(BeginRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(CardOpType::AssistBoss.id()),
                param1: Some(12310012),
                to_id: Some(-2),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();
    let cast = round
        .fight_step
        .iter()
        .find(|step| step.act_id == Some(12310012))
        .expect("assist cast");
    let before_action = cast
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(12720032))
        })
        .expect("before-action passive 12720032");
    let power_spend = cast
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type == Some(EffectType::Powerchange as i32)
                && effect.effect_num == Some(-50)
        })
        .expect("power spend -50");
    let cooldown = cast
        .act_effect
        .iter()
        .position(|effect| effect.effect_type == Some(EffectType::Assistbossskillcd as i32))
        .expect("assist boss cooldown");
    let damage = cast
        .act_effect
        .iter()
        .position(|effect| {
            matches!(
                effect.effect_type,
                Some(t) if t == EffectType::Damage as i32 || t == EffectType::Crit as i32
            )
        })
        .expect("skill damage");
    assert!(before_action < power_spend);
    assert!(power_spend < cooldown);
    assert!(cooldown < damage);
}
