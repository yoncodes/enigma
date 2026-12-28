use super::*;

#[test]
fn battlefield_rule_grants_only_the_missing_marker_for_the_completed_tag() {
    crate::test_support::init_config();
    let passive = 7253506;
    let attack_marker = 7253503;
    let buff_marker = 7253505;
    let mut fight = attack_crit_fight();
    fight.version = Some(7);
    let attacker = fight.attacker.as_mut().unwrap();
    attacker.entitys[0].passive_skill = vec![passive];
    attacker.entitys.push(FightEntityInfo {
        uid: Some(11),
        current_hp: Some(100),
        passive_skill: vec![passive],
        ..Default::default()
    });
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [passive], []);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

    for (phase, mode, tag, new_marker) in [
        (SkillPhase::Immediate, SkillExecutionMode::Active, 2, None),
        (SkillPhase::AfterDamage, SkillExecutionMode::Nested, 2, None),
        (SkillPhase::AfterDamage, SkillExecutionMode::Active, 9, None),
        (
            SkillPhase::AfterDamage,
            SkillExecutionMode::Active,
            2,
            Some(attack_marker),
        ),
        (SkillPhase::AfterDamage, SkillExecutionMode::Active, 1, None),
        (
            SkillPhase::AfterDamage,
            SkillExecutionMode::Active,
            4,
            Some(buff_marker),
        ),
    ] {
        let BattleEvent::SkillAction(mut action) = skill_action_event(0, 0) else {
            unreachable!()
        };
        action.phase = phase;
        action.mode = mode;
        action.effect_tag = tag;
        action.target_uid = 11;
        action.target_uids = vec![11];
        let result = crate::engine::runtime::drain::run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            BattleEvent::SkillAction(action),
        )
        .unwrap();

        let grants = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::BuffAdded(change)
                    if [attack_marker, buff_marker].contains(&change.buff_id) =>
                {
                    Some((change.source_uid, change.target_uid, change.buff_id))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            grants,
            new_marker
                .map(|id| (10, 10, id))
                .into_iter()
                .collect::<Vec<_>>()
        );
    }
    assert!(managers.buff.has_buff_id(10, attack_marker));
    assert!(managers.buff.has_buff_id(10, buff_marker));
    assert!(!managers.buff.has_buff_id(11, attack_marker));
    assert!(!managers.buff.has_buff_id(11, buff_marker));
}

#[test]
fn configured_round_end_buff_count_consumes_once_per_layer() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![90120051],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, 90002, 2);
    managers.buff.add(&managers.hp, 10, 10, 90001, 3);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let event = BattleEvent::Kind(EventKind::RoundEnd);
    let dispatched = crate::engine::event::dispatcher::dispatch_event(
        &pool,
        &managers,
        &catalog,
        &mut RoundDeterminism::default(),
        &event,
    )
    .unwrap();
    let [(subscriber, RuleOp::Skill(invocation))] = dispatched.skills.as_slice() else {
        panic!("configured round-end passive should dispatch once");
    };

    assert_eq!(subscriber.owner_uid, 10);
    assert_eq!(subscriber.skill_id, 90120051);
    assert_eq!(
        invocation.condition_key,
        Some(DefinitionKey::new(61302, "PerBuffIdCount"))
    );

    let commands = emit_all_ops(
        invocation.clone(),
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Event(event),
    )
    .unwrap()
    .into_iter()
    .filter_map(|op| match op {
        RuleOp::Command(BattleCommand::Buff(command)) => Some(command),
        _ => None,
    })
    .collect::<Vec<_>>();

    assert_eq!(commands.len(), 2);
    for command in commands {
        assert!(matches!(
            &command,
            BuffCommand::Consume(crate::engine::manager::buff::BuffConsume {
                target_uid: 10,
                selector: crate::engine::manager::buff::BuffSelector::IdOrType(90001),
                amount: 1,
                ..
            })
        ));
        managers.execute_buff(command).unwrap();
    }
    assert_eq!(managers.buff.buff_id_amount(10, 90001), 1);
}

