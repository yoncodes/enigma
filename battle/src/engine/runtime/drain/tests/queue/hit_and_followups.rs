use super::*;

#[test]
fn active_hit_deferral_carries_its_primary_skill_hp_transaction() {
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(1, "SkillDamage"),
    };
    let hp_loss = |skill_id, target_uid| BattleEvent::HpLost {
        origin,
        source_uid: 10,
        skill_id,
        target_uid,
        amount: 100,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::None,
        buff_uid: None,
    };
    let hit = |skill_id, target_uid, damage_from| {
        BattleEvent::Hit(crate::engine::event::payload::HitEvent {
            origin,
            source_uid: 10,
            target_uid,
            skill_id,
            amount: 100,
            resolved_damage: 100,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: false,
            damage_from,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        })
    };
    let primary_loss = hp_loss(1, -1);
    let primary_hit = hit(1, -1, crate::engine::manager::hp::HurtDamageFromType::Skill);
    let shared = BattleEvent::DamageShared {
        origin,
        source_uid: 10,
        target_uid: -2,
        recipients: [-2, -3, -4]
            .map(crate::engine::event::payload::ShareRecipient::new)
            .to_vec(),
        action_receipts: Vec::new(),
        amount: 25,
        share_count: 3,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
    };
    let death = BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
        source_uid: 10,
        target_uid: -1,
    });
    let unrelated_loss = hp_loss(2, -2);
    let effect_loss = hp_loss(3, -3);
    let effect_hit = hit(
        3,
        -3,
        crate::engine::manager::hp::HurtDamageFromType::SkillEffect,
    );
    let additional_loss = hp_loss(4, -4);
    let additional_hit = hit(
        4,
        -4,
        crate::engine::manager::hp::HurtDamageFromType::Additional,
    );
    let events = vec![
        primary_loss.clone(),
        primary_hit.clone(),
        shared.clone(),
        death.clone(),
        unrelated_loss.clone(),
        effect_loss.clone(),
        effect_hit.clone(),
        additional_loss.clone(),
        additional_hit.clone(),
    ];

    let groups = grouped_hp_events(
        &events,
        vec![
            vec![
                primary_loss.clone(),
                primary_hit.clone(),
                shared.clone(),
                death.clone(),
            ],
            vec![unrelated_loss.clone()],
            vec![effect_loss.clone(), effect_hit.clone()],
            vec![additional_loss.clone(), additional_hit.clone()],
        ],
    );
    let (immediate, deferred) = split_active_hit_event_groups(groups, &[]);

    assert_eq!(
        immediate,
        vec![vec![death], vec![unrelated_loss], vec![effect_loss]]
    );
    assert_eq!(
        deferred,
        vec![
            vec![primary_loss, primary_hit, shared],
            vec![effect_hit],
            vec![additional_loss, additional_hit],
        ]
    );
}

#[test]
fn active_hit_split_places_toughness_breaks_after_deaths() {
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(1, "SkillDamage"),
    };
    let hit = |target_uid| {
        BattleEvent::Hit(crate::engine::event::payload::HitEvent {
            origin,
            source_uid: 10,
            target_uid,
            skill_id: 311401351,
            amount: 100,
            resolved_damage: 100,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: false,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        })
    };
    let toughness = |target_uid, target_defeated| BattleEvent::ToughnessBroken {
        source_uid: 10,
        target_uid,
        skill_id: 311401351,
        target_defeated,
    };
    let death = |target_uid| {
        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
            source_uid: 10,
            target_uid,
        })
    };

    let groups = vec![
        vec![toughness(-1, false), hit(-1)],
        vec![toughness(-4, true), hit(-4), death(-4)],
    ];
    let (immediate, deferred) = split_active_hit_event_groups(groups, &[]);

    assert_eq!(
        immediate,
        vec![
            vec![death(-4)],
            vec![toughness(-1, false)],
            vec![toughness(-4, true)],
        ]
    );
    assert_eq!(deferred, vec![vec![hit(-1)], vec![hit(-4)]]);
}

