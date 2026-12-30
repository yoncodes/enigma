use super::*;

mod opposing_field;

#[test]
fn configured_circle_exposes_its_start_phase_skill() {
    crate::test_support::init_config();

    assert_eq!(referenced_skills(100051), vec![308801821]);
}

#[test]
fn magic_circle_attr_accepts_one_or_more_complete_valid_triples() {
    let behavior = |args| ParsedBehavior::new(60076, "MagicCircleAttr", args);

    assert!(Handler::supports(&behavior(vec![2, 214, 120])));
    assert!(Handler::supports(&behavior(vec![1, 301, 80, 2, 214, -120])));
}

#[test]
fn magic_circle_attr_rejects_incomplete_scope_or_attribute_triples() {
    let behavior = |args| ParsedBehavior::new(60076, "MagicCircleAttr", args);

    for args in [vec![2, 214], vec![3, 214, 120], vec![2, 999, 120]] {
        assert!(!Handler::supports(&behavior(args)));
    }
}

#[test]
fn magic_circle_attr_has_a_registry_owner_but_emits_no_runtime_operation() {
    let behavior = ParsedBehavior::new(60076, "MagicCircleAttr", vec![2, 214, 120]);
    let definition = crate::engine::skill::behavior::registry::find(&behavior).unwrap();
    assert!(definition.destination);
    assert!(crate::engine::skill::behavior::is_supported(&behavior));

    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext::default();

    assert!(matches!(
        crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 0,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        ),
        Some(ops) if ops.is_empty()
    ));
}

#[test]
fn add_magic_circle_emits_a_config_derived_deploy_command() {
    crate::test_support::init_config();
    let behavior = ParsedBehavior::new(50019, "AddMagicCircle", vec![30001, 1]);

    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert!(matches!(
        deploy_rule_ops(&behavior, 10, 1, &BattleManagers::default(), &pool).as_deref(),
        Some([RuleOp::Command(BattleCommand::Field(FieldCommand {
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 30001,
                    ..
                },
                create_uid: 10,
                initial_level: 1,
                thresholds,
            },
            ..
        }))]) if thresholds.iter().any(|threshold| threshold.level == 2 && threshold.progress == 50)
    ));
}

#[test]
fn remove_magic_circle_only_removes_the_matching_active_field() {
    crate::test_support::init_config();
    let origin = crate::engine::manager::buff::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(50019, "AddMagicCircle"),
    };
    let mut managers = BattleManagers::default();
    managers
        .field
        .execute_command(FieldCommand {
            origin,
            team: 2,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 20009,
                    duration: 4,
                },
                create_uid: -3,
                initial_level: 0,
                thresholds: Vec::new(),
            },
        })
        .unwrap();

    assert!(
        remove_rule_ops(
            &ParsedBehavior::new(50021, "RemoveMagicCircleById", vec![20008]),
            2,
            &managers,
        )
        .unwrap()
        .is_empty()
    );
    assert!(matches!(
        remove_rule_ops(
            &ParsedBehavior::new(50021, "RemoveMagicCircleById", vec![20009]),
            2,
            &managers,
        )
        .unwrap()
        .as_slice(),
        [RuleOp::Command(BattleCommand::Field(FieldCommand {
            team: 2,
            operation: FieldOperation::Remove,
            ..
        }))]
    ));
}

#[test]
fn blood_domain_deployment_grants_its_configured_ally_buff() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![
                sonettobuf::FightEntityInfo {
                    uid: Some(10),
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(11),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::new(50019, "AddMagicCircle", vec![100051]);

    let ops = deploy_rule_ops(&behavior, 10, 1, &BattleManagers::default(), &pool).unwrap();

    assert_eq!(ops.len(), 3);
    assert!(ops[..2].iter().all(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantArray {
            grant: BuffGrantChild {
                buff_id: 308801312,
                ..
            },
            owner: ArrayBuffOwner {
                team: 1,
                field_id: 100051,
                caster_uid: 10,
            },
        }))
    )));
    assert!(matches!(ops[2], RuleOp::Command(BattleCommand::Field(_))));
}