#[test]
fn ally_action_context_preserves_assassination_identity() {
    let mut context = TargetContext::default();
    let event = BattleEvent::AllyAction(crate::engine::skill::action::ActionEvent {
        source_uid: 10,
        skill_id: 100,
        skill_type: 2,
        assassinate: true,
        ..Default::default()
    });

    super::super::invoke::apply_event_context(
        &BattleManagers::seeded(&Fight::default()),
        &SkillEffectCatalog::default(),
        &mut context,
        &event,
    );

    assert_eq!(context.active_skill_source_uid, 10);
    assert_eq!(context.active_skill_id, 100);
    assert_eq!(context.damage_target_count_kind, 2);
    assert!(context.active_skill_assassinate);
}

#[test]
fn skill_action_context_preserves_damage_target_count_kind() {
    let mut context = TargetContext::default();

    super::super::invoke::apply_event_context(
        &BattleManagers::seeded(&Fight::default()),
        &SkillEffectCatalog::default(),
        &mut context,
        &skill_action_event(0, 0),
    );

    assert_eq!(context.damage_target_count_kind, 1);
}

#[test]
fn hit_context_uses_the_explicit_skill_catalog_rank() {
    let db = crate::test_support::game_data();
    let skill_id = 30_230_111;
    let mut context = TargetContext::default();
    let event = BattleEvent::Hit(crate::engine::event::payload::HitEvent {
        origin: crate::engine::skill::rule::CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Behavior,
            key: crate::engine::skill::rule::DefinitionKey::new(10_005, "Damage"),
        },
        source_uid: 10,
        target_uid: -1,
        skill_id,
        amount: 1,
        resolved_damage: 321,
        shield_absorbed: 0,
        is_crit: false,
        career_restraint: true,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        typed_attack: None,
        share_count: 0,
        received_share_count: 0,
        action_receipts: Vec::new(),
        defeat: None,
        assassinate: false,
        ignore_riposte: false,
    });

    super::super::invoke::apply_event_context(
        &BattleManagers::seeded(&Fight::default()),
        &SkillEffectCatalog::from_game_db(config::configs::get()),
        &mut context,
        &event,
    );

    assert_eq!(
        context.active_skill_rank,
        db.skill.get(skill_id).unwrap().skill_rank
    );
    assert_eq!(context.hit_career_restraint, Some(true));
    assert_eq!(context.hit_resolved_damage, 321);
    assert!(context.active_skill_is_attack);
    assert_eq!(context.active_skill_mode, SkillExecutionMode::Active);
    assert_eq!(context.damage_target_count_kind, 1);

    let mut synchronization = TargetContext {
        active_skill_mode: SkillExecutionMode::Synchronization,
        ..Default::default()
    };
    super::super::invoke::apply_event_context(
        &BattleManagers::seeded(&Fight::default()),
        &SkillEffectCatalog::from_game_db(config::configs::get()),
        &mut synchronization,
        &event,
    );
    assert_eq!(
        synchronization.active_skill_mode,
        SkillExecutionMode::Synchronization
    );
}

#[test]
fn event_trigger_satisfies_only_its_driver_and_keeps_other_conditions() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let slot = |delta, threshold| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60189, "AddEnergyToCard"),
                vec![1, -1, delta],
                Vec::new(),
            ),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![
            ParsedCondition {
                opcode: 208,
                type_name: "None".to_owned(),
                kind: ParsedConditionKind::None(
                    crate::engine::skill::condition::none::NoneMode::SkillAction,
                ),
                raw_args: Vec::new(),
            },
            ParsedCondition {
                opcode: 1209,
                type_name: "LifeLess".to_owned(),
                kind: ParsedConditionKind::HpPermille {
                    compare: ConditionCompare::LessThan,
                    threshold,
                },
                raw_args: Vec::new(),
            },
        ];
        slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
            &slot.conditions,
            Default::default(),
        );
        slot
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot(1, 500), slot(2, 1500)],
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(208, "None"));
    invocation.phase = Some(crate::engine::skill::action::SkillPhase::AfterDamage);
    let event = BattleEvent::Kind(EventKind::SkillAction);

    let mut wrong_phase = invocation.clone();
    wrong_phase.phase = Some(crate::engine::skill::action::SkillPhase::Immediate);
    assert!(
        emit_all_ops(
            wrong_phase,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(event.clone()),
        )
        .unwrap()
        .is_empty()
    );

    let ops = emit_all_ops(
        invocation.clone(),
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Event(event),
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::ChangeBasicEnergy(CardEnergyChange { delta: 2, .. })
        ))]
    ));
}

