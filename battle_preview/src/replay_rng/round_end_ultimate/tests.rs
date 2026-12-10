use super::*;
use sonettobuf::{ActEffect, FightExPointInfo, effect_type_enum::EffectType};

#[test]
fn round_end_ultimate_imports_only_a_unique_observed_caster() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [103335190], []);
    let cast = |source| FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(103335190),
        from_id: Some(source),
        to_id: Some(source),
        ..Default::default()
    };
    let nested = |step| ActEffect {
        effect_type: Some(EffectType::Fightstep as i32),
        fight_step: Some(step),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_effect: vec![nested(cast(11)), nested(cast(12)), nested(cast(12))],
            ..Default::default()
        }],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(13),
            ..Default::default()
        }],
        ..Default::default()
    };

    assert_eq!(
        outcomes(observed_casts(&catalog, &round)),
        vec![ConditionRandomChoice {
            skill_id: 103335190,
            source_uid: 11,
            opcode: 1022303,
            roll: 0,
        }]
    );
}

#[test]
fn round_end_ultimate_maps_only_a_witnessed_miss_to_999() {
    assert_eq!(
        outcomes(BTreeMap::from([((103335190, 11, 1022303), 0)])),
        vec![ConditionRandomChoice {
            skill_id: 103335190,
            source_uid: 11,
            opcode: 1022303,
            roll: 999,
        }]
    );
}

#[test]
fn absent_cast_requires_a_complete_round_and_a_witnessed_holder() {
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    crate::init_test_config();
    let holder_uid = 11;
    let ultimate = 31460131;
    let runtime = ReplayBattle::new(
        battle::catalog::BattleCatalog::new(config::configs::get()),
        Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(holder_uid),
                    current_hp: Some(1_000),
                    ex_skill: Some(ultimate),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        },
        Default::default(),
    )
    .unwrap();
    let mut round = FightRound {
        is_finish: Some(false),
        fight_step: vec![FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(ultimate),
            from_id: Some(holder_uid),
            card_index: Some(1),
            ..Default::default()
        }],
        next_round_begin_step: vec![FightStep::default()],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(holder_uid),
            current_hp: Some(1_000),
            ..Default::default()
        }],
        ..Default::default()
    };
    let witnessed = |round: &FightRound| closed_boundary::witnessed_owners(&runtime, round);
    assert_eq!(witnessed(&round), vec![holder_uid]);

    round.is_finish = Some(true);
    assert!(witnessed(&round).is_empty());
    round.is_finish = Some(false);
    round.fight_step[0].card_index = None;
    assert!(witnessed(&round).is_empty());
    round.fight_step[0].card_index = Some(1);
    round.fight_step[0].act_effect.push(ActEffect {
        effect_type: Some(EffectType::Changehero as i32),
        target_id: Some(holder_uid),
        ..Default::default()
    });
    assert!(witnessed(&round).is_empty());
}