#[test]
fn removing_blood_domain_withdraws_its_linked_grants() {
    use crate::engine::{runtime::drain, skill::effect::SkillEffectCatalog};
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: [10, 11, 12, 13]
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [308801821], []);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let deploy = ParsedBehavior::new(50019, "AddMagicCircle", vec![100051]);
    let remove = ParsedBehavior::new(50021, "RemoveMagicCircleById", vec![100051]);
    assert!(super::Handler::supports(&remove));
    let ops = deploy_rule_ops(&deploy, 10, 1, &managers, &pool).unwrap();
    drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        ops,
    )
    .unwrap();

    assert!(managers.field.get(1).is_some());
    let grants =
        [10, 11, 12, 13].map(|uid| (uid, managers.buff.buff_id_uid(uid, 308801312).unwrap()));
    let ops = remove_rule_ops(&remove, 1, &managers).unwrap();
    drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        ops,
    )
    .unwrap();

    assert!(managers.field.get(1).is_none());
    for (uid, buff_uid) in grants {
        assert!(managers.buff.snapshot(uid, buff_uid).is_none());
    }
}

#[test]
fn timed_array_casts_its_exit_on_expiry_and_replacement() {
    use crate::engine::{
        manager::buff::BuffRemoveSelector,
        runtime::{
            drain,
            record::{FrameItem, FrameOwner},
            schedule::run_round_end_final_settlement,
        },
        skill::{action::SkillRequest, effect::SkillEffectCatalog},
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let side = |uid, team| FightTeam {
        entitys: vec![FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team),
            current_hp: Some(100),
            ..Default::default()
        }],
        ..Default::default()
    };
    let special = |uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(100),
        buffs: vec![BuffInfo {
            uid: Some(900 - uid),
            buff_id: Some(31040005),
            from_uid: Some(10),
            duration: Some(2),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut protected = special(-3);
    protected.buffs.push(BuffInfo {
        uid: Some(904),
        buff_id: Some(11410101),
        from_uid: Some(-3),
        ..Default::default()
    });
    let fight = Fight {
        version: Some(7),
        attacker: Some(side(10, 1)),
        defender: Some(FightTeam {
            sp_entitys: vec![special(-2), protected],
            ..side(-1, 2)
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [309801311, 31020131], []);
    assert!(catalog.get(30980152).is_some());
    let deploy = ParsedBehavior::new(50019, "AddMagicCircle", vec![22100003]);
    let mut managers = BattleManagers::seeded(&fight);
    for enemy in &fight.defender.as_ref().unwrap().sp_entitys {
        managers.buff.register_entity(enemy, 2);
    }
    let run = |managers: &mut BattleManagers, ops| {
        drain::run_command_group(
            managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            ops,
        )
        .unwrap()
    };
    let ops = deploy_rule_ops(&deploy, 10, 1, &managers, &pool).unwrap();
    run(&mut managers, ops);
    let replacement = deploy_rule_ops(&deploy, 10, 1, &managers, &pool).unwrap();
    let is_end_cast = |op: &RuleOp| {
        matches!(
            op,
            RuleOp::Skill(invocation)
                if invocation.plan == (SkillRequest { source_uid: 10, skill_id: 30980152 })
        )
    };
    let is_remove = |op: &RuleOp| {
        matches!(
            op,
            RuleOp::Command(BattleCommand::Field(FieldCommand {
                operation: FieldOperation::Remove,
                ..
            }))
        )
    };
    let is_retire = |op: &RuleOp| {
        matches!(
            op,
            RuleOp::Command(BattleCommand::Field(FieldCommand {
                operation: FieldOperation::RetireReplaced { field_id: 22100003 },
                ..
            }))
        )
    };
    let exit = replacement.iter().position(is_end_cast).unwrap();
    let locks = [-1, -2, -3].map(|uid| (uid, managers.buff.buff_id_uid(uid, 30980131).unwrap()));
    assert_eq!(exit, locks.len() + 1);
    for (op, (uid, buff_uid)) in replacement[..exit - 1].iter().zip(locks) {
        assert!(matches!(
            op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(remove)))
                if remove.target_uid == uid && remove.selector == BuffRemoveSelector::Uid(buff_uid)
        ));
    }
    assert!(matches!(
        replacement[exit - 1],
        RuleOp::Command(BattleCommand::Field(FieldCommand {
            operation: FieldOperation::PrepareReplacement { field_id: 22100003 },
            ..
        }))
    ));

    assert!(is_retire(&replacement[exit + 1]));

    assert!(managers.buff.has_buff_id(-2, 31040005));
    let before_expiry = managers.clone();
    for remaining in [2, 1] {
        let advance = array_lifetime::advance(&managers, 1).unwrap();
        assert!(advance.casts.is_empty());
        run(&mut managers, advance.commands);
        assert_eq!(
            managers.field.get(1).unwrap().definition.duration,
            remaining
        );
    }
    let expiry = array_lifetime::advance(&managers, 1).unwrap();
    assert!(matches!(
        expiry.commands.first(),
        Some(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::ExpireArrayBuff(_)
        )))
    ));
    assert!(is_remove(expiry.commands.last().unwrap()));
    let result = run_round_end_final_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        Vec::new(),
    )
    .unwrap();
    assert!(result.frames[0].items.windows(2).any(|items| matches!(
        items,
        [FrameItem::Child(cleanup), FrameItem::Child(cast)]
            if cleanup.owner == FrameOwner::ArrayDuration
                && matches!(cast.owner, FrameOwner::Skill { source_uid: 10, skill_id: 30980152, .. })
    )));
    assert!(managers.field.get(1).is_none());
    for (uid, buff_uid) in locks {
        assert!(managers.buff.snapshot(uid, buff_uid).is_none());
    }
    assert!(!managers.buff.has_buff_id(-2, 31040005));
    assert!(managers.buff.has_buff_id(-3, 31040005));

    let redeploy = deploy_rule_ops(&deploy, 10, 1, &managers, &pool).unwrap();
    run(&mut managers, redeploy);
    assert!(managers.buff.has_buff_id(-1, 30980131));

    let mut managers = before_expiry;
    let crucible = ParsedBehavior::new(50019, "AddMagicCircle", vec![10006]);
    let replacement = deploy_rule_ops(&crucible, 10, 1, &managers, &pool).unwrap();
    let exit = replacement.iter().position(is_end_cast).unwrap();
    assert!(is_retire(&replacement[exit + 1]));
    run(&mut managers, replacement);

    assert_eq!(managers.field.get(1).unwrap().definition.field_id, 10006);
    for (uid, buff_uid) in locks {
        assert!(managers.buff.snapshot(uid, buff_uid).is_none());
    }
    assert!(!managers.buff.has_buff_id(-2, 31040005));
    assert!(managers.buff.has_buff_id(-3, 31040005));
    assert!(managers.buff.has_buff_id(10, 31020117));
}