#[test]
fn after_skill_reaction_waits_for_remaining_ops_in_the_skill_frame() {
    fn queued(
        skill_id: i32,
        frame_path: Option<FramePath>,
        parent_path: Option<FramePath>,
    ) -> QueuedOp {
        QueuedOp {
            op: RuleOp::Skill(
                SkillRequest {
                    source_uid: 10,
                    skill_id,
                }
                .into(),
            ),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path,
            parent_path,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        }
    }

    let skill_frame = vec![0];
    let frame_group = Rc::new(RefCell::new(Some(skill_frame.clone())));
    let mut grouped = queued(5, None, None);
    grouped.frame_group = Some(frame_group);
    let mut queue = VecDeque::from([
        queued(1, Some(skill_frame.clone()), None),
        queued(2, None, Some(skill_frame.clone())),
        grouped,
        queued(4, Some(vec![1]), None),
    ]);

    insert_after_frame(
        &mut queue,
        &skill_frame,
        [queued(3, None, Some(skill_frame.clone()))],
    );

    let skill_ids = queue
        .into_iter()
        .map(|queued| match queued.op {
            RuleOp::Skill(invocation) => invocation.plan.skill_id,
            _ => unreachable!("test queue contains only skill invocations"),
        })
        .collect::<Vec<_>>();
    assert_eq!(skill_ids, vec![1, 2, 5, 3, 4]);
}

#[test]
fn active_skill_rates_freeze_after_immediate_reactions_and_before_later_gauge_changes() {
    use crate::engine::{
        manager::gauge::{GaugeCommand, GaugeOperation},
        mechanic::lingering_glow,
        skill::{
            action::{SkillModifiers, SkillPhase, SkillRateAmount, SkillRateModifier},
            rule::output::BattleCommand,
        },
    };

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                passive_skill: vec![200],
                attr: Some(HeroAttribute {
                    attack: Some(1_000),
                    ..Default::default()
                }),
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
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60243, "CrystalAddSkillRate"),
    };
    let gauge_key = lingering_glow::key(1);
    managers
        .gauge
        .execute_command(GaugeCommand::new(
            origin,
            gauge_key,
            GaugeOperation::Enable { max: Some(1_000) },
        ))
        .unwrap();
    managers
        .gauge
        .execute_command(GaugeCommand::new(
            origin,
            gauge_key,
            GaugeOperation::ChangeValue { delta: 106 },
        ))
        .unwrap();

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });
    let mut reaction = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(60191, "BloodPoolValueChange"),
            vec![33_000, 1],
            Vec::new(),
        ),
        TargetRequest::self_only(),
    );
    reaction.conditions = vec![ParsedCondition {
        opcode: 203,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::SkillActionStart),
        raw_args: Vec::new(),
    }];
    reaction.compiled_route = ConditionRoute::compile(&reaction.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: vec![reaction],
    });
    catalog.insert_damage_rate(100, 1_000);
    catalog.insert_logic_target(100, 1);
    let mut continuation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    continuation.mode = SkillExecutionMode::Active;
    continuation.phase = Some(SkillPhase::Damage);
    continuation.target = SkillTarget::Explicit(-1);
    let execution = SkillExecution::with_modifiers(
        TargetContext::default(),
        SkillModifiers {
            rates: vec![
                SkillRateModifier::new(
                    -1,
                    60243,
                    SkillRateAmount::gauge_current(gauge_key, 1_000, 4, 1),
                    true,
                ),
                SkillRateModifier::new(
                    -1,
                    60243,
                    SkillRateAmount::gauge_current(gauge_key, 1_000, 4, 1),
                    true,
                ),
            ],
            ..Default::default()
        },
    );

    let mut frames = Vec::new();
    let frame_path = push_root(
        &mut frames,
        FrameOwner::Skill {
            source_uid: 10,
            skill_id: 100,
            card_index: 0,
            target_uid: Some(-1),
        },
        FrameTrigger::Active,
    );
    let queued = |op, skill_execution| QueuedOp {
        op,
        trigger: SkillOpTrigger::Active,
        skill_execution,
        frame_path: Some(frame_path.clone()),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    };
    let mut queue = VecDeque::from([
        queued(
            RuleOp::SkillLifecycle(
                crate::engine::skill::action::SkillLifecycle::PhaseCompleted(
                    crate::engine::skill::action::SkillActionEvent {
                        attack_afflatus: Default::default(),
                        trigger: Default::default(),
                        source_uid: 10,
                        card_index: 0,
                        skill_id: 100,
                        target_uid: -1,
                        target_uids: vec![-1],
                        attacked_target_uids: Vec::new(),
                        phase: SkillPhase::Immediate,
                        skill_slot: 1,
                        is_attack: true,
                        rank: 1,
                        skill_type: 1,
                        effect_tag: 1,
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
                        buff_additions: Default::default(),
                    },
                ),
            ),
            None,
        ),
        queued(RuleOp::FreezeActiveSkillRates, None),
        queued(
            RuleOp::Command(BattleCommand::Gauge(GaugeCommand::new(
                origin,
                gauge_key,
                GaugeOperation::ChangeValue { delta: 10 },
            ))),
            None,
        ),
        queued(RuleOp::Skill(continuation), Some(execution)),
    ]);

    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    assert_eq!(managers.gauge.get(gauge_key).unwrap().current, 149);
    assert_eq!(
        result
            .outcomes
            .iter()
            .map(RuleOutcome::applied_damage)
            .sum::<i32>(),
        2_112
    );
}

