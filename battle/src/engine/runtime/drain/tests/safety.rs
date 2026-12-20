use super::*;

fn queued(op: RuleOp) -> QueuedOp {
    QueuedOp {
        op,
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: None,
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }
}

#[test]
fn failed_once_per_action_condition_remains_eligible_until_it_fires() {
    let condition_key = DefinitionKey::new(1209, "LifeLess");
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 2340,
    }
    .into();
    invocation.condition_key = Some(condition_key);
    invocation.condition_slots = Some(1).into();
    invocation.reaction_batch_id = Some(0);
    invocation.reaction_action_path = Some(vec![0]);
    let mut state = DrainState::new(TargetContext::default());

    assert!(!reaction_already_fired(&mut state, &invocation));
    assert!(!reaction_already_fired(&mut state, &invocation));

    mark_reaction_fired(&mut state, &invocation, 1, condition_key);

    assert!(reaction_already_fired(&mut state, &invocation));
}

#[test]
fn canceling_an_action_releases_its_held_after_action_casts() {
    let rule = ConfiguredRuleKey::new(200, 2, DefinitionKey::new(60135, "ShellUseSkill"));
    let mut managers = BattleManagers::default();
    assert!(managers.advance_configured_rule_progress_until_cast(10, rule, 1, 1));

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    invocation.start = crate::engine::skill::action::SkillStart::AfterCurrentAction;
    invocation.release_progress = Some(rule);

    let action_path = vec![0];
    let mut state = DrainState::new(TargetContext::default());
    state.open_action(action_path.clone());
    state.push_after_action_cast(action_path.clone(), None, queued(RuleOp::Skill(invocation)));

    let current: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    cancel_invocation_progress(&mut managers, &mut state, Some(&action_path), &current);

    assert!(managers.advance_configured_rule_progress_until_cast(10, rule, 1, 1));
    assert!(!state.action_in_progress(&action_path));
    assert!(state.take_after_action_casts(&action_path).is_empty());
}

#[test]
fn retired_followup_releases_its_cleanup_before_the_next_cast() {
    let action_path = vec![0];
    let mut state = DrainState::new(TargetContext::default());
    state.open_action(action_path.clone());
    let cast = |skill_id| {
        queued(RuleOp::Skill(
            SkillRequest {
                source_uid: 10,
                skill_id,
            }
            .into(),
        ))
    };
    let mut retired = cast(100);
    retired.subscriber = Some(SubscriberContext::for_skill(10, 100));
    state.push_after_hit_cast(action_path.clone(), retired);
    let cleanup = RuleOp::Command(BattleCommand::Buff(BuffCommand::ForceExpire(BuffRemove {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60010, "DisperseForce2"),
        },
        target_uid: 10,
        selector: BuffRemoveSelector::IdOrType(30810109),
    })));
    assert!(
        state
            .bind_followup_cleanup(&action_path, queued(cleanup.clone()))
            .is_none()
    );
    state.push_after_hit_cast(action_path.clone(), cast(200));
    state.retire_replaced_subscriber_casts(10, [200]);

    let released = state.take_after_action_casts(&action_path);
    assert_eq!(released.len(), 2);
    assert_eq!(released[0].1.op, cleanup);
    assert!(matches!(&released[1].1.op, RuleOp::Skill(skill) if skill.plan.skill_id == 200));
}

#[test]
fn repeated_capped_state_commands_commit_cumulative_absolute_markers() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3146),
                current_hp: Some(1),
                buffs: vec![BuffInfo {
                    uid: Some(1006),
                    buff_id: Some(31460143),
                    from_uid: Some(10),
                    act_info: vec![sonettobuf::BuffActInfo {
                        act_id: Some(1139),
                        param: vec![70_000],
                        str_param: Some(String::new()),
                    }],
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
    let command = RuleOp::Command(BattleCommand::Buff(BuffCommand::AccumulateCappedActState(
        crate::engine::manager::buff::BuffAccumulateCappedActState {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60298, "AddMeiLeiErCharge"),
            },
            target_uid: 10,
            buff_uid: 1006,
            act_id: 1139,
            delta: 40_000,
            maximum: 150_000,
        },
    )));
    let mut queue = VecDeque::from([queued(command.clone()), queued(command)]);

    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        Vec::new(),
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    let markers = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Buff(changes) => changes.act_info_markers.first(),
            _ => None,
        })
        .map(|marker| marker.params[0])
        .collect::<Vec<_>>();
    assert_eq!(markers, vec![110_000, 150_000]);
    assert_eq!(
        managers.buff.snapshot(10, 1006).unwrap().act_info[0].param,
        [150_000]
    );
}