#[test]
fn qi_panorama_deployment_grants_its_linked_emitter_buffs_after_the_field() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::new(50019, "AddMagicCircle", vec![42004]);

    let ops = deploy_rule_ops(&behavior, 10, 1, &BattleManagers::default(), &pool).unwrap();
    let definition = crate::engine::skill::behavior::registry::find(&behavior).unwrap();

    assert!(matches!(ops[0], RuleOp::Command(BattleCommand::Field(_))));
    assert_eq!((definition.output_owner_for)(&behavior, &ops[0], 0), None);
    assert_eq!(
        ops[1..]
            .iter()
            .enumerate()
            .map(|(index, op)| match op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(grant))) => {
                    assert_eq!(grant.target_uid, emitter::UID);
                    assert_eq!(
                        (definition.output_owner_for)(&behavior, op, index + 1),
                        Some(OutputOwner::SetupParent)
                    );
                    grant.buff_id
                }
                _ => panic!("linked magic-circle output must be an emitter buff"),
            })
            .collect::<Vec<_>>(),
        [31410601, 31412602, 31410603, 31410604]
    );
}

#[test]
fn wangqi_update_emits_one_config_derived_level_transaction() {
    crate::test_support::init_config();
    let origin = crate::engine::manager::buff::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(50019, "AddMagicCircle"),
    };
    let mut managers = BattleManagers::default();
    managers
        .field
        .execute_command(FieldCommand {
            origin,
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 42003,
                    duration: -1,
                },
                create_uid: 7,
                initial_level: 3,
                thresholds: Vec::new(),
            },
        })
        .unwrap();

    let behavior = ParsedBehavior::new(60270, "UpdateWangQiMagicCircle", vec![1]);
    assert!(matches!(
        update_wangqi_rule_ops(&behavior, 7, 1, &managers).as_deref(),
        Some([RuleOp::Command(BattleCommand::MagicCircleLevel(
            MagicCircleLevelCommand {
                expected_field_id: 42003,
                replacement: FieldDefinition {
                    field_id: 42004,
                    duration: 4,
                },
                level: 0,
                removed_buffs,
                added_buffs,
                ..
            }
        ))]) if removed_buffs == &vec![31410601, 31412602, 31410603]
            && added_buffs == &vec![31410601, 31412602, 31410603, 31410604]
    ));
    assert!(crate::engine::skill::behavior::is_supported(&behavior));
    assert!(!crate::engine::skill::behavior::is_supported(
        &ParsedBehavior::new(60270, "UpdateWangQiMagicCircle", vec![2],)
    ));
}