#[test]
fn after_current_action_skill_starts_after_parent_action_completed() {
    crate::test_support::init_config();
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
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    assert!(managers.emanation.select(10, 300));

    let parent_skill = 31340151;
    let child_skill = 31340152;
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: parent_skill,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60242, "CrystalReuse"),
                vec![1_000, child_skill, 1],
                Vec::new(),
            ),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: child_skill,
        slots: Vec::new(),
    });
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_random_skills([child_skill]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: parent_skill,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let mut completed_skills = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::SkillAction(action) => Some(action.skill_id),
            _ => None,
        })
        .collect::<Vec<_>>();
    completed_skills.dedup();
    assert_eq!(completed_skills, vec![parent_skill, child_skill]);
}

#[test]
fn manager_followup_runs_the_skill_emitted_after_shell_progress() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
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
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Shell(
            ShellCommand::AccumulateAndUseSkill {
                rule: ConfiguredRuleKey::new(200, 1, DefinitionKey::new(60135, "ShellUseSkill")),
                source_uid: 10,
                target_uid: -1,
                threshold: 5,
                delta: 5,
                skill_id: 200,
            },
        ))],
    )
    .unwrap();

    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::SkillAction(action)
            if action.source_uid == 10 && action.skill_id == 200 && action.target_uid == -1
    )));
}

#[test]
fn dead_entity_cannot_execute_an_already_queued_active_skill() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(0),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut managers = BattleManagers::seeded(&fight);
    let held_rule = ConfiguredRuleKey::new(200, 1, DefinitionKey::new(60135, "ShellUseSkill"));
    assert!(managers.advance_configured_rule_progress_until_cast(10, held_rule, 1, 1));
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.release_progress = Some(held_rule);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert!(result.events.is_empty());
    assert!(result.frames.is_empty());
    assert!(managers.advance_configured_rule_progress_until_cast(10, held_rule, 1, 1));
}

#[test]
fn attack_followup_does_not_start_without_a_living_configured_target() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            sub_entitys: vec![FightEntityInfo {
                uid: Some(-20),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(200, 1000);
    catalog.insert_logic_target(200, 202);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert!(result.events.is_empty());
    assert!(result.frames.is_empty());
}

#[test]
fn lethal_injury_waits_for_the_next_attack_including_from_its_applier() {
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
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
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
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [312431212, 31090111], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 312431212,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();

    // "Inflicts 2 stacks of [Lethal Injury] on the target hit": the hit itself is not an Assassination.
    assert_eq!(managers.buff.max_id_or_type_layer(-1, 31240121), 2);

    for source_uid in [10, 11] {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid,
            skill_id: 31090111,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        run_skill(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            invocation,
            crate::engine::skill::action::SkillModifiers::default(),
        )
        .unwrap();
        assert_eq!(
            managers.buff.max_id_or_type_layer(-1, 31240121),
            if source_uid == 10 { 1 } else { 0 }
        );
    }
}

#[test]
fn lethal_injury_consumption_is_its_appliers_buff_act_step() {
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
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                buffs: vec![BuffInfo {
                    uid: Some(30),
                    buff_id: Some(31240121),
                    from_uid: Some(10),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..entity(-1)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31090111], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 11,
        skill_id: 31090111,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();

    fn lethal_injury_steps(effects: &[sonettobuf::ActEffect], found: &mut Vec<Option<i64>>) {
        for step in effects
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            if step.act_id == Some(31240121) {
                found.push(step.from_id);
            }
            lethal_injury_steps(&step.act_effect, found);
        }
    }
    let mut found = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
        lethal_injury_steps(&step.act_effect, &mut found);
    }
    assert_eq!(managers.buff.max_id_or_type_layer(-1, 31240121), 0);
    assert_eq!(found, vec![Some(10)]);
}

