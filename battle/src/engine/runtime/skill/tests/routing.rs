use super::*;

#[test]
fn compiled_slot_emits_its_registered_destination_op() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60189, "AddEnergyToCard"),
                vec![1, -1, 2],
                Vec::new(),
            ),
            TargetRequest::self_only(),
        )],
    });

    assert!(matches!(
        emit_all_ops(
            SkillRequest {
                source_uid: 10,
                skill_id: 100,
            }
            .into(),
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Active,
        ),
        Ok(ops) if matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::ChangeBasicEnergy(CardEnergyChange {
                    delta: 2,
                    count: 1,
                    ..
                })
            ))]
        )
    ));
}

#[test]
fn direct_cast_cannot_execute_a_slot_missing_its_condition_driver() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    let skill_id = 104320841;
    catalog.extend_roots(crate::test_support::game_data(), [skill_id], []);

    let [issue] = catalog.issues(skill_id) else {
        panic!("expected one unsupported condition route");
    };
    assert_eq!(
        issue.reason,
        RuleIssueReason::MissingConditionDriver {
            condition: DefinitionKey::new(57212, "NoBuffId"),
            event: EventKind::AllyAction,
        }
    );
    let ops = emit_all_ops(
        SkillRequest {
            source_uid: -1,
            skill_id,
        }
        .into(),
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert!(
        !ops.iter()
            .any(|op| matches!(op, RuleOp::Command(BattleCommand::MonsterChange(_))))
    );
}

#[test]
fn configured_target_rule_owns_slots_that_use_logic_target() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    ex_point: Some(3),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    ex_point: Some(1),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(80),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(20),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert_logic_target(100, 111);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    let mut execution = SkillExecution::new(TargetContext::default());
    let emission = emit_ops(
        invocation.clone(),
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert_eq!(emission.target_uid, Some(11));
    assert_eq!(execution.affected_targets, [11]);
    assert!(execution.configured_target_replaces(invocation.target, 10, &pool));

    let mut continuation = invocation.clone();
    continuation.phase = Some(crate::engine::skill::action::SkillPhase::AfterDamage);
    emit_ops(
        continuation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert_eq!(execution.affected_targets, [11]);
    assert_eq!(execution.context.runtime_target_uid, 11);

    catalog.insert_logic_target(
        100,
        crate::engine::skill::target::request::SOURCE_TARGET_CODE,
    );
    let mut execution = SkillExecution::new(TargetContext::default());
    let emission = emit_ops(
        invocation.clone(),
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert_eq!(emission.target_uid, Some(-1));
    assert!(!execution.configured_target_replaces(invocation.target, 10, &pool));

    catalog.insert_logic_target(100, 111);

    assert!(matches!(
        emit_all_ops(
            invocation.clone(),
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Active,
        ),
        Ok(ops) if matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::ExPoint(
                crate::engine::manager::ex_point::ExPointCommand::Change(change)
            ))] if change.target_uid == 11
        )
    ));

    invocation.target = SkillTarget::LogicRule(210);
    assert!(matches!(
        emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Active,
        ),
        Ok(ops) if matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::ExPoint(
                crate::engine::manager::ex_point::ExPointCommand::Change(change)
            ))] if change.target_uid == -2
        )
    ));
}

#[test]
fn behavior_target_from_logic_target_keeps_the_runtime_target() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: [10, 11, 12, 13]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let effect = catalog.get(31_080_131).unwrap();
    assert_eq!(effect.slots[3].behavior.arg(0), Some(31_080_131));
    assert_eq!(effect.slots[3].target.code, 103);
    assert_eq!(effect.slots[4].behavior.arg(0), Some(31_080_132));
    assert_eq!(effect.slots[4].target.code, 1);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31_080_131,
    }
    .into();
    invocation.target = SkillTarget::Explicit(11);

    let grants = emit_all_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Active,
    )
    .unwrap()
    .into_iter()
    .filter_map(|op| match op {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
            if matches!(grant.buff_id, 31_080_131 | 31_080_132) =>
        {
            Some((grant.buff_id, grant.target_uid))
        }
        _ => None,
    })
    .collect::<Vec<_>>();

    assert_eq!(grants, vec![(31_080_131, 10), (31_080_132, 11)]);
}

