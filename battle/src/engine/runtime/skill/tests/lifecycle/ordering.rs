use super::*;

#[test]
fn source_opening_and_pre_effect_reactions_precede_action_cost() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                passive_skill: vec![200],
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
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
    let mut opening = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(1, "AddBuff"),
            vec![31270101, 1],
            Vec::new(),
        ),
        TargetRequest::self_only(),
    );
    opening.conditions = vec![ParsedCondition {
        opcode: 201,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(
            crate::engine::skill::condition::none::NoneMode::SkillActionStart,
        ),
        raw_args: Vec::new(),
    }];
    opening.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &opening.conditions,
        Default::default(),
    );
    let mut passive = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    passive.conditions = vec![ParsedCondition {
        opcode: 34203,
        type_name: "UseSkillEffectTag".to_owned(),
        kind: ParsedConditionKind::ActiveSkillEffectTag(vec![4]),
        raw_args: vec!["4".to_owned()],
    }];
    passive.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &passive.conditions,
        Default::default(),
    );
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![opening],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: vec![passive],
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    let mut execution = SkillExecution::with_payment(
        TargetContext::default(),
        Some(crate::engine::skill::action::ActionPayment::ExPoint {
            cost: crate::engine::manager::ex_point::ExPointCommand::Spend(
                crate::engine::manager::ex_point::ExPointChange {
                    origin: CommandOrigin {
                        domain: RuleDomain::Skill,
                        key: DefinitionKey::new(0, "TestPaidAction"),
                    },
                    source_uid: 10,
                    target_uid: 10,
                    delta: -5,
                    config_effect: 0,
                    effect_type: 0,
                },
            ),
            composition: Vec::new(),
        }),
    );
    let mut determinism = RoundDeterminism::default();

    let opening = emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert!(matches!(
        opening.ops.first(),
        Some(SkillEmissionOp {
            op: RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                target_uid: 10,
                buff_id: 31270101,
                ..
            }))),
            ..
        })
    ));
    assert!(matches!(
        opening.ops.last(),
        Some(SkillEmissionOp {
            op: RuleOp::SkillLifecycle(
                crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action)
            ),
            ..
        }) if action.phase == SkillPhase::SourceOpening
    ));
    let immediate = opening.continuation.expect("source opening continuation");
    assert_eq!(immediate.phase, Some(SkillPhase::Immediate));

    let started = emit_ops(
        immediate,
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert!(matches!(
        started.ops.first().map(|emission| &emission.op),
        Some(RuleOp::Publish(BattleEvent::SkillEffectStarted(action)))
            if action.phase == SkillPhase::Immediate
    ));
    assert_eq!(started.ops.len(), 1);

    let immediate = emit_ops(
        started
            .continuation
            .expect("skill resumes after its start event"),
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    let completed = immediate
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::SkillLifecycle(
                    crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action)
                ) if action.phase == SkillPhase::Immediate
            )
        })
        .expect("immediate phase completion");
    let payment = immediate
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::PaySkillAction {
                    cost: crate::engine::manager::ex_point::ExPointCommand::Spend(change),
                    ..
                } if change.delta == -5
            )
        })
        .expect("immediate payment op");
    assert!(completed < payment);
    assert_eq!(execution.moxie_spent, 5);
}

#[test]
fn paid_skill_prepares_effects_between_immediate_commands_and_payment() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                passive_skill: vec![103374322],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::from_roots(config::configs::get(), [103374322], []);
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(30006, "LostLife"),
                vec![1, AttrId::CurrentHp as i32, 100],
                Vec::new(),
            ),
            TargetRequest::self_only(),
        )],
    });
    let invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    let mut execution = SkillExecution::with_payment(
        TargetContext::default(),
        Some(crate::engine::skill::action::ActionPayment::ExPoint {
            cost: crate::engine::manager::ex_point::ExPointCommand::Spend(
                crate::engine::manager::ex_point::ExPointChange {
                    origin: CommandOrigin {
                        domain: RuleDomain::Skill,
                        key: DefinitionKey::new(0, "TestPaidAction"),
                    },
                    source_uid: 10,
                    target_uid: 10,
                    delta: -5,
                    config_effect: 0,
                    effect_type: 0,
                },
            ),
            composition: Vec::new(),
        }),
    );
    let mut determinism = RoundDeterminism::default();

    let emission = emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();

    let command = emission
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
                    amount: 100,
                    ..
                })))
            )
        })
        .unwrap();
    let prepared = emission
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::Publish(BattleEvent::SkillEffectsPrepared(action))
                    if action.phase == SkillPhase::Immediate && action.source_uid == 10
            )
        })
        .unwrap();
    let completed = emission
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::SkillLifecycle(
                    crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action)
                ) if action.phase == SkillPhase::Immediate
            )
        })
        .unwrap();
    let payment = emission
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::PaySkillAction {
                    cost: crate::engine::manager::ex_point::ExPointCommand::Spend(change),
                    ..
                } if change.delta == -5
            )
        })
        .unwrap();
    assert!(command < completed && completed < prepared && prepared < payment);

    let continuation = emission.continuation.expect("Immediate phase continuation");
    let continuation_emission = emit_ops(
        continuation,
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert!(continuation_emission.ops.iter().any(|emission| matches!(
        &emission.op,
        RuleOp::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action)
        ) if action.phase == SkillPhase::HitPassives
    )));
}

