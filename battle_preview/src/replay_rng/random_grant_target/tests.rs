use sonettobuf::BuffInfo;

use super::{super::skill_target_choices, *};

#[test]
fn random_grant_target_reads_one_direct_refresh_from_its_own_cast() {
    use sonettobuf::{ActEffect, effect_type_enum::EffectType, fight_step::ActType};

    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [3180480], []);
    let cast = |source, target| FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(3180480),
        from_id: Some(source),
        to_id: Some(source),
        act_effect: vec![ActEffect {
            effect_type: Some(EffectType::Buffupdate as i32),
            target_id: Some(target),
            buff: Some(BuffInfo {
                buff_id: Some(3180001),
                from_uid: Some(-4),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut round = FightRound {
        fight_step: vec![cast(-5, -1), cast(-6, 11)],
        ..Default::default()
    };
    let targets = |round: &FightRound| {
        skill_target_choices(&catalog, round)
            .into_iter()
            .map(|choice| {
                (
                    choice.skill_id,
                    choice.source_uid,
                    choice.target_code,
                    choice.targets,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        targets(&round),
        [(3180480, -6, 206, vec![11]), (3180480, -5, 206, vec![-1])]
    );

    let mut ambiguous = cast(-5, 11);
    ambiguous.act_effect.clear();
    round.fight_step.insert(0, ambiguous);
    assert_eq!(targets(&round), [(3180480, -6, 206, vec![11])]);
}

#[test]
fn random_grant_target_ignores_a_roll_shared_with_the_condition_target() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [4120995], []);
    let skill = catalog.get(4120995).unwrap();
    let [slot] = skill.slots.as_slice() else {
        panic!("expected one grant slot");
    };
    assert_eq!(slot.condition_target.code, slot.target.code);
    let step = FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(4120995),
        from_id: Some(-5),
        ..Default::default()
    };
    assert!(grant(&catalog, &step).is_none());
}

#[test]
fn random_grant_target_ignores_a_direct_same_buff_replacement() {
    use sonettobuf::ActEffect;

    let buff_change = |kind| ActEffect {
        effect_type: Some(kind as i32),
        target_id: Some(-1),
        buff: Some(BuffInfo {
            buff_id: Some(3180001),
            from_uid: Some(-5),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut step = FightStep {
        act_effect: vec![buff_change(EffectType::Buffadd)],
        ..Default::default()
    };
    assert_eq!(direct_target(&step, -5, 3180001), Some(-1));

    step.act_effect.insert(0, buff_change(EffectType::Buffdel));
    assert_eq!(direct_target(&step, -5, 3180001), None);
    step.act_effect[0].effect_type = Some(EffectType::Buffdelnoeffect as i32);
    assert_eq!(direct_target(&step, -5, 3180001), None);
}
