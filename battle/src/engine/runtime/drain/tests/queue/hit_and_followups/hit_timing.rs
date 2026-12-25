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
fn sturdiness_consumes_inline_after_primary_hit_and_after_additional_damage() {
    use crate::engine::{
        manager::hp::{
            DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData, LinkedHit,
        },
        runtime::record::FrameItem,
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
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
                team_type: Some(2),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(50),
                    buff_id: Some(302),
                    from_uid: Some(-1),
                    count: Some(2),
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
    let catalog = SkillEffectCatalog::default();
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(1, "SkillDamage"),
    };
    let frames = vec![SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            target_uid: Some(-1),
            skill_id: 31260171,
            card_index: 1,
        },
        trigger: FrameTrigger::Active,
        items: Vec::new(),
    }];
    let queued = |op| QueuedOp {
        op,
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(vec![0]),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    };
    let primary = HpCommand::Damage(HpDamage {
        origin,
        source_uid: 10,
        target_uid: -1,
        amount: 500,
        config_effect: -1,
        effect_kind: DamageEffectKind::Normal,
        typed_attack: None,
        assassinate: false,
        ignore_riposte: false,
        leech: None,
        hurt: HurtInfoData {
            from_uid: 10,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 31260171,
            skill_id: 31260171,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        },
    });
    let additional = LinkedHit {
        target_uid: -1,
        commands: vec![HpCommand::Damage(HpDamage {
            origin,
            source_uid: 10,
            target_uid: -1,
            amount: 250,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            leech: None,
            hurt: HurtInfoData {
                from_uid: 10,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 31260171,
                skill_id: 31260171,
                damage_from: HurtDamageFromType::Additional,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Additionaldamage as i32,
                display_amount: None,
            },
        })],
    };
    let mut queue = VecDeque::from([
        queued(RuleOp::Command(BattleCommand::HpBatch(vec![primary]))),
        queued(RuleOp::Command(BattleCommand::LinkedDamage(vec![
            additional,
        ]))),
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

    assert!(managers.buff.snapshot(-1, 50).is_none());
    let labels = result.frames[0]
        .items
        .iter()
        .map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                BattleChange::Hp(hp) => format!("HP({})", hp.hp.unwrap().delta),
                _ => "OTHER".to_string(),
            },
            FrameItem::Child(child) => match child.items.first() {
                Some(FrameItem::Change(change)) => match change.as_ref() {
                    BattleChange::Buff(buff) if !buff.change.refreshed.is_empty() => {
                        format!(
                            "STURDINESS_UPDATE(count={})",
                            buff.change.refreshed[0].after.count.unwrap_or_default()
                        )
                    }
                    BattleChange::Buff(buff) if !buff.change.removed.is_empty() => {
                        "STURDINESS_DEL".to_string()
                    }
                    _ => "CHILD_OTHER".to_string(),
                },
                _ => "CHILD_EMPTY".to_string(),
            },
            FrameItem::Cue(_) => "CUE".to_string(),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        labels,
        vec![
            "HP(-500)",
            "STURDINESS_UPDATE(count=1)",
            "HP(-250)",
            "STURDINESS_DEL",
        ]
    );
}