#[test]
fn event_conditions_use_the_deterministic_random_stream() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(60189, "AddEnergyToCard"),
            vec![1, -1, 2],
            Vec::new(),
        ),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![
        ParsedCondition {
            opcode: 208,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(
                crate::engine::skill::condition::none::NoneMode::SkillAction,
            ),
            raw_args: Vec::new(),
        },
        ParsedCondition {
            opcode: 552210,
            type_name: "Random".to_owned(),
            kind: ParsedConditionKind::Random { threshold: 500 },
            raw_args: vec!["500".to_owned()],
        },
    ];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(208, "None"));
    invocation.phase = Some(crate::engine::skill::action::SkillPhase::AfterDamage);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_condition_random_choices(vec![
        crate::engine::runtime::determinism::ConditionRandomChoice {
            skill_id: 100,
            source_uid: 10,
            opcode: 552210,
            roll: 499,
        },
    ]);

    let ops = emit_all_ops(
        invocation.clone(),
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        &SkillOpTrigger::Event(BattleEvent::Kind(EventKind::SkillAction)),
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::ChangeBasicEnergy(CardEnergyChange { delta: 2, .. })
        ))]
    ));
}

#[test]
fn event_subscriber_does_not_publish_a_second_skill_action() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(60189, "AddEnergyToCard"),
            vec![1, -1, 2],
            Vec::new(),
        ),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 210,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(
            crate::engine::skill::condition::none::NoneMode::SkillActionAfterHit,
        ),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(210, "None"));
    invocation.phase = Some(SkillPhase::AfterHit);

    let emission = emit_ops(
        invocation.clone(),
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut SkillExecution::new(TargetContext::default()),
        &SkillOpTrigger::Event(BattleEvent::Kind(EventKind::SkillAction)),
    )
    .unwrap();

    assert!(emission.ops.iter().any(|emission| {
        matches!(
            emission.op,
            RuleOp::Command(BattleCommand::Card(CardCommand::ChangeBasicEnergy(_)))
        )
    }));
    assert!(
        emission
            .ops
            .iter()
            .all(|emission| !matches!(emission.op, RuleOp::SkillLifecycle(_)))
    );

    invocation.condition_key = None;
    let setup = emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut SkillExecution::new(TargetContext::default()),
        &SkillOpTrigger::Setup {
            stage: SetupStage::EnterFight,
            priority: 0,
        },
    )
    .unwrap();
    assert!(
        setup
            .ops
            .iter()
            .all(|emission| !matches!(emission.op, RuleOp::SkillLifecycle(_)))
    );
}

#[test]
fn event_context_does_not_override_a_reactive_skills_own_target_rule() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    current_hp: Some(100),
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
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60189, "AddEnergyToCard"),
                vec![1, -1, 2],
                Vec::new(),
            ),
            TargetRequest {
                code: crate::engine::skill::target::request::SOURCE_TARGET_CODE,
                raw: Vec::new(),
            },
        )],
    });
    let event = BattleEvent::BuffAdded(crate::engine::event::payload::BuffChangeEvent {
        source_uid: 20,
        target_uid: 20,
        buff_uid: 1,
        buff_id: 1,
        before_amount: 0,
        after_amount: 1,
        added_totals: None,
        act_id: 0,
        act_value: 0,
        replaced_fixed_max_hp: None,
        replaced_buff_id: None,
        depleted_by: None,
        expiry: crate::engine::event::payload::BuffExpiry::None,
    });

    let emission = emit_ops(
        SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into(),
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut SkillExecution::new(TargetContext::default()),
        &SkillOpTrigger::Event(event),
    )
    .unwrap();

    assert_eq!(emission.target_uid, Some(10));
}

