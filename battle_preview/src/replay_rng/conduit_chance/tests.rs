use sonettobuf::{ActEffect, BuffInfo};

use super::*;

#[test]
fn lucky_roll_requires_one_device_cast_with_its_own_grant() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [103377012], []);
    let device = FightStep {
        act_type: Some(ActType::Device as i32),
        from_id: Some(4),
        to_id: Some(8),
        card_index: Some(1),
        act_effect: vec![ActEffect {
            fight_step: Some(FightStep {
                act_type: Some(ActType::Device as i32),
                act_id: Some(31490111),
                from_id: Some(4),
                to_id: Some(8),
                card_index: Some(1),
                act_effect: vec![ActEffect {
                    fight_step: Some(FightStep {
                        act_type: Some(ActType::Skill as i32),
                        act_id: Some(103377012),
                        from_id: Some(4),
                        act_effect: vec![ActEffect {
                            effect_type: Some(EffectType::Buffadd as i32),
                            target_id: Some(4),
                            buff: Some(BuffInfo {
                                buff_id: Some(90011),
                                from_uid: Some(4),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut round = FightRound {
        fight_step: vec![device.clone()],
        ..Default::default()
    };
    let result = choices(&catalog, &round);
    assert_eq!(
        result,
        [ConduitConditionRoll {
            cast: SkillRequest {
                source_uid: 4,
                skill_id: 31490111
            },
            target_uid: 8,
            reaction: ConditionRandomChoice {
                skill_id: 103377012,
                source_uid: 4,
                opcode: 1022203,
                roll: 0
            },
        }]
    );

    let mut repeat = device.clone();
    let parent = repeat.act_effect[0].fight_step.as_mut().unwrap();
    parent.to_id = Some(9);
    parent.act_effect.clear();
    round.fight_step.push(repeat);
    assert!(choices(&catalog, &round).is_empty());

    let mut other_source = device;
    other_source.act_effect[0]
        .fight_step
        .as_mut()
        .unwrap()
        .act_effect[0]
        .fight_step
        .as_mut()
        .unwrap()
        .from_id = Some(5);
    round.fight_step = vec![other_source];
    assert!(choices(&catalog, &round).is_empty());
}
