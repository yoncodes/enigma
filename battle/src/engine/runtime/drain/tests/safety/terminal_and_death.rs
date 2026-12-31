use super::*;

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

#[test]
fn self_lethal_attack_skips_deferred_beat_back_and_buff_consumption_in_non_terminal_fight() {
    crate::test_support::init_config();
    let entity = |uid, team_type, position, hp, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(hp),
        ex_point: Some(0),
        ex_point_max: Some(5),
        buffs,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(
                10,
                1,
                1,
                10_000,
                vec![sonettobuf::BuffInfo {
                    uid: Some(101),
                    buff_id: Some(312101216),
                    from_uid: Some(10),
                    duration: Some(1),
                    ..Default::default()
                }],
            )],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, 1, 100, Vec::new()),
                entity(-2, 2, 2, 1_000, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };

    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [104332132, 312191113], [312101216]);

    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 104332132,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(10);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(attack)],
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 0);
    assert!(managers.terminal_outcome().is_none());
    assert!(
        managers.buff.has_buff_id(10, 312101216),
        "312101216 must not be consumed when attacker dies before AfterAction"
    );
    assert!(
        !result.events.iter().any(|event| matches!(
            event,
            BattleEvent::SkillAction(action) if action.skill_id == 312191113
        )),
        "paired 302:BeatBack riposte must not fire against a dead attacker"
    );
    fn has_beatback_frame(frames: &[crate::engine::runtime::record::SemanticFrame]) -> bool {
        frames.iter().any(|frame| {
            matches!(
                frame.owner,
                FrameOwner::BuffAct {
                    buff_id: 312101216,
                    ..
                }
            ) || frame.items.iter().any(|item| {
                matches!(
                    item,
                    crate::engine::runtime::record::FrameItem::Child(child)
                        if has_beatback_frame(std::slice::from_ref(child))
                )
            })
        })
    }
    assert!(
        !has_beatback_frame(&result.frames),
        "skipped 302:BeatBack must not open a BuffAct frame"
    );
}

#[test]
fn terminal_admits_winner_non_attack_after_action_reaction() {
    crate::test_support::init_config();
    let entity = |uid, team_type, position, hp, attack, passives, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(hp),
        ex_point: Some(0),
        ex_point_max: Some(5),
        passive_skill: passives,
        buffs,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(
                10,
                1,
                1,
                10_000,
                1_000,
                vec![31570141],
                vec![sonettobuf::BuffInfo {
                    uid: Some(101),
                    buff_id: Some(31570003),
                    from_uid: Some(10),
                    layer: Some(2),
                    ..Default::default()
                }],
            )],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 100, 1, Vec::new(), Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [104332132, 31570141, 31570124],
        [31570003],
    );
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 104332132,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(10);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 104331100,
            ..Default::default()
        },
        [RuleOp::Skill(attack)],
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(
        managers.terminal_outcome(),
        Some(crate::engine::round::outcome::BattleOutcome::Victory)
    );
    assert!(
        result.events.iter().any(|event| matches!(
            event,
            BattleEvent::SkillAction(action) if action.source_uid == 10 && action.skill_id == 31570124
        )),
        "winning team non-attack 31570141 -> 31570124 reaction must execute after terminal commit"
    );
    assert!(managers.hp.current(10) > 1_000);
}