#[test]
fn wangqi_update_refreshes_duration_at_max_level() {
    crate::test_support::init_config();
    let origin = crate::engine::manager::buff::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(50019, "AddMagicCircle"),
    };
    let mut managers = BattleManagers::default();
    managers
        .field
        .execute_command(FieldCommand {
            origin,
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 42004,
                    duration: 2,
                },
                create_uid: -1,
                initial_level: 0,
                thresholds: Vec::new(),
            },
        })
        .unwrap();

    let behavior = ParsedBehavior::new(60270, "UpdateWangQiMagicCircle", vec![1]);
    assert!(matches!(
        update_wangqi_rule_ops(&behavior, 7, 1, &managers).as_deref(),
        Some([RuleOp::Command(BattleCommand::Field(FieldCommand {
            team: 1,
            operation: FieldOperation::ChangeDuration { delta: 2 },
            ..
        }))])
    ));

    // Applying the refresh restores duration to 4; another update at full duration is a no-op.
    managers
        .field
        .execute_command(FieldCommand {
            origin,
            team: 1,
            operation: FieldOperation::ChangeDuration { delta: 2 },
        })
        .unwrap();
    assert_eq!(managers.field.get(1).unwrap().definition.duration, 4);
    assert_eq!(
        update_wangqi_rule_ops(&behavior, 7, 1, &managers),
        Some(Vec::new())
    );
}

#[test]
fn parse_initial_electric_field_args_requires_two_add_magic_circle_arguments() {
    assert_eq!(
        parse_initial_electric_field_args(&ParsedBehavior::new(
            50019,
            "AddMagicCircle",
            vec![30001, 1]
        )),
        Some((30001, 1))
    );
    assert_eq!(
        parse_initial_electric_field_args(&ParsedBehavior::new(
            50019,
            "AddMagicCircle",
            vec![30001]
        )),
        None
    );
    assert_eq!(
        parse_initial_electric_field_args(&ParsedBehavior::new(
            50019,
            "AddMagicCircle",
            vec![30001, 1, 2]
        )),
        None
    );
    assert_eq!(
        parse_initial_electric_field_args(&ParsedBehavior::new(
            50036,
            "ChangeEnergy",
            vec![30001, 1]
        )),
        None
    );
}