#[test]
fn exact_active_buff_subscription_keeps_its_required_after_damage_phase() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31340006),
                    from_uid: Some(10),
                    ..Default::default()
                }],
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
        slots: Vec::new(),
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.phase = Some(SkillPhase::AdditionalDamage);

    let emission = emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut SkillExecution::new(TargetContext::default()),
        &SkillOpTrigger::Active,
    )
    .unwrap();

    assert_eq!(
        emission.continuation.and_then(|next| next.phase),
        Some(SkillPhase::AfterDamage)
    );
}

#[test]
fn multi_phase_skill_action_buff_act_keeps_after_damage_phase() {
    crate::test_support::init_config();
    assert!(
        crate::engine::skill::buff_act::registry::participates_in_skill_phase(
            850,
            "AddBuffBoth",
            208,
            SkillPhase::AfterDamage,
        )
    );
    assert!(
        !crate::engine::skill::buff_act::registry::participates_in_skill_phase(
            100,
            "Attr",
            0,
            SkillPhase::AfterDamage,
        )
    );
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(22),
                    buff_id: Some(30091120),
                    from_uid: Some(10),
                    layer: Some(2),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [300901321], [30091120]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 300901321,
    }
    .into();
    invocation.phase = Some(SkillPhase::AdditionalDamage);

    let emission = emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut SkillExecution::new(TargetContext::default()),
        &SkillOpTrigger::Active,
    )
    .unwrap();

    assert_eq!(
        emission.continuation.and_then(|next| next.phase),
        Some(SkillPhase::AfterDamage),
        "300901321 with active 30091120 must schedule AfterDamage before HitPassives"
    );
}

