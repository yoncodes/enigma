use super::*;

#[test]
fn rapport_debuff_projects_add_remove_and_recast_in_capture_order() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3146),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(31460003),
                    layer: Some(3),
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
                buffs: vec![BuffInfo {
                    uid: Some(-1),
                    buff_id: Some(31460003),
                    layer: Some(8),
                    from_uid: Some(-1),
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
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let grant = || {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: -1,
            buff_id: 31460212,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })))
    };
    let remove = || {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
            origin,
            target_uid: -1,
            selector: BuffRemoveSelector::ExactId(31460212),
        })))
    };
    let projected_types = |result: &crate::engine::runtime::drain::DrainResult| {
        fn collect(effect: &sonettobuf::ActEffect, types: &mut Vec<i32>) {
            let relevant = [
                sonettobuf::effect_type_enum::EffectType::Buffadd as i32,
                sonettobuf::effect_type_enum::EffectType::Buffdel as i32,
                sonettobuf::effect_type_enum::EffectType::Attr as i32,
            ];
            if effect
                .effect_type
                .is_some_and(|kind| relevant.contains(&kind))
            {
                types.push(effect.effect_type.unwrap());
            }
            if let Some(step) = &effect.fight_step {
                for nested in &step.act_effect {
                    collect(nested, types);
                }
            }
        }

        let mut types = Vec::new();
        for effect in crate::engine::packet::timeline::project_test(&result.frames)
            .unwrap()
            .iter()
            .flat_map(|step| &step.act_effect)
        {
            collect(effect, &mut types);
        }
        types
    };
    let added = sonettobuf::effect_type_enum::EffectType::Buffadd as i32;
    let deleted = sonettobuf::effect_type_enum::EffectType::Buffdel as i32;
    let attr = sonettobuf::effect_type_enum::EffectType::Attr as i32;

    let add = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [grant()],
    )
    .unwrap();
    assert_eq!(projected_types(&add), vec![added, attr]);
    assert_eq!(
        managers.persistent_attribute_delta(-1, AttrId::CriticalDef),
        -240
    );

    let recast = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [remove(), grant()],
    )
    .unwrap();
    assert_eq!(projected_types(&recast), vec![deleted, added, attr]);
    assert_eq!(
        managers.persistent_attribute_delta(-1, AttrId::CriticalDef),
        -240
    );
}

#[test]
fn moxie_gain_waits_for_the_normal_card_refill() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(4),
                ex_skill: Some(900),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(101),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();

    run(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::ExPoint(
            ExPointCommand::Change(ExPointChange {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "UltimateRefillTest"),
                },
                source_uid: 10,
                target_uid: 10,
                delta: 1,
                config_effect: 0,
                effect_type: 0,
            }),
        ))],
    )
    .unwrap();

    assert!(
        managers
            .card
            .hand()
            .iter()
            .all(|card| card.skill_id != Some(900))
    );
}

#[test]
fn assist_boss_attack_passive_resolves_from_additional_damage_phase() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                team_type: Some(1),
                current_hp: Some(999_999),
                attr: Some(HeroAttribute {
                    hp: Some(999_999),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![12_720_012],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-2, -3]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: -1,
        card_index: 0,
        skill_id: 370_001_002,
        target_uid: -2,
        target_uids: vec![-2, -3],
        attacked_target_uids: vec![-2, -3],
        phase: crate::engine::skill::action::SkillPhase::AdditionalDamage,
        skill_slot: -1,
        is_attack: true,
        rank: 1,
        skill_type: 0,
        effect_tag: 2,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 1,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: crate::engine::skill::action::SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        event,
    )
    .unwrap();

    assert!(managers.hp.current(-2) < 10_000);
    assert!(managers.hp.current(-3) < 10_000);
}