#[test]
fn condition_1_life_less_removes_lock_hp_between_active_hit_and_linked_damage() {
    use crate::engine::manager::hp::{
        DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData, LinkedHit,
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                skill_group1: vec![31200114],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(6_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                passive_skill: vec![117371050],
                buffs: vec![BuffInfo {
                    uid: Some(50),
                    buff_id: Some(117371050),
                    from_uid: Some(-1),
                    count: Some(1),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(1, "SkillDamage"),
    };
    let frames = vec![SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            target_uid: Some(-1),
            skill_id: 31200114,
            card_index: 1,
        },
        trigger: FrameTrigger::Active,
        items: Vec::new(),
    }];
    let queued = |op| QueuedOp {
        op,
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(vec![0]),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    };
    let primary = HpCommand::Damage(HpDamage {
        origin,
        source_uid: 10,
        target_uid: -1,
        amount: 2_000,
        config_effect: -1,
        effect_kind: DamageEffectKind::Normal,
        typed_attack: None,
        assassinate: false,
        ignore_riposte: false,
        leech: None,
        hurt: HurtInfoData {
            from_uid: 10,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 31200114,
            skill_id: 31200114,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        },
    });
    let additional = LinkedHit {
        target_uid: -1,
        commands: vec![HpCommand::Damage(HpDamage {
            origin,
            source_uid: 10,
            target_uid: -1,
            amount: 1_500,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            leech: None,
            hurt: HurtInfoData {
                from_uid: 10,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 31200114,
                skill_id: 31200114,
                damage_from: HurtDamageFromType::Additional,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Additionaldamage as i32,
                display_amount: None,
            },
        })],
    };
    let mut continuation: crate::engine::skill::action::SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31200114,
    }
    .into();
    continuation.phase = Some(SkillPhase::HitPassives);
    let mut queue = VecDeque::from([
        queued(RuleOp::Command(BattleCommand::HpBatch(vec![primary]))),
        queued(RuleOp::Command(BattleCommand::LinkedDamage(vec![
            additional,
        ]))),
        queued(RuleOp::Skill(continuation)),
    ]);

    let _result = drain_queue(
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

    // Primary hit drops HP 6000 -> 5000 (clamped by 117371050 LockHp 50%), which immediately
    // triggers 117371050 (condition 1#501 LifeLess) in AfterEachHit to dispel 117371050 before
    // the linked additional damage hit lands (5000 -> 3500).
    assert!(managers.buff.snapshot(-1, 50).is_none());
    assert_eq!(managers.hp.current(-1), 3_500);
}

#[test]
fn hit_leech_bloodlust_is_recorded_after_after_each_hit_reactions() {
    use crate::engine::manager::hp::{
        DamageEffectKind, HpCommand, HpDamage, HpLeech, HurtDamageFromType, HurtInfoData,
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(5_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(6_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                passive_skill: vec![117371050],
                buffs: vec![BuffInfo {
                    uid: Some(50),
                    buff_id: Some(117371050),
                    from_uid: Some(-1),
                    count: Some(1),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(1, "SkillDamage"),
    };
    let frames = vec![SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            target_uid: Some(-1),
            skill_id: 104331231,
            card_index: 1,
        },
        trigger: FrameTrigger::Active,
        items: Vec::new(),
    }];
    let hit = HpCommand::Damage(HpDamage {
        origin,
        source_uid: 10,
        target_uid: -1,
        amount: 2_000,
        config_effect: -1,
        effect_kind: DamageEffectKind::Normal,
        typed_attack: None,
        assassinate: false,
        ignore_riposte: false,
        leech: Some(HpLeech {
            rate: 300,
            efficacy: 1_000,
            hit_amount: 2_000,
        }),
        hurt: HurtInfoData {
            from_uid: 10,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 104331231,
            skill_id: 104331231,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        },
    });
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Command(BattleCommand::HpBatch(vec![hit])),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(vec![0]),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);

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

    use crate::engine::runtime::record::FrameItem;
    let labels: Vec<&str> = result.frames[0]
        .items
        .iter()
        .map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                BattleChange::Hp(hp) if hp.hp.is_some_and(|delta| delta.delta < 0) => "DAMAGE",
                BattleChange::Hp(hp) if hp.hp.is_some_and(|delta| delta.delta > 0) => "BLOODLUST",
                _ => "OTHER",
            },
            FrameItem::Child(child)
                if matches!(
                    child.owner,
                    FrameOwner::Skill {
                        skill_id: 117371050,
                        ..
                    }
                ) =>
            {
                "AFTER_EACH_HIT"
            }
            _ => "OTHER",
        })
        .collect();
    assert_eq!(labels, vec!["DAMAGE", "AFTER_EACH_HIT", "BLOODLUST"]);
}

#[test]
fn lethal_linked_damage_deactivates_cast_local_buff_before_death_settlement() {
    use crate::engine::manager::buff::{BuffCommand, BuffRemove, BuffRemoveSelector};
    use crate::engine::manager::hp::{
        DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData, LinkedHit,
    };
    use crate::engine::runtime::record::FrameItem;

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(90),
                    buff_id: Some(31200113),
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
                current_hp: Some(1_000),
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
    let catalog = SkillEffectCatalog::default();
    let mut frames = Vec::new();
    let root = push_root(
        &mut frames,
        FrameOwner::Skill {
            source_uid: 10,
            target_uid: Some(-1),
            skill_id: 31200192,
            card_index: 0,
        },
        FrameTrigger::Active,
    );
    let linked = LinkedHit {
        target_uid: -1,
        commands: vec![HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60209, "NuoDiKaDamage"),
            },
            source_uid: 10,
            target_uid: -1,
            amount: 2_000,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            leech: None,
            hurt: HurtInfoData {
                from_uid: 10,
                is_crit: true,
                career_restraint: false,
                reduce_hp: -1_000,
                effect_id: 31200192,
                skill_id: 31200192,
                damage_from: HurtDamageFromType::Additional,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Additionaldamagecrit
                    as i32,
                display_amount: None,
            },
        })],
    };
    let deactivate_origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(1005, "AttrOnlyCalDamageReplaceAttrADCreator"),
    };
    let mut queue = VecDeque::from([
        QueuedOp {
            op: RuleOp::Command(BattleCommand::LinkedDamage(vec![linked])),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: Some(root.clone()),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        },
        QueuedOp {
            op: RuleOp::Command(BattleCommand::Buff(BuffCommand::DeactivateCastLocalDamage(
                BuffRemove {
                    origin: deactivate_origin,
                    target_uid: 10,
                    selector: BuffRemoveSelector::ExactId(31200113),
                },
            ))),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: None,
            parent_path: Some(root),
            frame_group: None,
            independent_parent_group: None,
            frame_owner: Some(FrameOwner::BuffAct {
                owner_uid: 10,
                source_uid: 10,
                buff_uid: 90,
                buff_id: 31200113,
                key: deactivate_origin.key,
            }),
            subscriber: None,
            caster_frame: None,
        },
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
        DefenderCardCleanupOwner::ScheduledRoundPhase,
    )
    .unwrap();

    let labels: Vec<&str> = result.frames[0]
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                BattleChange::Hp(_) => Some("LINKED_DAMAGE"),
                BattleChange::Death(_) => Some("DEAD"),
                _ => None,
            },
            FrameItem::Child(child)
                if matches!(
                    child.owner,
                    FrameOwner::BuffAct {
                        buff_id: 31200113,
                        ..
                    }
                ) =>
            {
                Some("BUFFDEL_31200113")
            }
            _ => None,
        })
        .collect();
    assert_eq!(labels, vec!["LINKED_DAMAGE", "BUFFDEL_31200113", "DEAD"]);
    assert!(managers.buff.snapshot(10, 90).is_none());
}