#[test]
fn cast_local_linked_damage_removal_projects_zero_layer_and_count() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31200111),
                        from_uid: Some(10),
                        count: Some(1),
                        layer: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(4150001),
                        from_uid: Some(10),
                        count: Some(1),
                        layer: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: 31200114,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(31200114, 1_000);
    catalog.insert_logic_target(31200114, 1);

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31200114,
    }
    .into();
    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
    invocation.phase = Some(SkillPhase::AdditionalDamage);

    let mut execution = SkillExecution::new(TargetContext::default());
    execution
        .pending_additional_damage
        .push(plan::AdditionalDamageBatch {
            hits: vec![plan::PendingAdditionalHit::Resolved(
                crate::engine::manager::hp::LinkedHit {
                    target_uid: -1,
                    commands: Vec::new(),
                },
            )],
            remove_buff_id: Some(31200111),
        });
    execution.modifiers.additional_damage.push(
        crate::engine::skill::action::AdditionalDamageModifier {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60206, "CreateAdditionalDamageAddBuff"),
            },
            buff_id: 31200111,
            bound_buff: true,
        },
    );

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

    // Burn control runs before the cast count assertion.
    let burn_command = BuffCommand::Deactivate(BuffRemove {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(0, "TestBurnControl"),
        },
        target_uid: 10,
        selector: BuffRemoveSelector::Uid(21),
    });
    let burn_changes = managers.execute_buff(burn_command).unwrap();
    let burn_removed = &burn_changes.change.removed;
    assert_eq!(burn_removed.len(), 1);
    let burn_packet = crate::engine::packet::effect::EffectPacket::buff_delete(&burn_removed[0]);
    let burn_buff = burn_packet
        .buff
        .as_ref()
        .expect("burn buff_delete should carry buff");
    assert_eq!(burn_buff.buff_id, Some(4150001));
    assert_eq!(burn_buff.count, Some(1));
    assert_eq!(burn_buff.layer, Some(0));

    // Extract the paired cast-local cleanup command from LinkedDamageWithDeactivation.
    let mut commands: Vec<_> = emission
        .ops
        .into_iter()
        .filter_map(|emission| match emission.op {
            RuleOp::Command(BattleCommand::LinkedDamageWithDeactivation(batch)) => Some(
                BuffCommand::DeactivateCastLocalDamage(batch.deactivate.remove),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(
        commands.len(),
        1,
        "cast-local cleanup should emit exactly one Buff command"
    );
    let cleanup_command = commands.remove(0);
    assert!(commands.is_empty());

    let changes = managers.execute_buff(cleanup_command).unwrap();
    let removed = &changes.change.removed;
    assert_eq!(removed.len(), 1);
    let packet = crate::engine::packet::effect::EffectPacket::buff_delete(&removed[0]);
    assert_eq!(
        packet.effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
    );
    assert_eq!(packet.target_id, Some(10));
    let buff = packet.buff.as_ref().expect("buff_delete should carry buff");
    assert_eq!(buff.uid, Some(20));
    assert_eq!(buff.buff_id, Some(31200111));
    assert_eq!(buff.count, Some(0));
    assert_eq!(buff.layer, Some(0));
    assert!(managers.buff.snapshot(10, 20).is_none());
}

#[test]
fn cast_local_additional_damage_skips_cleanup_when_targets_dead_or_unbound() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(308801711),
                    from_uid: Some(10),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(0),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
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
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: 308801711,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(308801711, 800);
    catalog.insert_logic_target(308801711, 202);

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 308801711,
    }
    .into();
    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
    invocation.phase = Some(SkillPhase::AdditionalDamage);

    let mut dead_execution = SkillExecution::new(TargetContext::default());
    dead_execution
        .pending_additional_damage
        .push(plan::AdditionalDamageBatch {
            hits: vec![plan::PendingAdditionalHit::Resolved(
                crate::engine::manager::hp::LinkedHit {
                    target_uid: -1,
                    commands: Vec::new(),
                },
            )],
            remove_buff_id: Some(308801711),
        });
    dead_execution.modifiers.additional_damage.push(
        crate::engine::skill::action::AdditionalDamageModifier {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60206, "CreateAdditionalDamageAddBuff"),
            },
            buff_id: 308801711,
            bound_buff: true,
        },
    );
    let dead_emission = emit_ops(
        invocation.clone(),
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut dead_execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert!(
        !dead_emission
            .ops
            .iter()
            .any(|op| matches!(op.op, RuleOp::Command(BattleCommand::Buff(_))))
    );

    let mut unbound_execution = SkillExecution::new(TargetContext::default());
    unbound_execution
        .pending_additional_damage
        .push(plan::AdditionalDamageBatch {
            hits: vec![plan::PendingAdditionalHit::Resolved(
                crate::engine::manager::hp::LinkedHit {
                    target_uid: -2,
                    commands: Vec::new(),
                },
            )],
            remove_buff_id: None,
        });
    unbound_execution.modifiers.additional_damage.push(
        crate::engine::skill::action::AdditionalDamageModifier {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60206, "CreateAdditionalDamageAddBuff"),
            },
            buff_id: 308801711,
            bound_buff: false,
        },
    );
    let unbound_emission = emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut unbound_execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert!(
        !unbound_emission
            .ops
            .iter()
            .any(|op| matches!(op.op, RuleOp::Command(BattleCommand::Buff(_))))
    );
}

#[test]
fn additional_damage_activation_consumes_source_count_before_temporary_buff() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31260151),
                    from_uid: Some(10),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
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
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(100, 1_000);
    catalog.insert_logic_target(100, 1);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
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
    let phase = emission
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::SkillLifecycle(
                    crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action)
                ) if action.phase == crate::engine::skill::action::SkillPhase::Immediate
            )
        })
        .unwrap();
    let temporary_buff = emission
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                    buff_id: 31260171,
                    ..
                })))
            )
        })
        .unwrap();
    let source_consumption = emission
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeCount(
                    crate::engine::manager::buff::BuffConsume {
                        selector: crate::engine::manager::buff::BuffSelector::Uid(20),
                        amount: 1,
                        ..
                    }
                )))
            )
        })
        .unwrap();

    assert!(phase < source_consumption);
    assert!(source_consumption < temporary_buff);
    assert!(matches!(
        emission.ops[source_consumption].frame_owner,
        Some(crate::engine::runtime::record::FrameOwner::BuffAct {
            buff_uid: 20,
            buff_id: 31260151,
            key: DefinitionKey {
                opcode: 1026,
                type_name: "CreateMaxHpAdditionalDamageAndRemove",
            },
            ..
        })
    ));
    assert_eq!(emission.ops[temporary_buff].frame_owner, None);

    let mut additional = invocation.clone();
    additional.phase = Some(crate::engine::skill::action::SkillPhase::AdditionalDamage);
    let emission = emit_ops(
        additional,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert!(!emission.ops.iter().any(|emission| matches!(
        emission.op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Deactivate(_)))
    )));

    let mut after_hit = invocation.clone();
    after_hit.phase = Some(crate::engine::skill::action::SkillPhase::AfterHit);
    let emission = emit_ops(
        after_hit,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    let phase = emission
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::SkillLifecycle(
                    crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action)
                ) if action.phase == crate::engine::skill::action::SkillPhase::AfterHit
            )
        })
        .unwrap();
    let cleanup = emission
        .ops
        .iter()
        .position(|emission| {
            matches!(
                &emission.op,
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Deactivate(BuffRemove {
                    selector: BuffRemoveSelector::ExactId(31260171),
                    ..
                })))
            )
        })
        .unwrap();
    assert!(phase < cleanup);
}

