use super::*;
use crate::engine::{
    event::{kind::EventKind, payload::HitEvent, subscription::SubscriptionKey},
    manager::{BattleManagers, buff::CommandOrigin},
    skill::{
        action::{SkillActionEvent, SkillExecutionMode, SkillPhase},
        effect::SkillEffectCatalog,
        rule::RuleDomain,
        target::TargetPool,
    },
};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn repeated_buff_ids_emit_one_marker_and_sequential_grants() {
    crate::test_support::init_config();
    let subscriber = BuffActSubscriber {
        owner_uid: 1,
        source_uid: 10,
        buff_uid: 2,
        buff_id: 31020111,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::SkillCast,
            crate::engine::skill::rule::DefinitionKey::new(503, "AddToTarget"),
        ),
        act_type: "AddToTarget".to_owned(),
        effect_time: 208,
        effect_condition: 0,
        args: vec![0, 4150001, 4150001, 4150001],
        raw: "503#0#4150001#4150001#4150001".to_owned(),
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let event = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 1,
        card_index: 1,
        skill_id: 31020141,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: SkillPhase::Immediate,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 2,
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
    });
    let managers = BattleManagers::default();

    let ops = rule_ops(
        &managers,
        &subscriber,
        &event,
        &SkillEffectCatalog::default(),
        &pool,
    )
    .unwrap();

    assert_eq!(ops.len(), 4);
    assert!(matches!(
        ops[0],
        RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult {
            target_uid: 1,
            buff_act_id: 503,
            effect_num: 31020111,
            ..
        })
    ));
    for op in &ops[1..] {
        assert!(matches!(
            op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 1,
                target_uid: -1,
                buff_id: 4150001,
                amount: None,
                ..
            })))
        ));
    }
}

#[test]
fn exact_buff_act_produces_a_manager_owned_grant() {
    let subscriber = BuffActSubscriber {
        owner_uid: 1,
        source_uid: 10,
        buff_uid: 2,
        buff_id: 31020111,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::SkillCast,
            crate::engine::skill::rule::DefinitionKey::new(503, "AddToTarget"),
        ),
        act_type: "AddToTarget".to_owned(),
        effect_time: 208,
        effect_condition: 0,
        args: vec![0, 4150001],
        raw: "503#0#4150001".to_owned(),
    };

    assert!(matches!(
        grant_command(&subscriber, -1, 4150001, 1),
        Some(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key,
            },
            source_uid: 1,
            target_uid: -1,
            buff_id: 4150001,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })) if key.matches(503, "AddToTarget")
    ));
}