fn entity(uid: i64, model_id: i32, hp: i32, passive_skill: Vec<i32>) -> FightEntityInfo {
    FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(hp),
        ex_point: Some(0),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn dead_slot(behavior: ParsedBehavior) -> SkillEffectSlot {
    let mut slot = SkillEffectSlot::new(behavior, TargetRequest::self_only());
    slot.conditions = vec![ParsedCondition {
        opcode: 812,
        type_name: "Dead".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(812, "Dead", &[]).unwrap(),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    slot
}

fn death_reaction_result(heal: bool) -> (BattleManagers, DrainResult) {
    crate::test_support::init_config();
    let mut target = entity(-1, 30111005, 1, vec![300]);
    target.ex_point_max = Some(5);
    let fight = Fight {
        battle_id: Some(301110),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut slots = vec![dead_slot(ParsedBehavior::from_spec(
        BehaviorSpec::new(20002, "AddExPoint"),
        vec![1],
        Vec::new(),
    ))];
    if heal {
        slots.push(dead_slot(ParsedBehavior::from_spec(
            BehaviorSpec::new(20001, "Heal"),
            vec![1],
            vec!["1".into()],
        )));
    }
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 300,
        slots,
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(200, 1_000);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(-1);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 301110,
            ..Default::default()
        },
        [RuleOp::Skill(attack)],
    )
    .unwrap();
    (managers, result)
}

#[test]
fn drain_budget_rejects_unbounded_work_and_recursion() {
    let mut budget = DrainBudget {
        remaining_operations: 1,
    };

    assert_eq!(budget.consume(0), Ok(()));
    assert_eq!(budget.consume(0), Err(DrainError::OperationLimitExceeded));
    assert_eq!(
        DrainBudget {
            remaining_operations: 1,
        }
        .consume(MAX_DRAIN_DEPTH),
        Err(DrainError::RecursionLimitExceeded)
    );
}

#[test]
fn drain_state_preserves_deferred_order_and_empty_release_points() {
    let mut state = DrainState::new(TargetContext::default());
    let action_path = vec![0];
    let skill = |skill_id| {
        queued(RuleOp::Skill(
            SkillRequest {
                source_uid: 10,
                skill_id,
            }
            .into(),
        ))
    };

    state.defer_after_hit(Some(&action_path), vec![skill(1)]);
    state.defer_after_hit(Some(&action_path), vec![skill(2)]);
    let skill_ids = state
        .take_after_hit(Some(&action_path))
        .unwrap()
        .into_iter()
        .map(|queued| match queued.op {
            RuleOp::Skill(invocation) => invocation.plan.skill_id,
            _ => unreachable!("test queue contains only skill invocations"),
        })
        .collect::<Vec<_>>();
    assert_eq!(skill_ids, vec![2, 1]);

    state.defer_after_hit(Some(&action_path), Vec::new());
    assert_eq!(
        state
            .take_after_hit(Some(&action_path))
            .map(|queued| queued.len()),
        Some(0)
    );
}

#[test]
fn nested_drain_restores_depth_after_error() {
    let fight = Fight::default();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut result = DrainResult::default();
    let mut state = DrainState::new(TargetContext::default());

    let error = drain_nested_queue(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        VecDeque::from([queued(RuleOp::ModifyActiveSkillTargets {
            additional_count: 1,
        })]),
        &mut result,
        &mut state,
    )
    .unwrap_err();

    assert!(matches!(error, DrainError::MissingActiveSkillContext));
    assert_eq!(state.depth(), 0);
}

#[test]
fn death_settlement_restores_depth_after_nested_error() {
    let fight = Fight::default();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut result = DrainResult::default();
    let mut state = DrainState::new(TargetContext::default());

    let error = drain_death_settlement_queue(
        crate::engine::runtime::drain::DrainAccess {
            managers: &mut managers,
            pool: &pool,
            catalog: &SkillEffectCatalog::default(),
            determinism: &mut RoundDeterminism::default(),
            result: &mut result,
            state: &mut state,
        },
        VecDeque::from([queued(RuleOp::ModifyActiveSkillTargets {
            additional_count: 1,
        })]),
        &[],
    )
    .unwrap_err();

    assert!(matches!(error, DrainError::MissingActiveSkillContext));
    assert_eq!(state.depth(), 0);
    assert!(!state.defeats.in_progress());
}

#[test]
fn missing_buff_act_definition_preserves_exact_runtime_identity() {
    assert_eq!(
        required_buff_act_definition(Some(999_999), "MissingExactType").unwrap_err(),
        DrainError::MissingBuffActDefinition {
            opcode: Some(999_999),
            type_name: "MissingExactType".to_owned(),
        }
    );
}

#[test]
fn dead_passive_nonheal_then_heal_prevents_terminal() {
    let (managers, result) = death_reaction_result(true);

    let resource = result
        .events
        .iter()
        .position(|event| {
            matches!(
                event,
                BattleEvent::ExPointChanged(change) if change.source_uid == -1
            )
        })
        .unwrap();
    let heal = result
        .events
        .iter()
        .position(|event| {
            matches!(
                event,
                BattleEvent::HpHealed {
                    source_uid: -1,
                    target_uid: -1,
                    amount: 1,
                    ..
                }
            )
        })
        .unwrap();
    assert!(resource < heal);
    assert_eq!(managers.hp.current(-1), 1);
    assert!(
        !result
            .events
            .iter()
            .any(|event| matches!(event, BattleEvent::BattleTerminalCommitted { .. }))
    );
}

#[test]
fn dead_passive_without_heal_commits_terminal_once() {
    let (managers, result) = death_reaction_result(false);

    assert_eq!(managers.hp.current(-1), 0);
    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::ExPointChanged(change) if change.source_uid == -1
    )));
    assert_eq!(
        result
            .events
            .iter()
            .filter(|event| matches!(event, BattleEvent::BattleTerminalCommitted { .. }))
            .count(),
        1
    );
}