#[test]
fn linked_additional_damage_precedes_suspended_additional_damage_slots() {
    crate::test_support::init_config();
    const TRIANGULATION: i32 = 306601111;
    const CRIT_GATE_BUFF: i32 = 306601611;

    for has_gate_buff in [false, true] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    skill_group1: vec![TRIANGULATION],
                    buffs: if has_gate_buff {
                        vec![BuffInfo {
                            uid: Some(1001),
                            buff_id: Some(CRIT_GATE_BUFF),
                            layer: Some(1),
                            ..Default::default()
                        }]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let managers = BattleManagers::seeded(&fight);

        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: TRIANGULATION,
        }
        .into();
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        invocation.phase = Some(SkillPhase::AdditionalDamage);

        let mut execution = SkillExecution::new(TargetContext {
            runtime_target_uid: -1,
            ..Default::default()
        });
        execution.primary_target_uid = Some(-1);
        execution.configured_targets = Some(vec![-1]);
        execution.affected_targets = vec![-1];
        execution.record_attacks([-1]);
        execution
            .pending_additional_damage
            .push(plan::AdditionalDamageBatch {
                hits: vec![plan::PendingAdditionalHit::Resolved(
                    crate::engine::manager::hp::LinkedHit {
                        target_uid: -1,
                        commands: vec![crate::engine::manager::hp::HpCommand::Damage(
                            crate::engine::manager::hp::HpDamage {
                                origin: CommandOrigin {
                                    domain: RuleDomain::BuffAct,
                                    key: DefinitionKey::new(100, "AdditionalDamage"),
                                },
                                source_uid: 10,
                                target_uid: -1,
                                amount: 100,
                                config_effect: -1,
                                effect_kind: crate::engine::manager::hp::DamageEffectKind::Normal,
                                typed_attack: None,
                                assassinate: false,
                                ignore_riposte: false,
                                hurt: crate::engine::manager::hp::HurtInfoData {
                                    from_uid: 10,
                                    is_crit: false,
                                    career_restraint: false,
                                    reduce_hp: 0,
                                    effect_id: 0,
                                    skill_id: TRIANGULATION,
                                    damage_from:
                                        crate::engine::manager::hp::HurtDamageFromType::Additional,
                                    buff_act_id: 0,
                                    buff_uid: 0,
                                    hurt_effect_type: 0,
                                    display_amount: None,
                                },
                                leech: None,
                            },
                        )],
                    },
                )],
                remove_buff_id: None,
            });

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

        let linked = emission
            .ops
            .iter()
            .position(|op| matches!(op.op, RuleOp::Command(BattleCommand::LinkedDamage(_))))
            .expect("expected linked additional damage op");
        let origin = emission
            .ops
            .iter()
            .position(|op| {
                matches!(
                    op.op,
                    RuleOp::Command(BattleCommand::Hp(
                        crate::engine::manager::hp::HpCommand::Damage(_)
                            | crate::engine::manager::hp::HpCommand::Lose(_)
                    )) | RuleOp::Command(BattleCommand::HpBatch(_))
                )
            })
            .expect("expected origin damage slot op");
        assert!(linked < origin, "has_gate_buff={has_gate_buff}");
    }
}