#[test]
fn reactive_skill_frame_finishes_its_commands_before_sibling_reactions() {
    crate::test_support::init_config();
    const ACTIVE: i32 = 100;
    const REACTIVE: i32 = 101;
    const OTHER_EX_OBSERVER: i32 = 102;
    const AFTER_BUFF_OBSERVER: i32 = 103;
    const ADVANCEMENT: i32 = 30860131;
    const DYNAMO: i32 = 90071;

    let compile = |condition: &str, behavior: ParsedBehavior, target: TargetRequest| {
        let mut slot = SkillEffectSlot::new(behavior, target);
        slot.condition_target = TargetRequest::self_only();
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), condition);
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTIVE,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(20002, "AddExPoint", vec![1]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: REACTIVE,
        slots: vec![
            compile(
                "579018#1#0",
                ParsedBehavior::new(1, "AddBuff", vec![ADVANCEMENT]),
                TargetRequest::self_only(),
            ),
            compile(
                "579018#1#0",
                ParsedBehavior::new(20002, "AddExPoint", vec![1]),
                TargetRequest {
                    code: 102,
                    raw: Vec::new(),
                },
            ),
        ],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: OTHER_EX_OBSERVER,
        slots: vec![compile(
            "579018#1#0",
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 2]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: AFTER_BUFF_OBSERVER,
        slots: vec![compile(
            &format!("19004#{ADVANCEMENT}"),
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 3]),
            TargetRequest {
                code: 102,
                raw: Vec::new(),
            },
        )],
    });

    let entity = |uid, passives: &[i32]| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ex_point: Some(0),
        passive_skill: passives.to_vec(),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, &[REACTIVE, AFTER_BUFF_OBSERVER]),
                entity(11, &[OTHER_EX_OBSERVER]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SkillRequest {
            source_uid: 10,
            skill_id: ACTIVE,
        }
        .into(),
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let [action] = steps.as_slice() else {
        panic!("expected one active skill step");
    };
    let reactive = action
        .act_effect
        .iter()
        .find_map(|effect| effect.fight_step.as_ref())
        .expect("reactive skill step inside active action");
    assert_eq!(reactive.act_id, Some(REACTIVE));
    assert!(
        reactive
            .act_effect
            .iter()
            .all(|effect| effect.fight_step.is_none()),
        "reactive skill frame must finish without nested secondary fight steps: {:?}",
        reactive.act_effect
    );

    let child_skills = action
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
        .collect::<Vec<_>>();
    assert_eq!(
        child_skills,
        vec![REACTIVE, AFTER_BUFF_OBSERVER, OTHER_EX_OBSERVER]
    );
    let ex_pos = action
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
                && effect.target_id == Some(10)
        })
        .expect("active BeforePublish reaction still precedes active AddExPoint");
    let first_child_pos = action
        .act_effect
        .iter()
        .position(|effect| effect.fight_step.is_some())
        .unwrap();
    assert!(first_child_pos < ex_pos);
}

