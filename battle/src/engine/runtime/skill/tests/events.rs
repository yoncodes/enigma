use super::*;

mod assist_boss;
mod bullet;
mod mane;
mod previous_card_repeat;
mod relic;
mod resource;
mod ultimate_repeat;

fn attack_crit_route_catalog(condition_opcode: i32) -> SkillEffectCatalog {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![100]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: condition_opcode,
        type_name: "AttackCrit".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(condition_opcode, "AttackCrit", &[])
            .unwrap(),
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
    catalog
}

fn attack_crit_reaction(condition_opcode: i32) -> SkillInvocation {
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(condition_opcode, "AttackCrit"));
    invocation.phase = Some(SkillPhase::AfterDamage);
    invocation
}

fn skill_action_event(extra_skill_kind: i32, crit_count: i32) -> BattleEvent {
    BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 100,
        target_uid: 10,
        target_uids: vec![10],
        attacked_target_uids: vec![10],
        phase: SkillPhase::AfterDamage,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 1,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 1,
        kill_count: 0,
        crit_count,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    })
}

#[test]
fn teammate_count_damage_follows_the_parent_hits_in_order() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: [10, 11, 12, 13].map(entity).to_vec(),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [21, 22, 23].map(entity).to_vec(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.resync_current(22, 250);
    let pool = TargetPool::from_fight(&fight);
    let precision_correction = 7253803;
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [precision_correction], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: precision_correction,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(73208, "TeammateAliveNum"));
    invocation.phase = Some(SkillPhase::AfterDamage);
    let BattleEvent::SkillAction(mut action) = skill_action_event(0, 0) else {
        unreachable!()
    };
    action.target_uid = 22;
    action.target_uids = vec![22, 21, 23];
    action.attacked_target_uids = vec![22, 21];

    let mut determinism = RoundDeterminism::default();
    let mut execution = SkillExecution::new(TargetContext::default());
    let trigger = SkillOpTrigger::Event(BattleEvent::SkillAction(action));
    let mut hits = Vec::new();
    loop {
        let emission = emit_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut determinism,
            &mut execution,
            &trigger,
        )
        .unwrap();
        for op in emission.ops {
            if let RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) = op.op {
                hits.push((damage.target_uid, damage.amount));
                managers
                    .hp
                    .execute_command(HpCommand::Damage(damage))
                    .unwrap();
            }
        }
        let Some(continuation) = emission.continuation else {
            break;
        };
        invocation = continuation;
    }

    assert_eq!(hits, [(22, 300), (21, 300), (21, 300), (21, 300)]);
    assert_eq!(managers.hp.current(22), 0);
    assert_eq!(managers.hp.current(21), 100);
}

fn attack_crit_fight() -> Fight {
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn child_skills(ops: Vec<RuleOp>) -> Vec<SkillInvocation> {
    ops.into_iter()
        .filter_map(|op| match op {
            RuleOp::Skill(invocation) => Some(invocation),
            _ => None,
        })
        .collect()
}

#[test]
fn initial_attack_crit_emits_one_follow_up_child() {
    crate::test_support::init_config();
    let fight = attack_crit_fight();
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = attack_crit_route_catalog(30402);

    let children = child_skills(
        emit_all_ops(
            attack_crit_reaction(30402),
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(skill_action_event(0, 1)),
        )
        .unwrap(),
    );

    assert_eq!(children.len(), 1);
    assert_eq!(
        children[0].extra_skill_kind,
        Some(crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp)
    );
}

#[test]
fn critical_follow_up_does_not_recurse_or_exhaust_the_drain_budget() {
    crate::test_support::init_config();
    let fight = attack_crit_fight();
    let pool = TargetPool::from_fight(&fight);
    let catalog = attack_crit_route_catalog(30402);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(10);

    let result = crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            action_crit_count: 1,
            ..Default::default()
        },
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let completed_actions = result
        .outcomes
        .iter()
        .filter(|outcome| {
            matches!(
                outcome,
                crate::engine::runtime::executor::RuleOutcome::SkillLifecycle(
                    crate::engine::skill::action::SkillLifecycle::ActionCompleted(_)
                )
            )
        })
        .count();
    assert_eq!(completed_actions, 2);
}

#[test]
fn nearby_attack_crit_route_still_triggers_for_an_extra_action() {
    crate::test_support::init_config();
    let fight = attack_crit_fight();
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = attack_crit_route_catalog(30208);

    let children = child_skills(
        emit_all_ops(
            attack_crit_reaction(30208),
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(skill_action_event(2, 1)),
        )
        .unwrap(),
    );

    assert_eq!(children.len(), 1);
    assert_eq!(
        children[0].extra_skill_kind,
        Some(crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction)
    );
}

#[test]
fn standalone_critical_reaction_grants_one_stack_to_the_actor() {
    use crate::engine::skill::condition::extra::ExtraSkillKind;

    crate::test_support::init_config();
    let passive = 303004010;
    let fervor = 303004011;
    let mut fight = attack_crit_fight();
    fight.version = Some(7);
    let attacker = fight.attacker.as_mut().unwrap();
    attacker.entitys[0].passive_skill = vec![passive];
    attacker.entitys.push(FightEntityInfo {
        uid: Some(11),
        current_hp: Some(100),
        ..Default::default()
    });
    fight.defender = Some(FightTeam {
        entitys: [-1, -2]
            .into_iter()
            .map(|uid| FightEntityInfo {
                uid: Some(uid),
                current_hp: Some(100),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    });
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [passive], []);
    let mut managers = BattleManagers::seeded(&fight);

    for (phase, extra, crits, stacks) in [
        (SkillPhase::AfterDamage, 0, 2, 0),
        (SkillPhase::AfterHit, 0, 0, 0),
        (SkillPhase::AfterHit, 0, 2, 1),
        (SkillPhase::AfterHit, ExtraSkillKind::FollowUp.id(), 1, 2),
    ] {
        let BattleEvent::SkillAction(mut action) = skill_action_event(extra, crits) else {
            unreachable!();
        };
        action.phase = phase;
        action.target_uid = -1;
        action.target_uids = vec![-1, -2];
        action.attacked_target_uids = vec![-1, -2];
        crate::engine::runtime::drain::run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            BattleEvent::SkillAction(action),
        )
        .unwrap();
        assert_eq!(managers.buff.buff_id_amount(10, fervor), stacks);
        assert_eq!(managers.buff.buff_id_amount(11, fervor), 0);
        assert_eq!(managers.buff.buff_id_amount(-1, fervor), 0);
    }
}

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
fn attack_crit_target_attacked_triggers_on_critical_hits() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                passive_skill: vec![212000141],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [212000141], []);
    let make_hit = |is_crit, career_restraint| {
        BattleEvent::Hit(crate::engine::event::payload::HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(2, "Damage"),
            },
            source_uid: 10,
            target_uid: -1,
            skill_id: 100,
            amount: 100,
            resolved_damage: 100,
            shield_absorbed: 0,
            is_crit,
            career_restraint,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        })
    };

    for (is_crit, career_restraint, expected) in [
        (false, false, 0usize),
        (true, false, 1usize),
        (false, true, 0usize),
        (true, true, 1usize),
    ] {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: -1,
            skill_id: 212000141,
        }
        .into();
        invocation.condition_key = Some(DefinitionKey::new(30209, "AttackCrit"));
        let ops = emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(make_hit(is_crit, career_restraint)),
        )
        .unwrap();
        let fatigue_grants = ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                        if grant.buff_id == 23512
                )
            })
            .count();
        assert_eq!(fatigue_grants, expected);
    }
}