#[test]
fn terminal_skips_unstarted_losing_subscribers_by_presentation_frame_owner() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, 100, Vec::new()),
                entity(-2, 3, 100, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let trigger = SkillOpTrigger::Event(BattleEvent::Kind(
        crate::engine::event::kind::EventKind::TargetAttacked,
    ));
    let owner = FrameOwner::BuffAct {
        owner_uid: -1,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30,
        key: DefinitionKey::new(1028, "RealDamageKill"),
    };
    let cases = [
        ("Command", FrameOwner::Command),
        (
            "EventEffect",
            FrameOwner::EventEffect {
                source_uid: 10,
                target_uid: -2,
            },
        ),
    ];
    for (label, losing_frame_owner) in cases {
        let mut managers = BattleManagers::seeded(&fight);
        assert!(managers.commit_terminal(crate::engine::round::outcome::BattleOutcome::Victory));
        let mut frames = Vec::new();
        let path = push_root(&mut frames, owner.clone(), frame_trigger(&trigger));
        let mut queue = VecDeque::from([
            QueuedOp {
                op: RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult::new(
                    -1,
                    sonettobuf::effect_type_enum::EffectType::Realdamagekill as i32,
                    9999,
                    0,
                )),
                trigger: trigger.clone(),
                skill_execution: None,
                frame_path: None,
                parent_path: None,
                frame_group: Some(Rc::new(RefCell::new(Some(path.clone())))),
                independent_parent_group: None,
                frame_owner: Some(owner.clone()),
                subscriber: Some(SubscriberContext::new(-1)),
                caster_frame: None,
            },
            QueuedOp {
                op: RuleOp::Command(BattleCommand::ExPoint(ExPointCommand::Change(
                    ExPointChange {
                        origin: CommandOrigin {
                            domain: RuleDomain::Behavior,
                            key: DefinitionKey::new(0, "QueuedLoserTest"),
                        },
                        source_uid: -2,
                        target_uid: -2,
                        delta: 1,
                        config_effect: 0,
                        effect_type: 0,
                    },
                ))),
                trigger: trigger.clone(),
                skill_execution: None,
                frame_path: Some(path),
                parent_path: None,
                frame_group: Some(Rc::new(RefCell::new(None))),
                independent_parent_group: None,
                frame_owner: Some(losing_frame_owner),
                subscriber: Some(SubscriberContext::new(-2)),
                caster_frame: None,
            },
        ]);

        let result = drain_queue(
            BattleAccess::new(
                &mut managers,
                &pool,
                &SkillEffectCatalog::default(),
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            &mut queue,
            frames,
            DefenderCardCleanupOwner::DeathAction,
        )
        .unwrap();

        assert!(
            result.outcomes.iter().any(|outcome| matches!(
                outcome,
                RuleOutcome::BuffFeatureMarker(marker)
                    if marker.target_uid == -1
                        && marker.effect_type
                            == sonettobuf::effect_type_enum::EffectType::Realdamagekill as i32
            )),
            "populated group must remain allowed for {label}"
        );
        assert!(
            !result.events.iter().any(|event| matches!(
                event,
                BattleEvent::ExPointChanged(change) if change.source_uid == -2
            )),
            "unstarted losing subscriber must be skipped for {label}"
        );
    }
}

