use super::*;
use crate::test_support::frame_contains_skill;

#[test]
fn round_start_removes_hp_restored_above_the_dissonance_value() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(900),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(1000),
                    buff_id: Some(108_300_002),
                    from_uid: Some(0),
                    layer: Some(1),
                    act_info: vec![sonettobuf::BuffActInfo {
                        act_id: Some(1059),
                        param: vec![700],
                        str_param: Some(String::new()),
                    }],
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
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
        0,
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 700);
    let trims = round
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Hp(execution) => execution.changes.hp,
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(trims.len(), 1);
    assert_eq!((trims[0].before, trims[0].after), (900, 700));
}

#[test]
fn v7_round_start_merges_round_start_and_buff_gate_passives_in_passive_order() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(1_000),
                passive_skill: vec![31430172, 31430144],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31430121),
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
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let duration = managers.catalog().magic_circle(30003).unwrap().duration;
    managers
        .field
        .execute_command(FieldCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 30003,
                    duration,
                },
                create_uid: 10,
                initial_level: 3,
                thresholds: Vec::new(),
            },
        })
        .unwrap();

    let (round, _) = run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        1,
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&round.frames).unwrap();

    fn collect_child_skill_containers(step: &sonettobuf::FightStep, out: &mut Vec<Vec<i32>>) {
        let direct_skills: Vec<i32> = step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
            .filter(|id| *id == 31430172 || *id == 31430144)
            .collect();
        if !direct_skills.is_empty() {
            out.push(direct_skills);
        }
        for effect in &step.act_effect {
            if let Some(child) = effect.fight_step.as_ref() {
                collect_child_skill_containers(child, out);
            }
        }
    }

    let mut containers = Vec::new();
    for step in &steps {
        collect_child_skill_containers(step, &mut containers);
    }
    let buff_gate_containers: Vec<_> = containers
        .into_iter()
        .filter(|skills| skills.contains(&31430172))
        .collect();
    assert_eq!(buff_gate_containers, vec![vec![31430172, 31430144]]);
}

#[test]
fn round_start_duration_updates_follow_shifted_entity_positions() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    buffs: vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(31460124),
                        from_uid: Some(10),
                        duration: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    position: Some(2),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    buffs: vec![BuffInfo {
                        uid: Some(101),
                        buff_id: Some(31460124),
                        from_uid: Some(20),
                        duration: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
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

    managers
        .execute_move_back(crate::engine::manager::entity::position::MoveBackCommand {
            origin: crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::BuffAct,
                key: crate::engine::skill::rule::DefinitionKey::new(1000, "MoveBack"),
            },
            target_uid: 10,
            distance: 1,
        })
        .unwrap();

    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[],
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&started.steps.frames).unwrap();
    let updated_targets = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffupdate as i32)
        })
        .filter_map(|effect| effect.target_id)
        .collect::<Vec<_>>();
    assert_eq!(updated_targets, vec![20, 10]);
}

#[test]
fn version_seven_unifies_stage_104_buff_acts_into_round_start_sync() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        attack: Some(1_000),
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![
                        BuffInfo {
                            uid: Some(100),
                            buff_id: Some(30530212),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(101),
                            buff_id: Some(30530201),
                            from_uid: Some(10),
                            layer: Some(1),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    position: Some(2),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        attack: Some(1_000),
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![31170141, 31170143],
                    buffs: vec![BuffInfo {
                        uid: Some(102),
                        buff_id: Some(31170006),
                        from_uid: Some(20),
                        layer: Some(2),
                        ..Default::default()
                    }],
                    power_infos: vec![sonettobuf::PowerInfo {
                        power_id: Some(1),
                        num: Some(2),
                        max: Some(10),
                    }],
                    ..Default::default()
                },
                crate::engine::manager::emitter::activation_entity(),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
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
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            crate::engine::skill::rule::CommandOrigin {
                domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                key: crate::engine::skill::rule::DefinitionKey::new(0, "TestSetup"),
            },
            crate::engine::mechanic::impromptu::inspiration_key(
                crate::engine::manager::emitter::UID,
            ),
            crate::engine::manager::gauge::GaugeOperation::Enable { max: None },
        ))
        .unwrap();
    managers.execute_emitter(crate::engine::manager::emitter::EmitterCommand {
        origin: crate::engine::skill::rule::CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
            key: crate::engine::skill::rule::DefinitionKey::new(0, "TestSetup"),
        },
        operation: crate::engine::manager::emitter::EmitterOperation::Enable(
            crate::engine::mechanic::impromptu::ImpromptuDefinition::new(11, 22, 150),
        ),
    });
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[],
    )
    .unwrap();

    let fantasy_root = started
        .steps
        .frames
        .iter()
        .position(|frame| frame_contains_buff_act(frame, 1086))
        .expect("stage-104 ToothFairyFantasy buff act ran");
    let threshold_root = started
        .steps
        .frames
        .iter()
        .position(|frame| frame_contains_skill(frame, 31170141))
        .expect("stage-104 threshold skill 31170141 ran");
    let post_sync_root = started
        .steps
        .frames
        .iter()
        .position(|frame| frame_contains_skill(frame, 31170143))
        .expect("post-sync skill 31170143 ran");

    assert_eq!(fantasy_root, threshold_root);
    assert!(matches!(
        started.steps.frames[fantasy_root].owner,
        FrameOwner::RoundPhase(RoundPhase::RoundStartSync)
    ));
    assert!(threshold_root < post_sync_root);
}

#[test]
fn stage_103_expiry_reactions_settle_per_owner_before_next_owner_ticks() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![30870301],
                    buffs: vec![
                        BuffInfo {
                            uid: Some(100),
                            buff_id: Some(30870331),
                            from_uid: Some(10),
                            duration: Some(1),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(101),
                            buff_id: Some(30870321),
                            from_uid: Some(10),
                            duration: Some(2),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(102),
                            buff_id: Some(30870303),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    position: Some(2),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![
                        BuffInfo {
                            uid: Some(200),
                            buff_id: Some(30870321),
                            from_uid: Some(10),
                            duration: Some(2),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(201),
                            buff_id: Some(30870303),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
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

    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[],
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&started.steps.frames).unwrap();
    let settlement_step = steps
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect
                    .buff
                    .as_ref()
                    .is_some_and(|buff| buff.buff_id == Some(30870331))
            })
        })
        .expect("RoundStartSettlement step");
    let sequence = settlement_step
        .act_effect
        .iter()
        .filter_map(|effect| {
            if effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
            {
                let buff_id = effect.buff.as_ref().and_then(|buff| buff.buff_id)?;
                Some(("del", effect.target_id?, buff_id))
            } else if effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Buffupdate as i32)
            {
                let buff_id = effect.buff.as_ref().and_then(|buff| buff.buff_id)?;
                Some(("update", effect.target_id?, buff_id))
            } else if let Some(child) = effect.fight_step.as_ref() {
                Some(("skill", child.from_id?, child.act_id?))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(
        sequence,
        vec![
            ("del", 10, 30870331),
            ("update", 10, 30870321),
            ("skill", 10, 30870301),
            ("update", 20, 30870321),
        ]
    );
}