#[test]
fn reactive_skill_frame_runs_intra_frame_buff_acts_before_next_command() {
    crate::test_support::init_config();
    const ACTIVE: i32 = 100;
    const REACTIVE: i32 = 101;
    const SIBLING_OBSERVER: i32 = 102;
    const TRIGGER_BUFF: i32 = 30860131;
    const THIRST_FOR_GLORY: i32 = 103374114;
    const SURGE_EX_MAX: i32 = 31320116;
    const DYNAMO: i32 = 90071;

    let compile = |condition: &str, behavior: ParsedBehavior, target: TargetRequest| {
        let mut slot = SkillEffectSlot::new(behavior, target);
        slot.condition_target = TargetRequest::self_only();
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), condition);
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTIVE,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![TRIGGER_BUFF]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: REACTIVE,
        slots: vec![
            compile(
                &format!("10#{TRIGGER_BUFF}"),
                ParsedBehavior::new(1, "AddBuff", vec![THIRST_FOR_GLORY]),
                TargetRequest::self_only(),
            ),
            compile(
                &format!("10#{TRIGGER_BUFF}"),
                ParsedBehavior::new(1, "AddBuff", vec![SURGE_EX_MAX]),
                TargetRequest::self_only(),
            ),
            compile(
                &format!("10#{TRIGGER_BUFF}"),
                ParsedBehavior::new(20002, "AddExPoint", vec![3]),
                TargetRequest::self_only(),
            ),
        ],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: SIBLING_OBSERVER,
        slots: vec![compile(
            &format!("10#{THIRST_FOR_GLORY}"),
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 2]),
            TargetRequest {
                code: 102,
                raw: Vec::new(),
            },
        )],
    });

    let entity = |uid, ex_point, passives: &[i32]| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1000),
        ex_point: Some(ex_point),
        ex_point_max: Some(5),
        attr: Some(HeroAttribute {
            hp: Some(1000),
            ..Default::default()
        }),
        passive_skill: passives.to_vec(),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 5, &[REACTIVE, SIBLING_OBSERVER]),
                entity(11, 0, &[]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SkillRequest {
            source_uid: 10,
            skill_id: ACTIVE,
        }
        .into(),
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();

    // AfterPublish ExPointMaxAdd (+5) from Behavior 2 must run before Behavior 3's AddExPoint (+3).
    assert_eq!(managers.ex_point.get(10), 8);

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let [action] = steps.as_slice() else {
        panic!("expected one active skill step");
    };
    let child_skills = action
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
        .collect::<Vec<_>>();
    assert_eq!(child_skills, vec![REACTIVE, SIBLING_OBSERVER]);

    let reactive = action
        .act_effect
        .iter()
        .find_map(|effect| effect.fight_step.as_ref())
        .expect("reactive skill step inside active action");
    assert_eq!(reactive.act_id, Some(REACTIVE));
    assert!(
        reactive
            .act_effect
            .iter()
            .all(|effect| effect.fight_step.is_none()),
        "reactive skill frame must not nest sibling skill fight steps: {:?}",
        reactive.act_effect
    );

    let effect_type = |kind: sonettobuf::effect_type_enum::EffectType| Some(kind as i32);
    let max_hp_pos = reactive
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type == effect_type(sonettobuf::effect_type_enum::EffectType::Maxhpchange)
        })
        .expect("BeforePublish Attr(Hp) max-hp change inside reactive skill frame");
    let buff_add_pos = reactive
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type == effect_type(sonettobuf::effect_type_enum::EffectType::Buffadd)
                && effect.effect_num == Some(THIRST_FOR_GLORY)
        })
        .expect("BuffAdd inside reactive skill frame");
    assert!(
        max_hp_pos < buff_add_pos,
        "BeforePublish Attr(Hp) must precede BuffAdd inside the reactive skill frame"
    );
}