#[test]
fn ritual_dance_threshold_updates_the_current_action_before_lifecycle_publication() {
    crate::test_support::init_config();

    let action_kind = |layer| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(1_001),
                        buff_id: Some(31100201),
                        from_uid: Some(10),
                        layer: Some(layer),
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
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        defense: Some(100),
                        mdefense: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 31100531,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        let mut execution = SkillExecution::new(TargetContext::default());
        let emission = emit_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            &mut execution,
            &SkillOpTrigger::Active,
        )
        .unwrap();
        let lifecycle_kind = emission.ops.iter().find_map(|emission| match &emission.op {
            RuleOp::SkillLifecycle(
                crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action),
            ) if action.phase == SkillPhase::Immediate => Some(action.extra_skill_kind),
            _ => None,
        });

        (execution.context.extra_skill_kind, lifecycle_kind)
    };

    assert_eq!(action_kind(3), (0, Some(0)));
    assert_eq!(
        action_kind(4),
        (
            crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction.id(),
            Some(crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction.id()),
        )
    );
}

#[test]
fn buff_count_multiplier_runs_after_damage_for_every_action_target() {
    crate::test_support::init_config();
    const CHIRP_SIGNAL: i32 = 116_385_671;
    const ECHOES_OF_BYGONE_DAYS: i32 = 116_385_672;
    const SKILL_ID: i32 = 116_385_665;

    let targets = [
        (10, 4, 1090),
        (11, 4, 1091),
        (12, 3, 1092),
        (13, 2, 1093),
        (14, 8, 1094),
    ];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: targets
                .iter()
                .map(|&(uid, layer, buff_uid)| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(1),
                    current_hp: Some(100_000),
                    attr: Some(HeroAttribute {
                        hp: Some(100_000),
                        defense: Some(1_000),
                        mdefense: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(buff_uid),
                        buff_id: Some(CHIRP_SIGNAL),
                        from_uid: Some(-1),
                        layer: Some(layer),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(2090),
                    buff_id: Some(ECHOES_OF_BYGONE_DAYS),
                    from_uid: Some(-1),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: SKILL_ID,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    let mut execution = SkillExecution::new(TargetContext::default());
    let commands = loop {
        let phase = invocation.phase.unwrap_or(SkillPhase::Immediate);
        let emission = emit_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            &mut execution,
            &SkillOpTrigger::Active,
        )
        .unwrap();
        let phase_commands = emission
            .ops
            .into_iter()
            .filter_map(|emission| match emission.op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                    if grant.origin.key.matches(60022, "BuffCountMulti") =>
                {
                    Some(BuffCommand::Grant(grant))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        if phase == SkillPhase::AfterDamage {
            break phase_commands;
        }
        assert!(phase_commands.is_empty());
        invocation = emission.continuation.expect("skill reached AfterDamage");
    };

    let command_targets = commands
        .iter()
        .map(|command| match command {
            BuffCommand::Grant(grant) => grant.target_uid,
            _ => unreachable!(),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        command_targets,
        vec![
            10, 10, 10, 10, 11, 11, 11, 11, 12, 12, 12, 13, 13, 14, 14, 14, 14, 14, 14, 14, 14,
        ]
    );

    let max_seeded_uid = targets
        .iter()
        .filter_map(|&(uid, _, _)| managers.buff.buff_id_uid(uid, CHIRP_SIGNAL))
        .max()
        .unwrap();
    let command_count = commands.len() as i64;
    let mut capped_refreshes = Vec::new();
    let mut capped_noops = 0;
    for command in commands {
        let target_uid = match &command {
            BuffCommand::Grant(grant) => grant.target_uid,
            _ => unreachable!(),
        };
        let uid = managers.buff.buff_id_uid(target_uid, CHIRP_SIGNAL);
        let changes = managers.execute_buff(command).unwrap();
        if target_uid == 14 {
            if let Some(refresh) = changes.change.refreshed.first() {
                capped_refreshes.push((
                    refresh.before.layer.unwrap_or_default(),
                    refresh.after.layer.unwrap_or_default(),
                ));
            } else {
                capped_noops += 1;
            }
        }
        assert_eq!(managers.buff.buff_id_uid(target_uid, CHIRP_SIGNAL), uid);
    }
    let follow_up = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 31250191,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    assert_eq!(
        follow_up.change.added.unwrap().buff.uid,
        Some(max_seeded_uid + 1 + command_count - capped_noops as i64)
    );
    for &(uid, layer, _) in &targets {
        assert_eq!(
            managers.buff.buff_id_amount(uid, CHIRP_SIGNAL),
            (layer * 2).min(10)
        );
    }
    assert_eq!(capped_refreshes, vec![(8, 9), (9, 10)]);
    assert_eq!(capped_noops, 6);
}

#[test]
fn mass_status_dispel_routes_to_every_enemy_and_commits_through_the_buff_manager() {
    crate::test_support::init_config();
    let target = |uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        buffs: vec![
            BuffInfo {
                uid: Some(uid * 10),
                buff_id: Some(530000111),
                ..Default::default()
            },
            BuffInfo {
                uid: Some(uid * 10 + 1),
                buff_id: Some(530000112),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![target(10), target(11)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let commands = emit_all_ops(
        SkillRequest {
            source_uid: -1,
            skill_id: 1163855015,
        }
        .into(),
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Active,
    )
    .unwrap()
    .into_iter()
    .filter_map(|op| match op {
        RuleOp::Command(BattleCommand::Buff(command)) => match &command {
            BuffCommand::Dispel(dispel) if dispel.origin.key.matches(30003, "Disperse1") => {
                Some(command)
            }
            _ => None,
        },
        _ => None,
    })
    .collect::<Vec<_>>();

    assert_eq!(
        commands
            .iter()
            .filter_map(|command| match command {
                BuffCommand::Dispel(dispel) => Some(dispel.target_uid),
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![10, 11]
    );
    for command in commands {
        managers.execute_buff(command).unwrap();
    }
    for uid in [10, 11] {
        assert!(!managers.buff.has_buff_id(uid, 530000111));
        assert!(managers.buff.has_buff_id(uid, 530000112));
    }
}

#[test]
fn target_career_selects_every_matching_plant_ally() {
    crate::test_support::init_config();
    let entity = |uid, model_id, career, position| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        career: Some(career),
        position: Some(position),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 3065, 3, 1),
                entity(11, 3003, 3, 2),
                entity(12, 3087, 3, 3),
                entity(13, 3095, 5, 4),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 11,
        skill_id: 30_030_210,
    }
    .into();
    invocation.target = SkillTarget::Explicit(11);

    let grants = emit_all_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            active_skill_slot: 0,
            ..Default::default()
        },
        &SkillOpTrigger::Active,
    )
    .unwrap()
    .into_iter()
    .filter_map(|op| match op {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
            if grant.buff_id == 30_030_207 =>
        {
            Some((grant.buff_id, grant.target_uid))
        }
        _ => None,
    })
    .collect::<Vec<_>>();

    assert_eq!(
        grants,
        vec![(30_030_207, 10), (30_030_207, 11), (30_030_207, 12)]
    );
    assert!(grants.iter().all(|(_, target_uid)| *target_uid != 13));
}

#[test]
fn enhanced_circle_variants_preserve_each_target_rules_order() {
    crate::test_support::init_config();
    let entity = |uid, model_id, career, position| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        career: Some(career),
        position: Some(position),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 3065, 3, 1),
                entity(11, 3003, 3, 2),
                entity(12, 3087, 3, 3),
                entity(13, 3095, 5, 4),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 11,
        skill_id: 30_030_211,
    }
    .into();
    invocation.target = SkillTarget::Explicit(11);

    let grants = emit_all_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Active,
    )
    .unwrap()
    .into_iter()
    .filter_map(|op| match op {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
            if matches!(grant.buff_id, 30_030_207..=30_030_209) =>
        {
            Some((grant.buff_id, grant.target_uid))
        }
        _ => None,
    })
    .collect::<Vec<_>>();

    assert_eq!(
        grants,
        vec![
            (30_030_208, 10),
            (30_030_209, 12),
            (30_030_207, 10),
            (30_030_207, 11),
            (30_030_207, 12),
        ]
    );
}

#[test]
fn cast_local_modifier_flows_into_later_origin_damage() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),

                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1000),
                attr: Some(HeroAttribute {
                    hp: Some(1000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri_dmg: Some(1000),
            ..Default::default()
        },
    );
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![
            SkillEffectSlot::new(
                ParsedBehavior::from_spec(
                    BehaviorSpec::new(10004, "AttrFix"),
                    vec![AttrId::CriticalDmg as i32, 500],
                    Vec::new(),
                ),
                TargetRequest::self_only(),
            ),
            SkillEffectSlot::new(
                ParsedBehavior::from_spec(
                    BehaviorSpec::new(30015, "OriginDamageCanCrit"),
                    vec![0, AttrId::CurrentHp as i32, 1000],
                    Vec::new(),
                ),
                TargetRequest::self_only(),
            ),
        ],
    });
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_hidden_crits(100, 10, [true]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    assert!(matches!(
        emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            &SkillOpTrigger::Active,
        ),
        Ok(ops) if matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
                crate::engine::manager::hp::HpDamage {
                    amount: 150,
                    effect_kind: crate::engine::manager::hp::DamageEffectKind::Genesis,
                    ..
                }
            )))]
        )
    ));
}