#[test]
fn condition_2081_passive_fires_after_damage_and_before_after_damage_weakness() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            assist_boss: Some(FightEntityInfo {
                uid: Some(-2),
                team_type: Some(1),
                model_id: Some(3700010),
                current_hp: Some(999_999),
                passive_skill: vec![12_720_012, 370_002_160],
                attr: Some(HeroAttribute {
                    hp: Some(999_999),
                    attack: Some(2_000),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-3),
                team_type: Some(2),
                model_id: Some(100108),
                entity_type: Some(2),
                current_hp: Some(50_000),
                attr: Some(HeroAttribute {
                    hp: Some(50_000),
                    defense: Some(300),
                    mdefense: Some(300),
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
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [370_001_002, 12_720_012, 370_002_160],
        [],
    );
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -2,
        skill_id: 370_001_002,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-3);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let direct_damage = result
        .outcomes
        .iter()
        .position(|outcome| matches!(outcome, RuleOutcome::HpBatch(_)))
        .expect("direct damage emits");
    let origin_damage = result
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Hp(hp)
                    if hp.changes.damage.as_ref().is_some_and(|damage| {
                        damage.effect_kind
                            == crate::engine::manager::hp::DamageEffectKind::Genesis
                    })
            )
        })
        .expect("12720012 genesis damage emits");
    let weakness_grant = result
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Buff(changes)
                    if changes
                        .change
                        .added
                        .as_ref()
                        .is_some_and(|added| added.buff.buff_id == Some(304))
            )
        })
        .expect("370001002 weakness grant emits");
    assert!(direct_damage < origin_damage && origin_damage < weakness_grant);
    assert_eq!(managers.buff.added_count_for_owner(-3, &[304]), 2);
}

#[test]
fn zero_damage_rate_2081_skill_runs_additional_damage_without_triggering_attack_passives() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                model_id: Some(3003),
                current_hp: Some(10_000),
                passive_skill: vec![12_720_012],
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(2_000),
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
                model_id: Some(100108),
                entity_type: Some(2),
                current_hp: Some(50_000),
                attr: Some(HeroAttribute {
                    hp: Some(50_000),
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
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [34_251_020, 12_720_012], []);
    let invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 34_251_020,
    }
    .into();
    run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 9_000);
    assert_eq!(managers.hp.current(-1), 50_000);
}

#[test]
fn random_additional_target_passive_expands_the_configured_attack() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                team_type: Some(1),
                current_hp: Some(999_999),
                attr: Some(HeroAttribute {
                    hp: Some(999_999),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![370_002_190],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-2, -3]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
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
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_condition_random_choices(vec![
        crate::engine::runtime::determinism::ConditionRandomChoice {
            skill_id: 370_001_002,
            source_uid: 10,
            opcode: 552_203,
            roll: 499,
        },
    ]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 370_001_002,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-2);

    let result = run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut determinism,
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert!(managers.hp.current(-2) < 10_000);
    assert!(
        managers.hp.current(-3) < 10_000,
        "marker={} frames={:#?}",
        managers.buff.has_buff_id(-1, 370_002_190),
        result.frames
    );
    assert!(!managers.buff.has_buff_id(-1, 370_002_190));
}

#[test]
fn active_skill_publishes_exact_phase_to_its_psychube_passive() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3107),
                    team_type: Some(1),
                    career: Some(6),
                    current_hp: Some(100),
                    skill_group1: vec![31070111],
                    passive_skill: vec![435011],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3074),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![2270001],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                career: Some(6),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31070111,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    invocation.card_index = 1;

    let result = run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert!(managers.buff.has_buff_id(10, 31070111));
    assert!(managers.buff.has_buff_id(10, 435011));
    assert!(!managers.buff.has_buff_id(11, 90071));
    assert_eq!(
        managers
            .buff
            .active_for(10)
            .find(|buff| buff.buff_id == Some(31070111))
            .and_then(|buff| buff.act_common_params.as_deref()),
        Some("1003#0")
    );

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let root = steps
        .iter()
        .find(|step| step.act_id == Some(31070111))
        .expect("the active skill owns its packet frame");
    assert_eq!(root.to_id, Some(-1));
    assert_eq!(
        root.act_effect
            .iter()
            .take(3)
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(sonettobuf::effect_type_enum::EffectType::Buffadd as i32),
            Some(sonettobuf::effect_type_enum::EffectType::None as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Fightstep as i32),
        ]
    );
    let passive = root.act_effect[2]
        .fight_step
        .as_ref()
        .expect("the psychube reaction stays nested under the active skill");
    assert_eq!(passive.act_id, Some(435011));
    assert_eq!(passive.from_id, Some(10));
    assert_eq!(passive.to_id, Some(-1));
}