#[test]
fn active_child_skill_enters_the_phase_required_by_an_owner_passive() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![1_249_101],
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
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 12_410_011,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.phase = Some(SkillPhase::AdditionalDamage);
    invocation.target = SkillTarget::Explicit(-1);
    let mut execution = SkillExecution::new(TargetContext::default());
    execution.configured_targets = Some(vec![-1]);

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

    assert_eq!(
        emission.continuation.and_then(|next| next.phase),
        Some(SkillPhase::AfterDamage)
    );
}

#[test]
fn after_damage_use_skill_star_6208_grants_moxie_on_rank_two_and_three() {
    use crate::engine::{
        event::payload::BattleEvent,
        skill::action::{SkillActionEvent, SkillPhase},
    };

    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(1_000),
        ex_point: Some(0),
        ex_point_max: Some(5),
        passive_skill: vec![61048],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1), entity(11, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    assert!(catalog.issues(61048).is_empty());

    for (source_uid, phase, rank, expected_10, expected_11) in [
        (10, SkillPhase::AfterDamage, 1, 0, 0),
        (10, SkillPhase::AfterDamage, 0, 0, 0),
        (10, SkillPhase::AfterHit, 2, 0, 0),
        (10, SkillPhase::AfterDamage, 2, 1, 0),
        (10, SkillPhase::AfterDamage, 3, 2, 0),
        (11, SkillPhase::AfterDamage, 2, 2, 1),
    ] {
        crate::engine::runtime::drain::run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            BattleEvent::SkillAction(SkillActionEvent {
                attack_afflatus: Default::default(),
                trigger: Default::default(),
                source_uid,
                card_index: 1,
                skill_id: 31460113,
                target_uid: -1,
                target_uids: vec![-1],
                attacked_target_uids: vec![-1],
                phase,
                skill_slot: 1,
                is_attack: true,
                rank,
                skill_type: 1,
                effect_tag: 1,
                assassinate: false,
                ignore_riposte: false,
                damage_amount: 100,
                kill_count: 0,
                crit_count: 0,
                guard_break_count: 0,
                additional_moxie: 0,
                extra_skill_kind: 0,
                mode: SkillExecutionMode::Active,
                teammate_injury_count: 0,
                teammate_injury_count_not_reset: 0,
                team_injury_count_round: 0,
                card_enchants: Vec::new(),
                buff_additions: Box::default(),
            }),
        )
        .unwrap();
        assert_eq!(managers.ex_point.get(10), expected_10);
        assert_eq!(managers.ex_point.get(11), expected_11);
    }
}