#[test]
fn power_maintained_array_consumes_eureka_updates_expires_and_replaces() {
    use crate::engine::packet::timeline::project_test;
    use crate::engine::runtime::{
        determinism::RoundDeterminism, drain, schedule::run_round_end_final_settlement,
    };
    use crate::engine::skill::effect::SkillEffectCatalog;
    use sonettobuf::{Fight, FightEntityInfo, FightTeam, PowerInfo, effect_type_enum::EffectType};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3084),
                team_type: Some(1),
                current_hp: Some(1000),
                power_infos: vec![PowerInfo {
                    power_id: Some(1),
                    num: Some(3),
                    max: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30841611], []);

    let deploy = ParsedBehavior::new(50019, "AddMagicCircle", vec![100031]);
    let ops = deploy_rule_ops(&deploy, 10, 1, &managers, &pool).unwrap();
    drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        ops,
    )
    .unwrap();
    let state = managers.field.get(1).unwrap();
    assert_eq!(state.definition.field_id, 100031);
    assert_eq!(state.definition.duration, -1);

    // Redeploying a power-maintained managed array replaces it cleanly (MAGICCIRCLEDELETE + MAGICCIRCLEADD).
    let redeploy_ops = deploy_rule_ops(&deploy, 10, 1, &managers, &pool).unwrap();
    let redeployed = drain::run_command_group(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        redeploy_ops,
    )
    .unwrap();
    let redeploy_steps = project_test(&redeployed.frames).unwrap();
    let redeploy_types: Vec<_> = redeploy_steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.effect_type)
        .collect();
    assert_eq!(
        redeploy_types,
        vec![
            EffectType::Magiccircledelete as i32,
            EffectType::Magiccircleadd as i32,
        ]
    );
    assert_eq!(managers.field.get(1).unwrap().definition.field_id, 100031);

    // Caster defeat withdraws a power-maintained managed array.
    let mut defeated_managers = managers.clone();
    let defeat_ops = array_lifetime::caster_defeated(&defeated_managers, 10);
    assert!(!defeat_ops.is_empty());
    drain::run(
        &mut defeated_managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        defeat_ops,
    )
    .unwrap();
    assert!(defeated_managers.field.get(1).is_none());

    // Round end with 3 Eureka (>= 2): consumes 2 Eureka and emits MAGICCIRCLEUPDATE (round=-1, reserve_str="-1").
    let maintained = run_round_end_final_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        Vec::new(),
    )
    .unwrap();
    assert_eq!(managers.eureka.get(10, 1).current, 1);
    assert_eq!(managers.field.get(1).unwrap().definition.field_id, 100031);
    let steps = project_test(&maintained.frames).unwrap();
    let nested = steps[0].act_effect[0]
        .fight_step
        .as_ref()
        .expect("array maintenance child frame");
    assert_eq!(
        nested.act_effect[0].effect_type,
        Some(EffectType::Powerchange as i32)
    );
    assert_eq!(nested.act_effect[0].config_effect, Some(1));
    assert_eq!(nested.act_effect[0].effect_num, Some(-2));
    assert_eq!(
        nested.act_effect[1].effect_type,
        Some(EffectType::Magiccircleupdate as i32)
    );
    assert_eq!(nested.act_effect[1].reserve_id, Some(100031));
    assert_eq!(nested.act_effect[1].reserve_str.as_deref(), Some("-1"));
    assert_eq!(
        nested.act_effect[1]
            .magic_circle
            .as_ref()
            .and_then(|circle| circle.round),
        Some(-1)
    );

    // Next round end with 1 Eureka (< 2): expires and removes the array without consuming Eureka.
    run_round_end_final_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        Vec::new(),
    )
    .unwrap();
    assert_eq!(managers.eureka.get(10, 1).current, 1);
    assert!(managers.field.get(1).is_none());
}

#[test]
fn active_self_skills_excludes_assist_boss() {
    use crate::engine::skill::rule::{CommandOrigin, RuleDomain};
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3084),
                team_type: Some(1),
                ..Default::default()
            }],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-2),
                team_type: Some(1),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    managers
        .field
        .execute_command(FieldCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: ADD_MAGIC_CIRCLE_KEY,
            },
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 100031,
                    duration: -1,
                },
                create_uid: 10,
                initial_level: 0,
                thresholds: Vec::new(),
            },
        })
        .unwrap();

    assert_eq!(active_self_skills(10, &managers, &pool), vec![30841611]);
    assert!(active_self_skills(-2, &managers, &pool).is_empty());
}