#[test]
fn after_action_threshold_skill_waits_for_held_direct_use_skill() {
    crate::test_support::init_config();
    const ACTIVE_WITH_HELD: i32 = 100;
    const HELD_CAST: i32 = 101;
    const LOOP_CHAIN_GAIN: i32 = 102;
    const THRESHOLD_CONSUMER: i32 = 103;
    const ACTIVE_NO_HELD: i32 = 104;
    const CONSUMED_SKILL: i32 = 105;
    const LOOP_CHAIN: i32 = 31430155;
    const DYNAMO: i32 = 90071;

    let compile = |condition: &str,
                   condition_target: TargetRequest,
                   behavior: ParsedBehavior,
                   target: TargetRequest,
                   limit: i32| {
        let mut slot = SkillEffectSlot::new(behavior, target);
        slot.condition_target = condition_target;
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), condition);
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot.limit = limit;
        slot
    };

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTIVE_WITH_HELD,
        slots: vec![
            SkillEffectSlot::new(
                ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 2]),
                TargetRequest::self_only(),
            ),
            compile(
                "402",
                TargetRequest::self_only(),
                ParsedBehavior::new(50008, "DirectUseSkill", vec![HELD_CAST]),
                TargetRequest::self_only(),
                0,
            ),
        ],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTIVE_NO_HELD,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 2]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: HELD_CAST,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 3]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: CONSUMED_SKILL,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 4]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: LOOP_CHAIN_GAIN,
        slots: vec![compile(
            "502212#0",
            TargetRequest {
                code: 101,
                raw: Vec::new(),
            },
            ParsedBehavior::new(1, "AddBuff", vec![LOOP_CHAIN, 5]),
            TargetRequest::self_only(),
            1,
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: THRESHOLD_CONSUMER,
        slots: vec![compile(
            &format!("535215#{LOOP_CHAIN}#5"),
            TargetRequest::self_only(),
            ParsedBehavior::new(
                60311,
                "ConsumeBuffUseSkill3",
                vec![LOOP_CHAIN, 5, CONSUMED_SKILL],
            ),
            TargetRequest::self_only(),
            0,
        )],
    });

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1000),
                    passive_skill: vec![THRESHOLD_CONSUMER],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(1000),
                    passive_skill: vec![LOOP_CHAIN_GAIN],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    let run = |skill_id| {
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation: crate::engine::skill::action::SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
        let result = run_skill(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            invocation,
            crate::engine::skill::action::SkillModifiers::default(),
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let [action] = steps.as_slice() else {
            panic!("expected one active skill step");
        };
        let mut flattened = Vec::new();
        for effect in &action.act_effect {
            if let Some(step) = effect.fight_step.as_ref() {
                if let Some(id) = step.act_id {
                    flattened.push(id);
                }
                for nested in &step.act_effect {
                    if let Some(id) = nested.fight_step.as_ref().and_then(|step| step.act_id) {
                        flattened.push(id);
                    }
                }
            }
        }
        (managers, flattened)
    };

    let (managers_held, steps_held) = run(ACTIVE_WITH_HELD);
    let gain_pos = steps_held
        .iter()
        .position(|&id| id == LOOP_CHAIN_GAIN)
        .expect("Loop Chain gain step");
    let held_pos = steps_held
        .iter()
        .position(|&id| id == HELD_CAST)
        .expect("held DirectUseSkill step");
    let consumer_pos = steps_held
        .iter()
        .position(|&id| id == THRESHOLD_CONSUMER)
        .expect("AfterAction threshold consumer step");
    assert!(
        gain_pos < held_pos && held_pos < consumer_pos,
        "535215 must wait until held DirectUseSkill finishes: {steps_held:?}"
    );
    assert_eq!(managers_held.buff.max_id_or_type_layer(10, LOOP_CHAIN), 0);

    let (managers_plain, steps_plain) = run(ACTIVE_NO_HELD);
    assert_eq!(
        steps_plain,
        vec![LOOP_CHAIN_GAIN, THRESHOLD_CONSUMER, CONSUMED_SKILL]
    );
    assert_eq!(managers_plain.buff.max_id_or_type_layer(10, LOOP_CHAIN), 0);
}

