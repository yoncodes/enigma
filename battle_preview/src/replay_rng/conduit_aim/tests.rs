use sonettobuf::{ActEffect, FightHurtInfo};

use super::*;

#[test]
fn an_ambiguous_activation_prevents_importing_later_aims_for_its_slot() {
    let child = FightStep {
        act_type: Some(ActType::Device as i32),
        from_id: Some(10),
        to_id: Some(-3),
        card_index: Some(1),
        act_id: Some(100),
        act_effect: vec![ActEffect {
            target_id: Some(-3),
            hurt_info: Some(FightHurtInfo {
                from_uid: Some(10),
                damage_from_type: Some(DamageFromType::Skill as i32),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let valid = FightStep {
        act_type: Some(ActType::Device as i32),
        from_id: Some(10),
        to_id: Some(-3),
        card_index: Some(1),
        support_hero_id: Some(2),
        act_effect: vec![ActEffect {
            fight_step: Some(child),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut ambiguous = valid.clone();
    ambiguous
        .act_effect
        .extend(valid.act_effect.iter().cloned());
    let other_slot = FightStep {
        support_hero_id: Some(1),
        ..valid.clone()
    };
    let round = FightRound {
        fight_step: vec![ambiguous, valid, other_slot],
        ..Default::default()
    };

    let observed = choices(&round);
    assert_eq!(observed.len(), 1);
    assert_eq!(observed[0].slot.skill_position, 1);
    assert_eq!(observed[0].targets, [-3]);
}