#[test]
fn add_to_attacker_grants_the_counter_buff_to_the_entity_that_hit_the_owner() {
    crate::test_support::init_config();
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 500110,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::BeAttacked,
            crate::engine::skill::rule::DefinitionKey::new(305, "AddToAttacker"),
        ),
        act_type: "AddToAttacker".to_owned(),
        effect_time: 2091,
        effect_condition: 0,
        args: vec![500112],
        raw: "305#500112".to_owned(),
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(500110),
                    duration: Some(1),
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
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let hit = |target_uid, damage_from| {
        BattleEvent::Hit(HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: crate::engine::skill::rule::DefinitionKey::new(1, "Damage"),
            },
            source_uid: -1,
            target_uid,
            skill_id: 1,
            amount: 1,
            resolved_damage: 1,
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

    let mut managers = BattleManagers::seeded(&fight);
    for secondary in [
        crate::engine::manager::hp::HurtDamageFromType::Additional,
        crate::engine::manager::hp::HurtDamageFromType::SkillEffect,
    ] {
        let ignored = super::super::rule_ops(
            &managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
            &subscriber,
            Some(&hit(10, secondary)),
        )
        .unwrap();
        assert!(ignored.is_empty());
    }
    let ops = super::super::rule_ops(
        &managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        &subscriber,
        Some(&hit(
            10,
            crate::engine::manager::hp::HurtDamageFromType::Skill,
        )),
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            super::super::BuffActRuleOp {
                op: RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult {
                    target_uid: -1,
                    effect_type,
                    effect_num: 500110,
                    buff_act_id: 305,
                    ..
                }),
                source: super::super::BuffActFrameSource::Owner,
                ..
            },
            super::super::BuffActRuleOp {
                op: RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                    target_uid: -1,
                    selector: BuffRemoveSelector::ExactId(500112),
                    ..
                }))),
                source: super::super::BuffActFrameSource::Owner,
                ..
            },
            super::super::BuffActRuleOp {
                op: RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                    source_uid: 10,
                    target_uid: -1,
                    buff_id: 500112,
                    ..
                }))),
                source: super::super::BuffActFrameSource::Owner,
                ..
            }
        ] if *effect_type == sonettobuf::effect_type_enum::EffectType::Addtoattacker as i32
    ));
    let commands = ops
        .iter()
        .filter_map(|op| match &op.op {
            RuleOp::Command(BattleCommand::Buff(command)) => Some(command.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut apply = || {
        commands
            .iter()
            .cloned()
            .map(|command| managers.execute_buff(command).unwrap())
            .collect::<Vec<_>>()
    };
    let first = apply();
    let first_uid = first[1].change.added.as_ref().unwrap().buff.uid.unwrap();
    let second = apply();
    let second_added = second[1].change.added.as_ref().unwrap();

    assert_eq!(second[0].change.removed.len(), 1);
    assert_eq!(second[0].change.removed[0].buff.uid, Some(first_uid));
    assert_ne!(second_added.buff.uid, Some(first_uid));
    assert_eq!(second_added.source_uid, 10);
    assert_eq!(second_added.buff.from_uid, Some(10));
    assert_eq!(
        managers
            .buff
            .active_for(-1)
            .filter(|buff| buff.buff_id == Some(500112))
            .count(),
        1
    );
    assert_eq!(
        rule_ops(
            &managers,
            &subscriber,
            &hit(11, crate::engine::manager::hp::HurtDamageFromType::Skill),
            &SkillEffectCatalog::default(),
            &pool,
        ),
        Some(Vec::new())
    );
}

#[test]
fn frames_come_from_applier_and_grants_from_carrier() {
    crate::test_support::init_config();
    let subscriber = BuffActSubscriber {
        owner_uid: 1,
        source_uid: 10,
        buff_uid: 2,
        buff_id: 31350141,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::SkillAction,
            crate::engine::skill::rule::DefinitionKey::new(503, "AddToTarget"),
        ),
        act_type: "AddToTarget".to_owned(),
        effect_time: 208,
        effect_condition: 0,
        args: vec![0, 31350151, 31350151],
        raw: "503#0#31350151#31350151".to_owned(),
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(1),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(10),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let event = BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: crate::engine::skill::rule::DefinitionKey::new(1, "TestSkill"),
        },
        source_uid: 1,
        target_uid: -1,
        skill_id: 1,
        amount: 1,
        resolved_damage: 1,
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
    });

    let managers = crate::engine::manager::BattleManagers::default();

    let ops = scoped_rule_ops(
        &managers,
        &subscriber,
        &event,
        &SkillEffectCatalog::default(),
        &pool,
        RecipientScope::Action,
    )
    .unwrap();

    assert_eq!(ops.len(), 3);
    assert!(
        ops.iter()
            .all(|op| op.source == super::super::BuffActFrameSource::Applier)
    );
    assert!(matches!(
        &ops[0].op,
        RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult {
            target_uid: 1,
            buff_act_id: 503,
            effect_num: 31350141,
            ..
        })
    ));
    for op in &ops[1..] {
        assert!(matches!(
            &op.op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 1,
                target_uid: -1,
                buff_id: 31350151,
                amount: None,
                ..
            })))
        ));
    }
}

