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