#[test]
fn terminal_allows_a_selected_conduit_device_skill_to_finish() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    assert!(managers.commit_terminal(crate::engine::round::outcome::BattleOutcome::Victory));
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        )],
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Device;

    run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        Default::default(),
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 1);
}

#[test]
fn lethal_damage_is_settled_after_a_configured_survival_reaction() {
    crate::test_support::init_config();
    let entity = |uid, model_id, hp| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut defender =
        crate::engine::fight::defender::Defender::test_monster(30111001, -1, 1, 2).unwrap();
    defender.current_hp = Some(1);
    defender.attr = Some(HeroAttribute {
        hp: Some(1),
        attack: Some(100),
        ..Default::default()
    });
    defender.base_attr = defender.attr;
    defender.passive_skill.push(530000151);
    let fight = Fight {
        battle_id: Some(301110),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run_command_group(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 301110,
            ..Default::default()
        },
        [RuleOp::Command(BattleCommand::Hp(
            crate::engine::manager::hp::HpCommand::Damage(crate::engine::manager::hp::HpDamage {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(0, "TestDamage"),
                },
                source_uid: 10,
                target_uid: -1,
                amount: 1,
                config_effect: 1,
                effect_kind: crate::engine::manager::hp::DamageEffectKind::Normal,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: crate::engine::manager::hp::HurtInfoData {
                    from_uid: 10,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 1,
                    effect_id: 1,
                    skill_id: 1,
                    damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: 0,
                    display_amount: None,
                },
                leech: None,
            }),
        ))],
    )
    .unwrap();

    fn contains_death(frame: &SemanticFrame) -> bool {
        frame.items.iter().any(|item| match item {
            crate::engine::runtime::record::FrameItem::Change(change) => {
                matches!(change.as_ref(), BattleChange::Death(_))
            }
            crate::engine::runtime::record::FrameItem::Child(child) => contains_death(child),
            crate::engine::runtime::record::FrameItem::Cue(_) => false,
        })
    }

    assert_eq!(managers.entity.model_id(-1), Some(30111005));
    assert!(managers.hp.current(-1) > 0);
    assert!(
        managers
            .entity
            .passive_override(-1)
            .is_some_and(|skills| skills.contains(&530000151))
    );
    assert!(result.outcomes.iter().any(|outcome| matches!(
        outcome,
        RuleOutcome::Buff(changes)
            if changes.change.rejected.as_ref().is_some_and(|rejected|
                rejected.buff.buff_id == Some(530000111)
                    && rejected.blocker_buff_id() == 530000417
            )
    )));
    assert!(!result.frames.iter().any(contains_death));
    assert!(
        !result
            .events
            .iter()
            .any(|event| matches!(event, BattleEvent::BattleTerminalCommitted { .. }))
    );
}

#[test]
fn lethal_deferred_hit_applies_progress_before_damage_and_terminal_commit() {
    crate::test_support::init_config();
    let entity = |uid, model_id, hp, attack| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(hp),
        ex_point: Some(0),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut target = entity(-1, 30111005, 1_000, 1);
    target.current_hp = Some(112);
    target.buffs = vec![BuffInfo {
        uid: Some(3),
        buff_id: Some(119381118),
        from_uid: Some(-1),
        count: Some(1),
        ..Default::default()
    }];
    let fight = Fight {
        battle_id: Some(301110),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1_000, 1_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target],
            ..Default::default()
        }),
        progress_list: vec![sonettobuf::FightProgressInfo {
            id: Some(8),
            max: Some(100),
            value: Some(0),
            show_id: Some(10),
            skill_id: Some(119381117),
        }],
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(200, 1_000);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(-1);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 301110,
            ..Default::default()
        },
        [RuleOp::Skill(attack)],
    )
    .unwrap();

    fn collect_changes<'a>(frame: &'a SemanticFrame, changes: &mut Vec<&'a BattleChange>) {
        for item in &frame.items {
            match item {
                crate::engine::runtime::record::FrameItem::Change(change) => changes.push(change),
                crate::engine::runtime::record::FrameItem::Child(child) => {
                    collect_changes(child, changes)
                }
                crate::engine::runtime::record::FrameItem::Cue(_) => {}
            }
        }
    }
    let mut changes = Vec::new();
    for frame in &result.frames {
        collect_changes(frame, &mut changes);
    }
    let progress_index = changes
        .iter()
        .position(|change| matches!(change, BattleChange::FightProgressValue(change) if change.after.id == 8))
        .unwrap();
    let hp_index = changes
        .iter()
        .position(|change| matches!(change, BattleChange::Hp(change) if change.target_uid == -1 && change.damage.is_some()))
        .unwrap();
    let BattleChange::FightProgressValue(progress) = changes[progress_index] else {
        unreachable!();
    };
    let BattleChange::Hp(hp) = changes[hp_index] else {
        unreachable!();
    };
    let damage = hp.damage.unwrap().amount;
    assert!(damage > hp.applied_damage());
    assert_eq!(
        progress.delta,
        i32::try_from(i64::from(damage) * 9 / 1000).unwrap()
    );
    assert!(progress_index < hp_index);
    assert_eq!(
        managers.fight_progress.get(8).unwrap().value,
        progress.delta
    );
    assert!(
        result
            .events
            .iter()
            .any(|event| matches!(event, BattleEvent::BattleTerminalCommitted { .. }))
    );
}

