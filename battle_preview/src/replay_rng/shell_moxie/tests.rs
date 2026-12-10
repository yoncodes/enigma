use super::*;
use sonettobuf::BuffInfo;

#[test]
fn shell_moxie_import_preserves_failed_and_successful_deployments() {
    crate::init_test_config();
    let shell = |buff_id, target_id, from_uid| ActEffect {
        effect_type: Some(EffectType::Buffupdate as i32),
        target_id: Some(target_id),
        buff: Some(BuffInfo {
            buff_id: Some(buff_id),
            from_uid: Some(from_uid),
            ..Default::default()
        }),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_effect: vec![
                // Retrieval updates the deployed shell before the stock and is not a roll.
                shell(31090112, -1, 20),
                shell(31090111, 20, -1),
                // Deployment updates the stock before the deployed shell and rolls once.
                shell(31090111, 20, -1),
                shell(31090112, -1, 20),
                shell(31090111, 20, -1),
                shell(31090112, -1, 20),
                ActEffect {
                    effect_type: Some(EffectType::Expointchange as i32),
                    target_id: Some(20),
                    effect_num: Some(1),
                    config_effect: Some(0),
                    ..Default::default()
                },
                shell(31090111, 20, -1),
                shell(31090112, -1, 20),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    assert_eq!(
        choices(config::configs::get(), &round),
        vec![false, true, false]
    );
}

#[test]
fn shell_overflow_credit_requires_the_adjacent_holder_frame() {
    crate::init_test_config();
    let shell = |buff_id, target_id, from_uid| ActEffect {
        effect_type: Some(EffectType::Buffupdate as i32),
        target_id: Some(target_id),
        buff: Some(BuffInfo {
            buff_id: Some(buff_id),
            from_uid: Some(from_uid),
            ..Default::default()
        }),
        ..Default::default()
    };
    let bank = |holder| ActEffect {
        effect_type: Some(EffectType::Fightstep as i32),
        fight_step: Some(FightStep {
            act_type: Some(ActType::Effect as i32),
            from_id: Some(holder),
            to_id: Some(holder),
            act_effect: vec![ActEffect {
                effect_type: Some(EffectType::Expointoverflowbank as i32),
                target_id: Some(holder),
                effect_num: Some(1),
                buff: Some(BuffInfo {
                    uid: Some(1066),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let deployment = [shell(31090111, 20, -1), shell(31090112, -1, 20)];
    let placeholder = ActEffect {
        effect_type: Some(EffectType::None as i32),
        target_id: Some(-1),
        ..Default::default()
    };
    let step = |tail: Vec<ActEffect>| FightStep {
        act_effect: deployment.iter().cloned().chain(tail).collect(),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![
            step(vec![placeholder, bank(20)]),
            step(vec![bank(21)]),
            step(vec![
                ActEffect {
                    effect_type: Some(EffectType::Buffdel as i32),
                    target_id: Some(-1),
                    ..Default::default()
                },
                bank(20),
            ]),
        ],
        ..Default::default()
    };

    assert_eq!(
        choices(config::configs::get(), &round),
        [true, false, false]
    );
}