#[test]
fn cast_local_additional_damage_deactivates_before_subsequent_producer_batch() {
    crate::test_support::init_config();
    let enemy = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(20_000),
                attr: Some(HeroAttribute {
                    hp: Some(20_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31200111),
                        from_uid: Some(10),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(31260151),
                        from_uid: Some(10),
                        count: Some(5),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(22),
                        buff_id: Some(31260171),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-1), enemy(-2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    catalog.insert(ParsedSkillEffect {
        skill_id: 31200114,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(31200114, 1_000);
    catalog.insert_logic_target(31200114, 201);

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31200114,
    }
    .into();
    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    let mut execution = SkillExecution::new(TargetContext::default());
    execution.configured_targets = Some(vec![-1, -2]);
    execution.modifiers.additional_damage.push(
        crate::engine::skill::action::AdditionalDamageModifier {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60206, "CreateAdditionalDamageAddBuff"),
            },
            buff_id: 31200111,
            bound_buff: true,
        },
    );
    for activation in plan::LinkedDamagePlan::activations(&invocation, &managers, &execution) {
        execution.activate_additional_damage(activation.additional);
    }

    let damage = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        31200114,
        &mut RoundDeterminism::default(),
        &mut execution,
    )
    .unwrap();
    assert_eq!(damage.additional_damage.len(), 2);
    assert_eq!(damage.additional_damage[0].remove_buff_id, Some(31200111));
    assert_eq!(damage.additional_damage[1].remove_buff_id, None);
    assert_eq!(
        damage.additional_damage[0]
            .hits
            .iter()
            .map(plan::PendingAdditionalHit::target_uid)
            .collect::<Vec<_>>(),
        vec![-1, -2]
    );
    assert_eq!(
        damage.additional_damage[1]
            .hits
            .iter()
            .map(plan::PendingAdditionalHit::target_uid)
            .collect::<Vec<_>>(),
        vec![-1, -2]
    );

    execution.pending_additional_damage = damage.additional_damage;
    invocation.phase = Some(SkillPhase::AdditionalDamage);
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

    let kinds = emission
        .ops
        .iter()
        .flat_map(|op| match &op.op {
            RuleOp::Command(BattleCommand::LinkedDamage(hits)) => vec![(
                "linked",
                hits.iter().map(|hit| hit.target_uid).collect::<Vec<_>>(),
            )],
            RuleOp::Command(BattleCommand::LinkedDamageWithDeactivation(batch)) => vec![
                (
                    "linked",
                    batch
                        .hits
                        .iter()
                        .map(|hit| hit.target_uid)
                        .collect::<Vec<_>>(),
                ),
                (
                    "deactivate",
                    vec![i64::from(match batch.deactivate.remove.selector {
                        BuffRemoveSelector::ExactId(id) => id,
                        _ => 0,
                    })],
                ),
            ],
            _ => Vec::new(),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        vec![
            ("linked", vec![-1, -2]),
            ("deactivate", vec![31200111]),
            ("linked", vec![-1, -2]),
        ]
    );
}

#[test]
fn deferred_additional_damage_resolves_against_post_primary_hit_target_attributes() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                career: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(2_000),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31260151),
                        from_uid: Some(10),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(31260171),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                career: Some(2),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    defense: Some(200),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    catalog.insert(ParsedSkillEffect {
        skill_id: 31260171,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(31260171, 1_000);
    catalog.insert_logic_target(31260171, 1);

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31260171,
    }
    .into();
    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    let mut execution = SkillExecution::new(TargetContext::default());
    execution.configured_targets = Some(vec![-1]);
    for activation in plan::LinkedDamagePlan::activations(&invocation, &managers, &execution) {
        execution.activate_additional_damage(activation.additional);
    }

    let damage = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        31260171,
        &mut RoundDeterminism::default(),
        &mut execution,
    )
    .unwrap();
    execution.pending_additional_damage = damage.additional_damage;

    // Simulate a primary-hit-triggered phase change raising target defense before
    // SkillPhase::AdditionalDamage executes.
    managers.attribute.register(&FightEntityInfo {
        uid: Some(-1),
        career: Some(2),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            defense: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    });

    invocation.phase = Some(SkillPhase::AdditionalDamage);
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

    let linked_amount = emission
        .ops
        .iter()
        .find_map(|op| match &op.op {
            RuleOp::Command(BattleCommand::LinkedDamage(hits)) => hits.iter().find_map(|hit| {
                hit.commands.iter().find_map(|cmd| match cmd {
                    HpCommand::Damage(dmg) => Some(dmg.amount),
                    _ => None,
                })
            }),
            _ => None,
        })
        .expect("expected deferred linked damage hit");

    // 1026 uses source_attack (2000) vs updated defense (1000) => base diff 1000 * rate 0.75 = 750
    // (whereas pre-mutation defense 200 would have produced 1800 * 0.75 = 1350).
    assert_eq!(linked_amount, 750);
}