#[test]
fn blood_value_use_skill_1009_drains_inside_nested_monitor_continue_channel_action() {
    use crate::engine::runtime::record::FrameItem;

    crate::test_support::init_config();
    let buff = |uid, buff_id, from_uid| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(from_uid),
        duration: Some(3),
        count: Some(1),
        ..Default::default()
    };
    let entity = |uid, team, hp, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(3_000),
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
                    1,
                    20_000,
                    vec![
                        buff(101, 6270501, 10),
                        buff(102, 31200184, 10),
                        buff(103, 31200124, 10),
                    ],
                ),
                entity(
                    11,
                    1,
                    20_000,
                    vec![
                        buff(104, 31260131, 11),
                        buff(105, 31260141, 11),
                        buff(106, 31260151, 11),
                    ],
                ),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 50_000, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [104331321, 31260171, 31200192],
        [
            6270501, 31200184, 31200124, 31260131, 31260141, 31260151, 31260161,
        ],
    );
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::BuffAct,
                key: crate::engine::skill::rule::DefinitionKey::new(953, "BloodPoolTag"),
            },
            crate::engine::mechanic::bloodtithe::rule::key(1),
            crate::engine::manager::gauge::GaugeOperation::Enable { max: Some(100) },
        ))
        .unwrap();
    managers.bank_rule_progress(
        10,
        102,
        crate::engine::skill::rule::DefinitionKey::new(1009, "BloodValueUseSkill"),
        6000,
        5000,
    );

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 104331321,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(10);
    invocation.card_index = 1;

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let outer = result
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::Skill {
                    skill_id: 104331321,
                    ..
                }
            )
        })
        .expect("outer enemy attack frame");
    let monitor = outer
        .items
        .iter()
        .find_map(|item| match item {
            FrameItem::Child(child)
                if matches!(
                    child.owner,
                    FrameOwner::BuffAct {
                        buff_id: 31260131,
                        ..
                    }
                ) =>
            {
                Some(child.as_ref())
            }
            _ => None,
        })
        .expect("MonitorContinueChannel 31260131 child frame");
    let expiation = monitor
        .items
        .iter()
        .find_map(|item| match item {
            FrameItem::Child(child)
                if matches!(
                    child.owner,
                    FrameOwner::Skill {
                        skill_id: 31260171,
                        ..
                    }
                ) =>
            {
                Some(child.as_ref())
            }
            _ => None,
        })
        .expect("nested Expiation 31260171 frame");
    let riposte_triggers_in_expiation = expiation
        .items
        .iter()
        .filter(|item| {
            matches!(
                item,
                FrameItem::Child(child)
                    if matches!(child.owner, FrameOwner::BuffAct { buff_id: 31200184, .. })
            )
        })
        .count();
    let riposte_triggers_in_outer = outer
        .items
        .iter()
        .filter(|item| {
            matches!(
                item,
                FrameItem::Child(child)
                    if matches!(child.owner, FrameOwner::BuffAct { buff_id: 31200184, .. })
            )
        })
        .count();
    assert_eq!(
        riposte_triggers_in_expiation, 1,
        "1009 BloodValueUseSkill must drain inside nested 31260171 before outer MonitorContinueChannel cleanup"
    );
    assert_eq!(
        riposte_triggers_in_outer, 0,
        "1009 BloodValueUseSkill must not also fire on the outer action after draining in the nested counterattack"
    );
    assert!(!managers.buff.has_buff_id(11, 31260141));
    assert!(managers.buff.has_buff_id(11, 31260161));
}