#[test]
fn after_damage_use_skill_star_6208_inherits_multi_targets_and_supports_rank_one() {
    use crate::engine::{
        event::payload::BattleEvent,
        skill::action::{SkillActionEvent, SkillPhase},
    };

    crate::test_support::init_config();
    let entity = |uid, team_type, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(1_000),
        ex_point: Some(3),
        ex_point_max: Some(5),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, vec![1053202037]), entity(11, 1, vec![62010])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, Vec::new()),
                entity(-2, 2, Vec::new()),
                entity(-3, 2, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    assert!(catalog.issues(1053202037).is_empty());
    assert!(catalog.issues(62010).is_empty());

    let dispatch =
        |managers: &mut BattleManagers, source_uid, target_uids: Vec<i64>, rank, effect_tag| {
            let target_uid = target_uids[0];
            crate::engine::runtime::drain::run_event(
                managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext {
                    current_round: 1,
                    ..Default::default()
                },
                BattleEvent::SkillAction(SkillActionEvent {
                    attack_afflatus: Default::default(),
                    trigger: Default::default(),
                    source_uid,
                    card_index: 1,
                    skill_id: 31460113,
                    target_uid,
                    target_uids,
                    attacked_target_uids: Vec::new(),
                    phase: SkillPhase::AfterDamage,
                    skill_slot: 1,
                    is_attack: effect_tag == 1,
                    rank,
                    skill_type: 1,
                    effect_tag,
                    assassinate: false,
                    ignore_riposte: false,
                    damage_amount: 0,
                    kill_count: 0,
                    crit_count: 0,
                    guard_break_count: 0,
                    additional_moxie: 0,
                    extra_skill_kind: 0,
                    mode: SkillExecutionMode::Active,
                    teammate_injury_count: 0,
                    teammate_injury_count_not_reset: 0,
                    team_injury_count_round: 0,
                    card_enchants: Vec::new(),
                    buff_additions: Box::default(),
                }),
            )
            .unwrap();
        };

    // Non-matching rank/effect_tag do not inflict Flinch (90101).
    dispatch(&mut managers, 10, vec![-1, -2, -3], 1, 1);
    dispatch(&mut managers, 10, vec![-1, -2, -3], 0, 1);
    dispatch(&mut managers, 10, vec![-1, -2, -3], 3, 4);
    for uid in [-1, -2, -3] {
        assert_eq!(managers.buff.buff_id_amount(uid, 90101), 0);
    }

    // Rank 2 and rank 3 casts with matching effect_tag inflict Flinch on every target_uid.
    dispatch(&mut managers, 10, vec![-1, -2, -3], 2, 1);
    for uid in [-1, -2, -3] {
        assert_eq!(managers.buff.buff_id_amount(uid, 90101), 2);
    }
    dispatch(&mut managers, 10, vec![-1, -2, -3], 3, 2);
    for uid in [-1, -2, -3] {
        assert_eq!(managers.buff.buff_id_amount(uid, 90101), 5);
    }

    // Positive rank-1 firing on 62010 (Moxie -1 on 1-star incantation, ignored on rank 2).
    dispatch(&mut managers, 11, vec![-1], 2, 1);
    assert_eq!(managers.ex_point.get(11), 3);
    dispatch(&mut managers, 11, vec![-1], 1, 1);
    assert_eq!(managers.ex_point.get(11), 2);
}

#[test]
fn apply_event_context_sets_and_clears_judged_skill_rank_for_use_big_skill_like_3_rank() {
    use crate::engine::{
        event::payload::BattleEvent,
        skill::action::{SkillActionEvent, SkillPhase},
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ex_skill: Some(31040131),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(30870303),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let make_event = |skill_id, rank| {
        BattleEvent::SkillAction(SkillActionEvent {
            attack_afflatus: Default::default(),
            trigger: Default::default(),
            source_uid: 10,
            card_index: 1,
            skill_id,
            target_uid: 10,
            target_uids: vec![10],
            attacked_target_uids: Vec::new(),
            phase: SkillPhase::Immediate,
            skill_slot: 3,
            is_attack: false,
            rank,
            skill_type: 0,
            effect_tag: 0,
            assassinate: false,
            ignore_riposte: false,
            damage_amount: 0,
            kill_count: 0,
            crit_count: 0,
            guard_break_count: 0,
            additional_moxie: 0,
            extra_skill_kind: 0,
            mode: SkillExecutionMode::Active,
            teammate_injury_count: 0,
            teammate_injury_count_not_reset: 0,
            team_injury_count_round: 0,
            card_enchants: Vec::new(),
            buff_additions: Box::default(),
        })
    };

    let mut context = TargetContext::default();
    crate::engine::runtime::skill::invoke::apply_event_context(
        &managers,
        &catalog,
        &mut context,
        &make_event(31040131, 0),
    );
    assert_eq!(context.judged_skill_rank, Some(3));

    // A subsequent ranked cast must clear any prior judged_skill_rank rather than leaking Some(3).
    crate::engine::runtime::skill::invoke::apply_event_context(
        &managers,
        &catalog,
        &mut context,
        &make_event(31040122, 2),
    );
    assert_eq!(context.judged_skill_rank, None);
}

#[test]
fn apply_event_context_populates_judged_skill_rank_for_skill_action_and_hit() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(1001),
                    buff_id: Some(30950122), // SkillLevelJudgeAdd (789)
                    from_uid: Some(10),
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
                position: Some(1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30970252, 30970231], []);

    let mut action_ctx = TargetContext::default();
    crate::engine::runtime::skill::invoke::apply_event_context(
        &managers,
        &catalog,
        &mut action_ctx,
        &BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
            attack_afflatus: Default::default(),
            trigger: crate::engine::skill::action::SkillTrigger::None,
            source_uid: 10,
            card_index: 1,
            skill_id: 30970252,
            target_uid: -1,
            target_uids: vec![-1],
            attacked_target_uids: vec![-1],
            phase: SkillPhase::AfterHit,
            skill_slot: 0,
            is_attack: true,
            rank: 2,
            skill_type: 1,
            effect_tag: 1,
            assassinate: false,
            ignore_riposte: false,
            damage_amount: 100,
            kill_count: 0,
            crit_count: 0,
            guard_break_count: 0,
            additional_moxie: 0,
            extra_skill_kind: 1,
            mode: SkillExecutionMode::Active,
            teammate_injury_count: 0,
            teammate_injury_count_not_reset: 0,
            team_injury_count_round: 0,
            card_enchants: Vec::new(),
            buff_additions: Box::new([]),
        }),
    );
    assert_eq!(action_ctx.judged_skill_rank, Some(3));

    let mut hit_ctx = TargetContext::default();
    crate::engine::runtime::skill::invoke::apply_event_context(
        &managers,
        &catalog,
        &mut hit_ctx,
        &BattleEvent::Hit(crate::engine::event::payload::HitEvent {
            origin: crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::Behavior,
                key: crate::engine::skill::rule::DefinitionKey::new(10006, "Damage"),
            },
            source_uid: 10,
            target_uid: -1,
            skill_id: 30970252,
            amount: 100,
            resolved_damage: 100,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: false,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            action_receipts: Vec::new(),
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        }),
    );
    assert_eq!(hit_ctx.judged_skill_rank, Some(3));
}

