use super::*;

#[test]
fn a_passing_queue_battle_tag_roll_publishes_its_empty_cast() {
    init_config();
    for (roll, casts) in [(0, 1), (999, 0)] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3149),
                    entity_type: Some(1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![103335020],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            custom_data: vec![sonettobuf::CustomData {
                r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
                data: Some(r#"{"career":4,"attrFinalVal":{"101":5,"102":8}}"#.to_owned()),
            }],
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_condition_random_choices(vec![
            crate::engine::runtime::determinism::ConditionRandomChoice {
                skill_id: 103335020,
                source_uid: 10,
                opcode: 10221061,
                roll,
            },
        ]);

        let result = run_action_queue_committed(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext::default(),
            ),
            crate::engine::round::command::PlayerActionQueue {
                team: 1,
                emitter_uid: 99998,
                actions: Vec::new(),
            },
            &Default::default(),
            &[],
        )
        .unwrap();

        fn count(step: &sonettobuf::FightStep) -> usize {
            usize::from(step.act_id == Some(103335020) && step.from_id == Some(10))
                + step
                    .act_effect
                    .iter()
                    .filter_map(|effect| effect.fight_step.as_ref())
                    .map(count)
                    .sum::<usize>()
        }
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        assert_eq!(steps.iter().map(count).sum::<usize>(), casts, "roll {roll}");
    }
}

#[test]
fn queue_battle_tag_cast_publishes_before_the_conduit_selection() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3149),
                    entity_type: Some(1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![103335020],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3145),
                    entity_type: Some(1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        custom_data: vec![sonettobuf::CustomData {
            r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
            data: Some(r#"{"career":4,"attrFinalVal":{"101":5,"102":8}}"#.to_owned()),
        }],
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_condition_random_choices(vec![
        crate::engine::runtime::determinism::ConditionRandomChoice {
            skill_id: 103335020,
            source_uid: 10,
            opcode: 10221061,
            roll: 0,
        },
    ]);

    let result = run_action_queue_committed(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        crate::engine::round::command::PlayerActionQueue {
            team: 1,
            emitter_uid: 99998,
            actions: Vec::new(),
        },
        &crate::engine::runtime::schedule::player::selection::Selection::from_operations(&[
            sonettobuf::FightDeviceOper {
                uid: Some(11),
                index: Some(1),
            },
        ]),
        &[],
    )
    .unwrap();

    fn casts(step: &sonettobuf::FightStep) -> bool {
        step.act_id == Some(103335020)
            || step
                .act_effect
                .iter()
                .filter_map(|effect| effect.fight_step.as_ref())
                .any(casts)
    }
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let cast = steps.iter().position(casts).unwrap();
    let selection = steps
        .iter()
        .position(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Deviceskillindex as i32)
            })
        })
        .unwrap();
    assert!(cast < selection, "cast {cast}, selection {selection}");
}

#[test]
fn passing_queue_battle_tag_casts_share_one_root_with_a_wrapper_per_caster() {
    init_config();
    let entity = |uid, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        entity_type: Some(1),
        team_type: Some(1),
        current_hp: Some(100),
        passive_skill: vec![103335020],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 3149), entity(12, 3134)],
            ..Default::default()
        }),
        custom_data: vec![sonettobuf::CustomData {
            r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
            data: Some(r#"{"career":4,"attrFinalVal":{"101":5,"102":8}}"#.to_owned()),
        }],
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_condition_random_choices(
        [10, 12]
            .map(
                |source_uid| crate::engine::runtime::determinism::ConditionRandomChoice {
                    skill_id: 103335020,
                    source_uid,
                    opcode: 10221061,
                    roll: 0,
                },
            )
            .to_vec(),
    );

    let result = run_action_queue_committed(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        crate::engine::round::command::PlayerActionQueue {
            team: 1,
            emitter_uid: 99998,
            actions: Vec::new(),
        },
        &Default::default(),
        &[],
    )
    .unwrap();

    fn children(step: &sonettobuf::FightStep) -> Vec<&sonettobuf::FightStep> {
        step.act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .collect()
    }
    fn casters(step: &sonettobuf::FightStep) -> Vec<i64> {
        let own = (step.act_id == Some(103335020)).then_some(step.from_id.unwrap_or_default());
        own.into_iter()
            .chain(children(step).into_iter().flat_map(casters))
            .collect()
    }
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let roots = steps
        .iter()
        .filter(|step| !casters(step).is_empty())
        .collect::<Vec<_>>();
    assert_eq!(roots.len(), 1, "{steps:#?}");
    let wrappers = children(roots[0]);
    assert!(
        wrappers
            .iter()
            .all(|wrapper| wrapper.act_id != Some(103335020))
    );
    assert_eq!(
        wrappers.into_iter().map(casters).collect::<Vec<_>>(),
        vec![vec![10], vec![12]]
    );
}

#[test]
fn conduit_group_switch_cast_publishes_in_its_own_wrapped_frame() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3145),
                entity_type: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![31450141],
                buffs: vec![BuffInfo {
                    uid: Some(110),
                    buff_id: Some(31450121),
                    from_uid: Some(10),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    let result = run_action_queue_committed(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        crate::engine::round::command::PlayerActionQueue {
            team: 1,
            emitter_uid: 99998,
            actions: Vec::new(),
        },
        &crate::engine::runtime::schedule::player::selection::Selection::from_operations(&[
            sonettobuf::FightDeviceOper {
                uid: Some(10),
                index: Some(1),
            },
        ]),
        &[],
    )
    .unwrap();

    fn depth(step: &sonettobuf::FightStep) -> Option<usize> {
        if step.act_id == Some(31450141) {
            return Some(0);
        }
        step.act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find_map(depth)
            .map(|depth| depth + 1)
    }
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let depths = steps.iter().filter_map(depth).collect::<Vec<_>>();
    assert_eq!(depths, vec![2], "{steps:#?}");
}
