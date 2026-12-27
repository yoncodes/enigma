use sonettobuf::{ActEffect, BuffInfo};

use super::*;

fn device(source_uid: i64, skill_id: i32, reaction: Option<i32>) -> FightStep {
    let reaction = reaction.map(|reaction| ActEffect {
        fight_step: Some(FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(reaction),
            from_id: Some(source_uid),
            act_effect: vec![ActEffect {
                effect_type: Some(EffectType::Buffupdate as i32),
                target_id: Some(0),
                buff: Some(BuffInfo {
                    buff_id: Some(103370081),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    FightStep {
        act_type: Some(ActType::Device as i32),
        from_id: Some(source_uid),
        card_index: Some(1),
        act_effect: vec![ActEffect {
            fight_step: Some(FightStep {
                act_type: Some(ActType::Device as i32),
                act_id: Some(skill_id),
                from_id: Some(source_uid),
                card_index: Some(1),
                act_effect: reaction.into_iter().collect(),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn repeated_casts_record_their_rolls_in_order_and_skip_unique_casts() {
    let marks = [(103370088, 552203, 103370081)];
    let round = FightRound {
        fight_step: vec![
            device(4, 31450111, Some(103370088)),
            device(4, 31450131, Some(103370088)),
            device(4, 31450111, None),
        ],
        ..Default::default()
    };
    let slot = |_: i64, skill_id: i32, device: bool| {
        assert!(device);
        if skill_id == 31450131 { 3 } else { 1 }
    };

    let rolls = observed_choices(&marks, &round, slot)
        .into_iter()
        .map(|choice| {
            (
                choice.skill_id,
                choice.source_uid,
                choice.opcode,
                choice.roll,
            )
        })
        .collect::<Vec<_>>();

    assert_eq!(
        rolls,
        [(103370088, 4, 552203, PASS), (103370088, 4, 552203, FAIL),]
    );
}

#[test]
fn skill_id_chance_marks_record_pass_and_fail_rolls_for_matching_casts() {
    let cast = |skill_id: i32, triggered: bool| FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(skill_id),
        from_id: Some(-1),
        card_index: Some(5),
        act_effect: triggered
            .then(|| ActEffect {
                fight_step: Some(FightStep {
                    act_type: Some(ActType::Skill as i32),
                    act_id: Some(370002190),
                    from_id: Some(-1),
                    act_effect: vec![ActEffect {
                        effect_type: Some(EffectType::Buffadd as i32),
                        target_id: Some(-1),
                        buff: Some(BuffInfo {
                            buff_id: Some(370002190),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            })
            .into_iter()
            .collect(),
        ..Default::default()
    };
    let marks = [(370002190, 370001002, 552203, 370002190)];
    let round = FightRound {
        fight_step: vec![
            cast(370001002, true),
            cast(31160111, false),
            cast(370001002, false),
        ],
        ..Default::default()
    };

    let rolls = observed_skill_id_choices(&marks, &round)
        .into_iter()
        .map(|choice| {
            (
                choice.skill_id,
                choice.source_uid,
                choice.opcode,
                choice.roll,
            )
        })
        .collect::<Vec<_>>();

    assert_eq!(
        rolls,
        [(370002190, -1, 552203, PASS), (370002190, -1, 552203, FAIL)]
    );
}
