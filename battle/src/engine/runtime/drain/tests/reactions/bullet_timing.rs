use super::*;

#[test]
fn bullet_reactions_wait_for_the_attacking_skills_stat_grants() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut source = entity(10);
    source.passive_skill = vec![31020151, 433711];
    source.buffs = vec![BuffInfo {
        uid: Some(40),
        buff_id: Some(31020111),
        from_uid: Some(10),
        count: Some(2),
        ..Default::default()
    }];
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![source, entity(11)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri_dmg: Some(2_000),
            ..Default::default()
        },
    );
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31020141,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation.clone())],
    )
    .unwrap();
    assert!(managers.buff.has_buff_id(10, 433711));
    assert_eq!(managers.ex_point.get(10), 1);
    assert_eq!(
        managers.buff.fixed_attribute_delta(10, AttrId::CriticalDmg),
        200
    );
    assert_eq!(
        managers.buff.fixed_attribute_delta(11, AttrId::CriticalDmg),
        200
    );

    run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();
    for uid in [10, 11] {
        assert_eq!(
            managers
                .buff
                .fixed_attribute_delta(uid, AttrId::CriticalDmg),
            216
        );
    }
}

#[test]
fn bullet_charge_spends_before_after_hit_and_triggers_before_passives() {
    use crate::engine::fight::versions::FightVersion;

    crate::test_support::init_config();
    let entity = |uid, passive_skill, buffs| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        passive_skill,
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(
                    10,
                    vec![31020151, 433715, 30920243],
                    vec![BuffInfo {
                        uid: Some(40),
                        buff_id: Some(31020111),
                        from_uid: Some(10),
                        count: Some(5),
                        ..Default::default()
                    }],
                ),
                entity(11, Vec::new(), Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, Vec::new(), Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 310201421,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    invocation.mode = SkillExecutionMode::Active;

    let result = run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    let attack = steps
        .iter()
        .find_map(|step| crate::test_support::find_step(step, 310201421))
        .unwrap();
    let pos_add_to_target = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_effect
                    .iter()
                    .any(|inner| inner.buff_act_id == Some(503))
            })
        })
        .unwrap();
    let pos_charge_spend = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_effect.iter().any(|inner| {
                    inner
                        .buff
                        .as_ref()
                        .is_some_and(|buff| buff.buff_id == Some(31020111) && buff.count == Some(4))
                })
            })
        })
        .unwrap();
    let pos_right_on_target = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .buff
                .as_ref()
                .is_some_and(|buff| buff.buff_id == Some(31020120))
        })
        .unwrap();
    let pos_diverse_expertise = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(31020151))
        })
        .unwrap();
    let pos_bullet_crit_dmg = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(433715))
        })
        .unwrap();
    let pos_shrapnel = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(30920243))
        })
        .unwrap();

    assert!(pos_add_to_target < pos_charge_spend);
    assert!(pos_charge_spend < pos_right_on_target);
    assert!(pos_right_on_target < pos_diverse_expertise);
    assert!(pos_diverse_expertise < pos_bullet_crit_dmg);
    assert!(pos_bullet_crit_dmg < pos_shrapnel);
}

#[test]
fn consume_buff_continue_channel_removes_channel_in_sibling_frame_when_bullet_depletes() {
    crate::test_support::init_config();
    let entity = |uid, team, model_id, buffs| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team),
        position: Some(1),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(
                10,
                1,
                3102,
                vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31020114),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(31020111),
                        from_uid: Some(10),
                        count: Some(1),
                        ..Default::default()
                    },
                ],
            )],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1000, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31020141], [31020114, 31020111]);
    let result = crate::engine::runtime::drain::run_group_event(
        crate::engine::runtime::drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        crate::engine::event::payload::BattleEvent::Kind(
            crate::engine::event::kind::EventKind::RoundEnd,
        ),
        crate::engine::runtime::drain::ReactionLane::BuffActs,
        Some(&[10]),
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(10, 31020111));
    assert!(!managers.buff.has_buff_id(10, 31020114));

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(steps.len(), 1);
    let children = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect::<Vec<_>>();
    assert_eq!(children.len(), 2);
    assert_eq!(children[0].act_id, Some(31020114));
    assert!(crate::test_support::find_step(children[0], 31020141).is_some());
    assert_eq!(children[1].act_id, Some(31020114));
    assert_eq!(
        children[1]
            .act_effect
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![sonettobuf::effect_type_enum::EffectType::Buffdel as i32]
    );
    assert_eq!(
        children[1].act_effect[0]
            .buff
            .as_ref()
            .and_then(|buff| buff.buff_id),
        Some(31020114)
    );
}