#[test]
fn repeated_replace_existing_grant_allocates_distinct_uids_and_triggers_reactions() {
    crate::test_support::init_config();
    const ADVANCEMENT: i32 = 30860131;
    const DYNAMO: i32 = 90071;
    const DYNAMO_LIMIT_UP: i32 = 31430173;
    const THE_FIRST_PUSH: i32 = 30864156;
    const ACTION: i32 = 9101;
    let mut grant_slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 40]),
        TargetRequest::self_only(),
    );
    grant_slot.condition_target = TargetRequest::self_only();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3086),
                current_hp: Some(1_000),
                passive_skill: vec![THE_FIRST_PUSH],
                buffs: vec![
                    BuffInfo {
                        uid: Some(100),
                        buff_id: Some(ADVANCEMENT),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(101),
                        buff_id: Some(DYNAMO_LIMIT_UP),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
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
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTION,
        slots: vec![grant_slot],
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SkillRequest {
            source_uid: 10,
            skill_id: ACTION,
        }
        .into(),
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let [action] = steps.as_slice() else {
        panic!("expected one active skill step");
    };
    let push_steps = action
        .act_effect
        .iter()
        .filter_map(|effect| {
            effect
                .fight_step
                .as_ref()
                .filter(|step| step.act_id == Some(THE_FIRST_PUSH))
        })
        .collect::<Vec<_>>();
    assert_eq!(push_steps.len(), 3, "push_steps={push_steps:#?}");

    let buff_del_type = sonettobuf::effect_type_enum::EffectType::Buffdel as i32;
    let buff_add_type = sonettobuf::effect_type_enum::EffectType::Buffadd as i32;
    let notify_type = sonettobuf::effect_type_enum::EffectType::Notifyupgradehero as i32;

    let first_effects = &push_steps[0].act_effect;
    assert_eq!(
        first_effects
            .iter()
            .filter(|effect| effect.effect_type == Some(buff_del_type))
            .count(),
        2
    );
    let added = first_effects
        .iter()
        .filter(|effect| effect.effect_type == Some(buff_add_type))
        .collect::<Vec<_>>();
    assert_eq!(added.len(), 2);
    for effect in &added {
        let buff = effect.buff.as_ref().unwrap();
        assert_eq!(buff.buff_id, Some(ADVANCEMENT));
        assert_eq!(buff.layer.unwrap_or_default(), 0);
    }
    let first_uid = added[0].buff.as_ref().unwrap().uid.unwrap();
    let second_uid = added[1].buff.as_ref().unwrap().uid.unwrap();
    assert_eq!(second_uid, first_uid + 1);
    assert_eq!(
        first_effects
            .iter()
            .filter(|effect| effect.effect_type == Some(notify_type))
            .count(),
        1
    );
    for sibling in &push_steps[1..] {
        assert_eq!(sibling.act_effect.len(), 1);
        assert_eq!(sibling.act_effect[0].effect_type, Some(notify_type));
    }
}

#[test]
fn reactive_skill_flushes_sibling_reactions_before_child_skill() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_roots(db, [306601111, 306601941, 434735], []);
    let run_case = |passives_ally: &[i32]| {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        team_type: Some(1),
                        model_id: Some(3066),
                        career: Some(2),
                        current_hp: Some(10_000),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            attack: Some(2_000),
                            technic: Some(5_000),
                            ..Default::default()
                        }),
                        power_infos: vec![sonettobuf::PowerInfo {
                            power_id: Some(1),
                            num: Some(5),
                            max: Some(10),
                        }],
                        passive_skill: vec![306601941],
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        team_type: Some(1),
                        model_id: Some(3117),
                        career: Some(2),
                        current_hp: Some(10_000),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            ..Default::default()
                        }),
                        passive_skill: passives_ally.to_vec(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    model_id: Some(1),
                    career: Some(2),
                    current_hp: Some(1_000_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: 306601111,
        });
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        let result = crate::engine::runtime::drain::run_round_action(
            crate::engine::runtime::drain::BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        (managers, steps)
    };

    let (_, baseline_steps) = run_case(&[]);
    let (managers, steps) = run_case(&[434735]);
    assert_eq!(managers.buff.buff_id_amount(10, 434725), 5);

    let formula_damage = |steps: &[sonettobuf::FightStep]| -> i32 {
        steps[0]
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find(|step| step.act_id == Some(306601941))
            .unwrap()
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find(|step| step.act_id == Some(306601841))
            .unwrap()
            .act_effect
            .iter()
            .find_map(|effect| {
                (effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Crit as i32))
                    .then_some(effect.effect_num)
                    .flatten()
            })
            .unwrap()
    };
    assert!(formula_damage(&steps) > formula_damage(&baseline_steps));

    let child_skills = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
        .collect::<Vec<_>>();
    assert_eq!(child_skills, vec![306601941, 434735]);
}

#[test]
fn ally_action_212_reactions_run_before_late_ally_action_power_compare() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_roots(db, [306601211, 306601941, 31170141], []);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    model_id: Some(3066),
                    career: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(2_000),
                        technic: Some(5_000),
                        ..Default::default()
                    }),
                    power_infos: vec![sonettobuf::PowerInfo {
                        power_id: Some(1),
                        num: Some(5),
                        max: Some(10),
                    }],
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(900),
                        buff_id: Some(306601611),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    passive_skill: vec![306601941],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    position: Some(2),
                    model_id: Some(3117),
                    career: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    power_infos: vec![sonettobuf::PowerInfo {
                        power_id: Some(1),
                        num: Some(0),
                        max: Some(5),
                    }],
                    passive_skill: vec![31170141],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(2),
                    model_id: Some(1),
                    career: Some(2),
                    current_hp: Some(1_000_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: 306601211,
    });
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
    let result = crate::engine::runtime::drain::run_round_action(
        crate::engine::runtime::drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let child_skills = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
        .collect::<Vec<_>>();
    assert_eq!(child_skills, vec![31170141, 306601941]);
}
