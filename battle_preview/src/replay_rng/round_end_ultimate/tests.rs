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
        choices(&catalog, &round),
        vec![ConditionRandomChoice {
            skill_id: 103335190,
            source_uid: 11,
            opcode: 1022303,
            roll: 0,
        }]
    );
}
