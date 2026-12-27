use super::*;
use battle::tooling::scan::SkillEffectSlot;
use sonettobuf::{FightEntityInfo, FightHurtInfo, FightTeam};

#[test]
fn delegated_cast_import_requires_the_marker_and_matching_ultimate() {
    use sonettobuf::{ActEffect, effect_type_enum::EffectType, fight_step::ActType};

    crate::init_test_config();
    let parent_skill = 311401511;
    let child_skill = 31090131;
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [parent_skill, child_skill], []);
    let cast = |card_index, marker, child| FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(0),
        to_id: Some(22),
        card_index: Some(card_index),
        act_id: Some(parent_skill),
        act_effect: vec![
            ActEffect {
                effect_type: Some(EffectType::Directuseexskill as i32),
                target_id: Some(marker),
                ..Default::default()
            },
            ActEffect {
                effect_type: Some(EffectType::Fightstep as i32),
                fight_step: Some(FightStep {
                    act_type: Some(ActType::Skill as i32),
                    from_id: Some(child),
                    act_id: Some(child_skill),
                    ..Default::default()
                }),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let mut duplicate_marker = cast(7, 10, 10);
    duplicate_marker
        .act_effect
        .push(duplicate_marker.act_effect[0].clone());
    let round = FightRound {
        fight_step: vec![
            cast(1, 10, 10),
            cast(3, 10, 11),
            cast(5, 11, 11),
            cast(0, 10, 10),
            duplicate_marker,
            FightStep {
                act_id: Some(child_skill),
                ..cast(9, 10, 10)
            },
        ],
        ..Default::default()
    };

    let choices = delegated_ultimate::choices(&catalog, &round);
    let children: Vec<_> = choices
        .into_iter()
        .map(|choice| {
            assert_eq!((choice.source_uid, choice.skill_id), (0, parent_skill));
            (
                choice.card_index,
                choice.child.map(|child| (child.source_uid, child.skill_id)),
            )
        })
        .collect();
    assert_eq!(
        children,
        [
            (1, Some((10, child_skill))),
            (3, None),
            (5, Some((11, child_skill))),
            (7, None),
        ]
    );
}

#[test]
fn an_ungrouped_resource_delta_is_not_read_as_a_conduit_roll_pass() {
    crate::init_test_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        passive_skill: vec![103377010],
        ex_point: Some(0),
        ex_point_max: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let round = FightRound {
        ex_point_info: [10, 11]
            .into_iter()
            .map(|uid| sonettobuf::FightExPointInfo {
                uid: Some(uid),
                ex_point_type: Some(4),
                ..Default::default()
            })
            .collect(),
        fight_step: vec![FightStep {
            act_effect: vec![sonettobuf::ActEffect {
                target_id: Some(10),
                effect_type: Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32),
                effect_num: Some(50),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };

    let mut replay = opening_determinism(config::configs::get(), &fight, &round).unwrap();
    for source_uid in [10, 11] {
        assert_eq!(
            replay.condition_random_roll(103377010, source_uid, 1022101),
            999
        );
    }
}

#[test]
fn observed_skill_effect_targets_keep_their_first_seen_order() {
    use sonettobuf::{ActEffect, fight_hurt_info::DamageFromType};

    let effect = |target_id, damage_from_type| ActEffect {
        target_id: Some(target_id),
        hurt_info: Some(FightHurtInfo {
            damage_from_type: Some(damage_from_type as i32),
            ..Default::default()
        }),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(109380001),
            from_id: Some(-1),
            act_effect: vec![
                effect(40, DamageFromType::SkillEffect),
                effect(20, DamageFromType::SkillEffect),
                effect(30, DamageFromType::SkillEffect),
                effect(10, DamageFromType::SkillEffect),
                effect(40, DamageFromType::SkillEffect),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_logic_target(109380001, 202);
    let choices = skill_target_choices(&catalog, &round);

    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].skill_id, 109380001);
    assert_eq!(choices[0].target_code, 202);
    assert_eq!(choices[0].additional_targets, vec![40, 20, 30, 10]);
}

#[test]
fn moxie_reduction_import_keeps_resisted_and_applied_outcomes() {
    use battle::tooling::scan::{
        ParsedBehavior, ParsedCondition, ParsedConditionKind, ParsedSkillEffect, TargetRequest,
        behavior::classify::BehaviorSpec,
    };
    use sonettobuf::{ActEffect, effect_type_enum::EffectType, fight_hurt_info::DamageFromType};

    let mut catalog = SkillEffectCatalog::default();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(30001, "DelExPoint"),
            vec![1],
            vec!["1".into()],
        ),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 30208,
        type_name: "AttackCrit".into(),
        kind: ParsedConditionKind::AttackCrit,
        raw_args: Vec::new(),
    }];
    catalog.insert(ParsedSkillEffect {
        skill_id: 302524112,
        slots: vec![slot],
    });
    let action = |result: ActEffect| FightStep {
        act_id: Some(302524112),
        from_id: Some(10),
        act_effect: vec![
            ActEffect {
                target_id: Some(-1),
                effect_type: Some(EffectType::Crit as i32),
                hurt_info: Some(FightHurtInfo {
                    damage_from_type: Some(DamageFromType::Skill as i32),
                    ..Default::default()
                }),
                ..Default::default()
            },
            result,
        ],
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![
            action(ActEffect {
                target_id: Some(-1),
                effect_type: Some(EffectType::Resistances as i32),
                effect_num: Some(409),
                ..Default::default()
            }),
            action(ActEffect {
                target_id: Some(-1),
                effect_type: Some(EffectType::Expointchange as i32),
                effect_num: Some(-1),
                ..Default::default()
            }),
        ],
        ..Default::default()
    };

    assert_eq!(
        moxie_reduction_resistance_choices(&catalog, &round),
        vec![
            MoxieReductionResistanceChoice {
                producer_id: 30001,
                source_uid: 10,
                target_uid: -1,
                resisted: true,
            },
            MoxieReductionResistanceChoice {
                producer_id: 30001,
                source_uid: 10,
                target_uid: -1,
                resisted: false,
            },
        ]
    );
}

#[test]
fn direct_child_step_imports_the_parent_target_choice() {
    use battle::tooling::scan::{ParsedBehavior, ParsedSkillEffect, TargetRequest};
    use sonettobuf::{ActEffect, fight_hurt_info::DamageFromType};

    let parent_skill_id = 10;
    let child_skill_id = 20;
    let source_uid = 30;
    let target_uid = -2;
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: parent_skill_id,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                battle::tooling::scan::behavior::classify::BehaviorSpec::new(
                    50008,
                    "DirectUseSkill",
                ),
                vec![child_skill_id],
                vec![child_skill_id.to_string()],
            ),
            TargetRequest {
                code: 206,
                raw: Vec::new(),
            },
        )],
    });
    catalog.insert_logic_target(child_skill_id, 202);
    let hurt = |target_id| ActEffect {
        target_id: Some(target_id),
        hurt_info: Some(FightHurtInfo {
            damage_from_type: Some(DamageFromType::Skill as i32),
            ..Default::default()
        }),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(parent_skill_id),
            from_id: Some(source_uid),
            act_effect: vec![ActEffect {
                fight_step: Some(FightStep {
                    act_id: Some(child_skill_id),
                    from_id: Some(source_uid),
                    to_id: Some(target_uid),
                    act_effect: vec![hurt(target_uid), hurt(-1)],
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };

    let choices = skill_target_choices(&catalog, &round);

    assert_eq!(choices.len(), 2);
    assert_eq!(
        (
            choices[0].skill_id,
            choices[0].source_uid,
            choices[0].target_code,
            choices[0].targets.as_slice(),
        ),
        (parent_skill_id, source_uid, 206, [target_uid].as_slice())
    );
    assert_eq!(choices[1].skill_id, child_skill_id);
    assert_eq!(choices[1].targets, vec![target_uid, -1]);
}