#[test]
fn nights_command_grants_war_simulation_per_active_bullet_type_after_hit() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: [30920151, 30920152, 30920153]
                    .into_iter()
                    .enumerate()
                    .map(|(index, buff_id)| BuffInfo {
                        uid: Some(index as i64 + 1),
                        buff_id: Some(buff_id),
                        from_uid: Some(10),
                        count: Some(1),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30920141,
    }
    .into();
    invocation.phase = Some(SkillPhase::AfterHit);

    let grants = emit_all_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Active,
    )
    .unwrap()
    .into_iter()
    .filter_map(|op| match op {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
            if grant.buff_id == 30920101 =>
        {
            Some((grant.target_uid, grant.occurrences))
        }
        _ => None,
    })
    .collect::<Vec<_>>();

    assert_eq!(grants, vec![(10, 3)]);
}

#[test]
fn main_allies_skill_replaces_defeated_selected_frame_target_with_living_ally() {
    crate::test_support::init_config();
    let entity = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-2, 100), entity(-3, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let base_pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest {
                code: 101,
                raw: Vec::new(),
            },
        )],
    });
    catalog.insert_logic_target(100, 101);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -3,
        skill_id: 100,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-2);

    let mut living_execution = SkillExecution::new(TargetContext::default());
    let living_emission = emit_ops(
        invocation.clone(),
        &managers,
        &base_pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut living_execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert_eq!(living_emission.target_uid, Some(-2));
    assert!(!living_execution.configured_target_replaces(invocation.target, -3, &base_pool));

    assert_eq!(managers.hp.lose(-2, 100, 0, None).unwrap().delta, -100);
    let live_pool = base_pool.runtime_view(&managers);
    let mut defeated_execution = SkillExecution::new(TargetContext::default());
    let defeated_emission = emit_ops(
        invocation.clone(),
        &managers,
        &live_pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut defeated_execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert_eq!(defeated_emission.target_uid, Some(-3));
    assert!(defeated_execution.configured_target_replaces(invocation.target, -3, &live_pool));
}

#[test]
fn preserved_frame_target_keeps_defeated_explicit_action_event_target() {
    crate::test_support::init_config();
    let entity = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-4, 100), entity(-6, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let base_pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    catalog.insert_logic_target(100, 202);
    assert_eq!(managers.hp.lose(-4, 100, 0, None).unwrap().delta, -100);
    let live_pool = base_pool.runtime_view(&managers);

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-4);
    invocation.frame_target = Some(-4);

    let mut execution = SkillExecution::new(TargetContext::default());
    let preserved = emit_ops(
        invocation.clone(),
        &managers,
        &live_pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    let preserved_target = preserved.ops.iter().find_map(|entry| match &entry.op {
        RuleOp::SkillLifecycle(crate::engine::skill::action::SkillLifecycle::PhaseCompleted(
            event,
        )) => Some(event.target_uid),
        _ => None,
    });
    assert_eq!(preserved_target, Some(-4));

    invocation.frame_target = None;
    let mut fallback_execution = SkillExecution::new(TargetContext::default());
    let fallback = emit_ops(
        invocation,
        &managers,
        &live_pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut fallback_execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    let fallback_target = fallback.ops.iter().find_map(|entry| match &entry.op {
        RuleOp::SkillLifecycle(crate::engine::skill::action::SkillLifecycle::PhaseCompleted(
            event,
        )) => Some(event.target_uid),
        _ => None,
    });
    assert_eq!(fallback_target, Some(-6));
}