#[test]
fn multi_target_attack_projects_applier_frame_and_sequential_grants() {
    crate::test_support::init_config();
    let entity = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(sonettobuf::HeroAttribute {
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
                    vec![BuffInfo {
                        uid: Some(30),
                        buff_id: Some(31350141),
                        from_uid: Some(11),
                        duration: Some(2),
                        ..Default::default()
                    }],
                ),
                entity(11, Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, Vec::new()), entity(-2, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [103374212], [31350141]);
    let mut invocation: crate::engine::skill::action::SkillInvocation =
        crate::engine::skill::action::SkillRequest {
            source_uid: 10,
            skill_id: 103374212,
        }
        .into();
    invocation.target = crate::engine::skill::action::SkillTarget::Explicit(-1);
    invocation.mode = SkillExecutionMode::Active;

    let result = crate::engine::runtime::drain::run_action(
        crate::engine::runtime::drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
            crate::engine::skill::target::TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(-1, 31350151), 2);
    assert_eq!(managers.buff.buff_id_amount(-2, 31350151), 2);

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let attack = steps
        .iter()
        .find(|step| step.act_id == Some(103374212))
        .expect("attack step missing");
    let frame = attack
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .find(|step| step.act_id == Some(31350141))
        .expect("503 Truth Tempered step missing");
    assert_eq!(frame.from_id, Some(11));
    assert_eq!(frame.to_id, Some(10));

    let effects: Vec<_> = frame
        .act_effect
        .iter()
        .filter(|effect| {
            matches!(
                effect.effect_type,
                Some(t)
                    if t == sonettobuf::effect_type_enum::EffectType::Addtotarget as i32
                        || t == sonettobuf::effect_type_enum::EffectType::Buffadd as i32
                        || t == sonettobuf::effect_type_enum::EffectType::Buffupdate as i32
            )
        })
        .collect();
    assert_eq!(effects.len(), 6);
    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(sonettobuf::effect_type_enum::EffectType::Addtotarget as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Buffadd as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Buffupdate as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Addtotarget as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Buffadd as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Buffupdate as i32),
        ]
    );
    assert!(
        effects
            .iter()
            .filter_map(|effect| effect.buff.as_ref())
            .all(|buff| buff.from_uid == Some(10))
    );
}

#[test]
fn limited_attack_target_grant_consumes_one_configured_use() {
    crate::test_support::init_config();
    let subscriber = BuffActSubscriber {
        owner_uid: 99_998,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 31_130_123,
        team_type: 1,
        owner_alive: true,
        amount: 3,
        key: SubscriptionKey::new(
            EventKind::SkillAction,
            crate::engine::skill::rule::DefinitionKey::new(928, "AddToTarget"),
        ),
        act_type: "AddToTarget".to_owned(),
        effect_time: 908,
        effect_condition: 0,
        args: vec![0, 31_130_122, 31_130_124],
        raw: "928#0#31130122#31130124".to_owned(),
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(99_998),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let event = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 99_998,
        card_index: 0,
        skill_id: 2_240_001,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: SkillPhase::AfterDamage,
        skill_slot: 0,
        is_attack: true,
        rank: 0,
        skill_type: 0,
        effect_tag: 2,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 100,
        kill_count: 0,
        crit_count: 1,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: SkillExecutionMode::Nested,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });

    let managers = crate::engine::manager::BattleManagers::default();

    let ops = rule_ops(
        &managers,
        &subscriber,
        &event,
        &SkillEffectCatalog::default(),
        &pool,
    )
    .unwrap();

    assert!(ops.iter().any(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            source_uid: 99_998,
            target_uid: -1,
            ..
        })))
    )));

    assert!(matches!(
        ops.last(),
        Some(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::ConsumeAttackCharge(BuffConsume {
                target_uid: 99_998,
                selector: BuffSelector::Uid(20),
                amount: 1,
                depleted: DepletedBuff::Remove,
                ..
            })
        )))
    ));
}