#[test]
fn terminal_commit_keeps_winner_reactions_and_completes_the_current_action() {
    crate::test_support::init_config();
    let entity = |uid, model_id, hp, passive_skill| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(hp),
        ex_point: Some(0),
        ex_point_max: Some(5),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut terminal_target = entity(-1, 30111005, 1, Vec::new());
    terminal_target.buffs = vec![BuffInfo {
        uid: Some(3),
        buff_id: Some(302),
        from_uid: Some(-1),
        count: Some(1),
        ..Default::default()
    }];
    let fight = Fight {
        battle_id: Some(301110),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100, vec![100])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![terminal_target, entity(-2, 2, 100, vec![101])],
            ..Default::default()
        }),
        ..Default::default()
    };
    let death_slot = |opcode, type_name: &str| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![ParsedCondition {
            opcode,
            type_name: type_name.to_owned(),
            kind: crate::engine::skill::condition::registry::parse(opcode, type_name, &[]).unwrap(),
            raw_args: Vec::new(),
        }];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![death_slot(86, "EnemyDead")],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 101,
        slots: vec![death_slot(17, "TeammateDead")],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(200, 1_000);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(-1);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 301110,
            ..Default::default()
        },
        [RuleOp::Skill(attack.clone())],
    )
    .unwrap();

    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::ExPointChanged(change) if change.source_uid == 10
    )));
    let losing_reaction = result
        .events
        .iter()
        .position(|event| {
            matches!(
                event,
                BattleEvent::ExPointChanged(change) if change.source_uid == -2
            )
        })
        .unwrap();
    let terminal_commit = result
        .events
        .iter()
        .position(|event| matches!(event, BattleEvent::BattleTerminalCommitted { .. }))
        .unwrap();
    assert!(losing_reaction < terminal_commit);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|event| matches!(event, BattleEvent::BattleTerminalCommitted { .. }))
            .count(),
        1
    );
    assert!(result.outcomes.iter().any(|outcome| matches!(
        outcome,
        RuleOutcome::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::ActionCompleted(action)
        ) if action.source_uid == 10 && action.skill_id == 200
    )));
    assert!(managers.buff.snapshot(-1, 3).is_some());

    let next = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 301110,
            ..Default::default()
        },
        [RuleOp::Skill(attack)],
    )
    .unwrap();
    assert!(!next.events.iter().any(|event| matches!(
        event,
        BattleEvent::BattleTerminalCommitted { .. } | BattleEvent::SkillAction(_)
    )));
}

#[test]
fn teammate_dead_ignores_observers_felled_in_the_same_aoe_batch() {
    crate::test_support::init_config();
    let entity = |uid, hp, passive_skill| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        ex_point: Some(0),
        ex_point_max: Some(5),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 1, vec![101]),
                entity(-2, 1, vec![101]),
                entity(-3, 500, vec![101]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut teammate_dead_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![2], Vec::new()),
        TargetRequest::self_only(),
    );
    teammate_dead_slot.conditions = vec![ParsedCondition {
        opcode: 17,
        type_name: "TeammateDead".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(17, "TeammateDead", &[]).unwrap(),
        raw_args: Vec::new(),
    }];
    teammate_dead_slot.compiled_route =
        ConditionRoute::compile(&teammate_dead_slot.conditions, Default::default());

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 101,
        slots: vec![teammate_dead_slot],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(200, 1_000);
    catalog.insert_logic_target(200, 202);

    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(-1);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(attack)],
    )
    .unwrap();

    let reacted_owners = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::ExPointChanged(change) => Some(change.source_uid),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(reacted_owners, vec![-3, -3]);
}
