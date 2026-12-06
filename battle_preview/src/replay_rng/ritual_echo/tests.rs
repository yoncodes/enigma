use super::*;
use sonettobuf::ActEffect;

#[test]
fn ritual_echo_imports_only_one_normal_ultimate_occurrence() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [108280075], []);
    let members = BTreeMap::from([
        (
            10,
            Member {
                team: 1,
                ultimate: 31460131,
            },
        ),
        (
            11,
            Member {
                team: 1,
                ultimate: 0,
            },
        ),
    ]);
    let body = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        to_id: Some(-1),
        act_id: Some(31460131),
        ..Default::default()
    };
    let mut cause = body.clone();
    cause.act_effect.push(ActEffect {
        fight_step: Some(FightStep {
            act_type: Some(ActType::Skill as i32),
            from_id: Some(10),
            to_id: Some(-1),
            act_id: Some(108280075),
            act_effect: vec![ActEffect {
                fight_step: Some(FightStep {
                    to_id: Some(11),
                    ..body.clone()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut round = FightRound {
        fight_step: vec![cause],
        ..Default::default()
    };
    assert_eq!(
        observed_choices(&catalog, &round, &members),
        vec![UltimateRepeatTargets {
            rule: SkillRequest {
                skill_id: 108280075,
                source_uid: 10
            },
            cause_skill_id: 31460131,
            candidates: vec![10, 11],
            selected: vec![11],
        }]
    );
    round.fight_step.push(body);
    assert!(observed_choices(&catalog, &round, &members).is_empty());
}