#[test]
fn blood_pool_tag_interleaves_per_target_during_mass_attack_before_attack_consumption() {
    use crate::engine::{
        manager::gauge::{GaugeCommand, GaugeOperation},
        runtime::{change::BattleChange, record::FrameItem},
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    crate::test_support::init_config();
    let buff = |uid, buff_id, from_uid, count| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(from_uid),
        count,
        ..Default::default()
    };
    let entity = |uid, team, hp, attack, ex_point_type, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(hp),
        ex_point_type: Some(ex_point_type),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 1, 20_000, 1_000, 1, vec![buff(101, 6270501, 10, None)]),
                entity(11, 1, 20_000, 1_000, 0, Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(
                -1,
                2,
                50_000,
                3_000,
                0,
                vec![buff(201, 301, -1, Some(1))],
            )],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [117373151], [6270501, 301]);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_gauge(GaugeCommand::new(
            CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(953, "BloodPoolTag"),
            },
            crate::engine::mechanic::bloodtithe::rule::key(1),
            GaugeOperation::Enable { max: Some(100) },
        ))
        .unwrap();

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 117373151,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(10);
    invocation.card_index = 1;

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let skill_frame = result
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::Skill {
                    skill_id: 117373151,
                    ..
                }
            )
        })
        .expect("mass attack 117373151 frame");
    let sequence = skill_frame
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                BattleChange::Hp(hp) => Some(format!("DAMAGE@{}", hp.target_uid)),
                BattleChange::ExPoint(
                    crate::engine::manager::ex_point::ExPointChanges::Value { change, .. },
                ) => Some(format!("EXPOINT@{}", change.target_uid)),
                BattleChange::Gauge(gauge) => Some(format!("BLOOD@{}", gauge.source_uid)),
                BattleChange::Buff(buff) => buff.change.added.as_ref().map(|added| {
                    format!(
                        "BUFFADD@{}#{}",
                        added.target_uid,
                        added.buff.buff_id.unwrap_or_default()
                    )
                }),
                _ => None,
            },
            FrameItem::Child(child) => match child.owner {
                FrameOwner::BuffAct { buff_id: 301, .. } => Some("ROUSING_MORALE".to_owned()),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        sequence,
        vec![
            "DAMAGE@10",
            "EXPOINT@10",
            "BLOOD@10",
            "DAMAGE@11",
            "EXPOINT@10",
            "BLOOD@11",
            "ROUSING_MORALE",
            "BUFFADD@10#303",
            "BUFFADD@11#303",
        ],
        "953 BloodPoolTag must settle per-target inline before Rousing Morale consumption and 208 AfterDamage buffs, without double-firing"
    );
}

#[test]
fn life_less_1213_triggers_dig_your_own_grave_immunity_and_phase_marker_below_threshold() {
    crate::test_support::init_config();
    let make_fight = |boss_hp| Fight {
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
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(boss_hp),
                passive_skill: vec![7253501],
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

    for (starting_hp, expect_triggered) in [(8_500, false), (7_500, true)] {
        let fight = make_fight(starting_hp);
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut catalog = SkillEffectCatalog::from_roots(config::configs::get(), [7253501], []);
        catalog.insert_alias(990001, 990001);
        catalog.insert(ParsedSkillEffect {
            skill_id: 990001,
            slots: Vec::new(),
        });
        catalog.insert_damage_rate(990001, 1_000);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 990001,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);

        run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();

        assert_eq!(
            managers.buff.has_buff_id(-1, 251300402),
            expect_triggered,
            "starting_hp={starting_hp}"
        );
        assert_eq!(
            managers.buff.has_buff_id(-1, 7253500),
            expect_triggered,
            "starting_hp={starting_hp}"
        );
    }
}