#[test]
fn active_dispatch_setup_propagates_use_big_skill_like_3_rank_to_attack_modifiers() {
    use crate::engine::skill::action::SkillModifiers;
    use crate::engine::skill::behavior::rate::{
        PassiveHitScope, RateRuntime, emit_passive_hit_attributes,
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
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
                ex_skill: Some(31160131),
                skill_group1: vec![31160111, 31160112, 31160113],
                passive_skill: vec![370002080],
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(30870303),
                    from_uid: Some(10),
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
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31160131, 31160111, 370002080],
        [30870303],
    );
    let mut determinism = RoundDeterminism::default();

    let mut ultimate: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31160131,
    }
    .into();
    ultimate.card_index = 1;
    ultimate.mode = SkillExecutionMode::Active;
    ultimate.target = SkillTarget::Explicit(-1);
    let mut execution = SkillExecution::new(TargetContext::default());

    emit_ops(
        ultimate,
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert_eq!(execution.context.active_skill_rank, 0);
    assert_eq!(execution.context.judged_skill_rank, Some(3));

    let mut modifiers = SkillModifiers::default();
    let mut hit_context = execution.context;
    hit_context.hit_source_uid = 10;
    hit_context.hit_target_uid = -1;
    hit_context.runtime_target_uid = -1;
    emit_passive_hit_attributes(
        &mut modifiers,
        10,
        31160131,
        &[370002080],
        RateRuntime {
            effects: &catalog,
            managers: &managers,
            pool: &pool,
            context: hit_context,
        },
        &mut determinism,
        PassiveHitScope::default(),
    );
    assert_eq!(
        modifiers.caster_penetration, 80,
        "expected 370002080 Penetration +80 on rank-3-judged ultimate, got caster_penetration={} attack_attributes={:?}",
        modifiers.caster_penetration, modifiers.attack_attributes
    );

    // A subsequent ranked cast must clear judged_skill_rank rather than leaking Some(3).
    let mut rank_1: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31160111,
    }
    .into();
    rank_1.card_index = 2;
    rank_1.mode = SkillExecutionMode::Active;
    rank_1.target = SkillTarget::Explicit(-1);
    emit_ops(
        rank_1,
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert_eq!(execution.context.active_skill_rank, 1);
    assert_eq!(execution.context.judged_skill_rank, None);
}