#[test]
fn add_to_buff_entity_two_orders_per_stack_grants_reactions_and_bullet_charge() {
    use crate::engine::fight::versions::FightVersion;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let entity = |uid, team, model_id, passive_skill, buffs| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team),
        position: Some(1),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        passive_skill,
        buffs,
        ..Default::default()
    };
    let run_skill = |managers: &mut BattleManagers, pool: &TargetPool, skill_id: i32| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        invocation.mode = SkillExecutionMode::Active;
        let result = run(
            managers,
            pool,
            crate::engine::skill::effect::catalog::global(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap()
    };

    // 1. Non-attack Ultimate (30865134) does not trigger Overcharged Ammunition (30860122),
    //    then attacks with count=2 and count=1 spend charges in live wire order.
    let make_fight = |count: i32| Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(
                10,
                1,
                3086,
                vec![30864156],
                vec![BuffInfo {
                    uid: Some(40),
                    buff_id: Some(30860122),
                    from_uid: Some(10),
                    count: Some(count),
                    ..Default::default()
                }],
            )],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1000, Vec::new(), Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = make_fight(2);
    let pool = TargetPool::from_fight(&fight);
    let mut ult_managers = BattleManagers::seeded(&fight);
    let ult_steps = run_skill(&mut ult_managers, &pool, 30865134);
    let ult = crate::test_support::find_step(&ult_steps[0], 30865134).unwrap();
    assert!(!ult.act_effect.iter().any(|effect| {
        effect
            .fight_step
            .as_ref()
            .is_some_and(|step| step.act_id == Some(30860122))
    }));
    // 30865134 itself grants 2 charges of 30860122 and spends 0 charges (2 + 2 = 4).
    assert_eq!(
        ult_managers.buff.snapshot(10, 40).and_then(|b| b.count),
        Some(4)
    );

    let mut managers = BattleManagers::seeded(&fight);
    let seed_dynamo = |managers: &mut BattleManagers, amount: i32| {
        run(
            managers,
            &pool,
            crate::engine::skill::effect::catalog::global(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Command(
                crate::engine::skill::rule::output::BattleCommand::Buff(
                    crate::engine::manager::buff::BuffCommand::Grant(
                        crate::engine::manager::buff::BuffGrant {
                            origin: crate::engine::skill::rule::CommandOrigin {
                                domain: crate::engine::skill::rule::RuleDomain::Behavior,
                                key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
                            },
                            source_uid: 10,
                            target_uid: 10,
                            buff_id: 90071,
                            amount: Some(amount),
                            occurrences: 1,
                            child_uid_reservations: 0,
                        },
                    ),
                ),
            )],
        )
        .unwrap();
    };
    seed_dynamo(&mut managers, 15);

    let first_attack_steps = run_skill(&mut managers, &pool, 30865127);
    let first_attack = crate::test_support::find_step(&first_attack_steps[0], 30865127).unwrap();
    let grant_step_idx = first_attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(30860122))
        })
        .unwrap();
    let grant_step = first_attack.act_effect[grant_step_idx]
        .fight_step
        .as_ref()
        .unwrap();
    assert_eq!(grant_step.from_id, Some(10));
    assert_eq!(grant_step.to_id, Some(10));
    assert_eq!(grant_step.act_effect.len(), 11);
    for (idx, eff) in grant_step.act_effect[..10].iter().enumerate() {
        assert_eq!(eff.effect_type, Some(EffectType::Buffupdate as i32));
        let buff = eff.buff.as_ref().unwrap();
        assert_eq!(buff.buff_id, Some(90071));
        assert_eq!(buff.layer, Some(16 + idx as i32));
    }
    assert_eq!(
        grant_step.act_effect[10].effect_type,
        Some(EffectType::Buffupdate as i32)
    );
    assert_eq!(
        grant_step.act_effect[10]
            .buff
            .as_ref()
            .and_then(|b| b.buff_id),
        Some(30860122)
    );
    assert_eq!(
        grant_step.act_effect[10]
            .buff
            .as_ref()
            .and_then(|b| b.count),
        Some(1)
    );
    let first_reaction_idx = first_attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(30864156))
        })
        .unwrap();
    assert!(grant_step_idx < first_reaction_idx);
    assert!(managers.buff.has_buff_id(10, 30860131));

    // When count=1 depletes (not locked), 10 Dynamo grants run, then 30864156 reactions flush,
    // then BUFFDEL 30860122 runs in a separate sibling owner->owner frame.
    let single_charge_fight = make_fight(1);
    let single_pool = TargetPool::from_fight(&single_charge_fight);
    let mut single_managers = BattleManagers::seeded(&single_charge_fight);
    seed_dynamo(&mut single_managers, 15);
    let second_attack_steps = run_skill(&mut single_managers, &single_pool, 30865127);
    let second_attack = crate::test_support::find_step(&second_attack_steps[0], 30865127).unwrap();
    let bullet_steps: Vec<(usize, &sonettobuf::FightStep)> = second_attack
        .act_effect
        .iter()
        .enumerate()
        .filter_map(|(idx, effect)| {
            effect
                .fight_step
                .as_ref()
                .filter(|step| step.act_id == Some(30860122))
                .map(|step| (idx, step))
        })
        .collect();
    assert_eq!(bullet_steps.len(), 2);
    assert_eq!(bullet_steps[0].1.act_effect.len(), 10);
    assert_eq!(bullet_steps[1].1.from_id, Some(10));
    assert_eq!(bullet_steps[1].1.to_id, Some(10));
    assert_eq!(bullet_steps[1].1.act_effect.len(), 1);
    assert_eq!(
        bullet_steps[1].1.act_effect[0].effect_type,
        Some(EffectType::Buffdel as i32)
    );
    let last_reaction_idx = second_attack
        .act_effect
        .iter()
        .rposition(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(30864156))
        })
        .unwrap();
    assert!(bullet_steps[0].0 < last_reaction_idx);
    assert!(last_reaction_idx < bullet_steps[1].0);
    assert!(!single_managers.buff.has_buff_id(10, 30860122));

    // 2. When Dynamo (90071) is already at max cap (30), charge still decrements (2 -> 1 -> del)
    //    without emitting an empty grant frame.
    let capped_fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(
                10,
                1,
                3086,
                Vec::new(),
                vec![
                    BuffInfo {
                        uid: Some(39),
                        buff_id: Some(90071),
                        from_uid: Some(10),
                        layer: Some(30),
                        duration: Some(0),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(40),
                        buff_id: Some(30860122),
                        from_uid: Some(10),
                        count: Some(2),
                        ..Default::default()
                    },
                ],
            )],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1000, Vec::new(), Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let capped_pool = TargetPool::from_fight(&capped_fight);
    let mut capped_managers = BattleManagers::seeded(&capped_fight);
    let capped_steps_1 = run_skill(&mut capped_managers, &capped_pool, 30865127);
    let capped_attack_1 = crate::test_support::find_step(&capped_steps_1[0], 30865127).unwrap();
    let capped_bullet_1 = capped_attack_1
        .act_effect
        .iter()
        .filter_map(|effect| {
            effect
                .fight_step
                .as_ref()
                .filter(|step| step.act_id == Some(30860122))
        })
        .collect::<Vec<_>>();
    assert_eq!(capped_bullet_1.len(), 1);
    assert_eq!(capped_bullet_1[0].act_effect.len(), 1);
    assert_eq!(
        capped_bullet_1[0].act_effect[0].effect_type,
        Some(EffectType::Buffupdate as i32)
    );
    assert_eq!(
        capped_bullet_1[0].act_effect[0]
            .buff
            .as_ref()
            .and_then(|b| b.count),
        Some(1)
    );

    let capped_steps_2 = run_skill(&mut capped_managers, &capped_pool, 30865127);
    let capped_attack_2 = crate::test_support::find_step(&capped_steps_2[0], 30865127).unwrap();
    let capped_bullet_2 = capped_attack_2
        .act_effect
        .iter()
        .filter_map(|effect| {
            effect
                .fight_step
                .as_ref()
                .filter(|step| step.act_id == Some(30860122))
        })
        .collect::<Vec<_>>();
    assert_eq!(capped_bullet_2.len(), 1);
    assert_eq!(capped_bullet_2[0].act_effect.len(), 1);
    assert_eq!(
        capped_bullet_2[0].act_effect[0].effect_type,
        Some(EffectType::Buffdel as i32)
    );
    assert!(!capped_managers.buff.has_buff_id(10, 30860122));

    // 3. Under LockBulletCountDecr (31020117), count=1 is retained instead of removed.
    let locked_fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(
                10,
                1,
                3086,
                Vec::new(),
                vec![
                    BuffInfo {
                        uid: Some(40),
                        buff_id: Some(30860122),
                        from_uid: Some(10),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(41),
                        buff_id: Some(31020117),
                        from_uid: Some(10),
                        duration: Some(2),
                        ..Default::default()
                    },
                ],
            )],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1000, Vec::new(), Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let locked_pool = TargetPool::from_fight(&locked_fight);
    let mut locked_managers = BattleManagers::seeded(&locked_fight);
    run_skill(&mut locked_managers, &locked_pool, 30865127);
    assert_eq!(
        locked_managers.buff.snapshot(10, 40).and_then(|b| b.count),
        Some(1)
    );
    assert_eq!(locked_managers.buff.added_count_for_owner(10, &[90071]), 10);
}

