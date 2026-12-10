use super::*;
use sonettobuf::{ActEffect, FightExPointInfo};

fn nested(step: FightStep) -> ActEffect {
    ActEffect {
        fight_step: Some(step),
        ..Default::default()
    }
}

#[test]
fn a_wrapped_empty_cast_passes_its_source_and_fails_the_rest() {
    let cast = FightStep {
        from_id: Some(11),
        to_id: Some(11),
        act_id: Some(103335020),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_effect: vec![nested(FightStep {
                act_effect: vec![nested(cast)],
                ..Default::default()
            })],
            ..Default::default()
        }],
        ex_point_info: [11, 12]
            .into_iter()
            .map(|uid| FightExPointInfo {
                uid: Some(uid),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };

    let rolls = observed_choices(&[(103335020, 10221061)], &round)
        .into_iter()
        .map(|choice| (choice.source_uid, choice.roll))
        .collect::<Vec<_>>();

    assert_eq!(rolls, vec![(11, PASS), (12, FAIL)]);
}