#[test]
fn preignition_and_multiple_counted_bullets_settle_in_ascending_buff_uid_order() {
    use crate::engine::fight::versions::FightVersion;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let entity = |uid, team, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(
                    10,
                    1,
                    vec![
                        BuffInfo {
                            uid: Some(1_131),
                            buff_id: Some(4150002),
                            from_uid: Some(11),
                            count: Some(1),
                            layer: Some(2),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(1_144),
                            buff_id: Some(91130036),
                            from_uid: Some(12),
                            count: Some(1),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(1_146),
                            buff_id: Some(91130033),
                            from_uid: Some(12),
                            count: Some(1),
                            ..Default::default()
                        },
                    ],
                ),
                entity(11, 1, Vec::new()),
                entity(12, 1, Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 310201421,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    invocation.mode = SkillExecutionMode::Active;

    let result = run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();
    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    let attack = steps
        .iter()
        .find_map(|step| crate::test_support::find_step(step, 310201421))
        .unwrap();

    let last_add_to_target = attack
        .act_effect
        .iter()
        .rposition(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_effect
                    .iter()
                    .any(|inner| inner.buff_act_id == Some(503))
            })
        })
        .unwrap();
    type DepletedStep = (usize, Option<i64>, Option<i32>, Option<i64>);
    let depleted_steps: Vec<DepletedStep> = attack
        .act_effect
        .iter()
        .enumerate()
        .filter_map(|(idx, effect)| {
            let step = effect.fight_step.as_ref()?;
            let del = step.act_effect.iter().find(|inner| {
                inner.effect_type == Some(EffectType::Buffdel as i32) && inner.target_id == Some(10)
            })?;
            Some((
                idx,
                step.from_id,
                step.act_id,
                del.buff.as_ref().and_then(|buff| buff.uid),
            ))
        })
        .collect();
    let pos_right_on_target = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .buff
                .as_ref()
                .is_some_and(|buff| buff.buff_id == Some(31020120))
        })
        .unwrap();

    assert_eq!(
        depleted_steps
            .iter()
            .map(|&(_, from_id, act_id, uid)| (from_id, act_id, uid))
            .collect::<Vec<_>>(),
        vec![
            (Some(11), Some(4150002), Some(1_131)),
            (Some(12), Some(91130036), Some(1_144)),
            (Some(12), Some(91130033), Some(1_146)),
        ]
    );
    assert!(last_add_to_target < depleted_steps[0].0);
    assert!(depleted_steps[2].0 < pos_right_on_target);
}
