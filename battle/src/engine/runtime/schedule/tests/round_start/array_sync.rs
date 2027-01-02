use super::*;
use crate::engine::manager::field::{FieldCommand, FieldDefinition, FieldOperation};

#[test]
fn four_seasons_redeploys_only_at_the_interval_when_absent() {
    init_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(100),
                passive_skill: vec![126100941],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [126100941], []);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

    for (round, stage, priority, deployments) in [
        (1, SetupStage::RoundStart, -1, 0),
        (5, SetupStage::RoundStartCondition, 100, 0),
        (5, SetupStage::RoundStart, -1, 1),
        (10, SetupStage::RoundStart, -1, 0),
    ] {
        let result = drain::run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: round,
                ..Default::default()
            },
            stage,
            priority,
        )
        .unwrap();
        assert_eq!(
            result
                .events
                .iter()
                .filter(|event| matches!(event, BattleEvent::FieldChanged(_)))
                .count(),
            deployments,
            "round {round}, {stage:?}"
        );
    }

    let field = managers.field.get(2).unwrap();
    assert_eq!(field.definition.field_id, 1261001);
    assert_eq!(field.definition.duration, 4);
    assert_eq!(field.create_uid, -2);
    assert!(managers.field.get(1).is_none());
}

#[test]
fn defender_array_sync_runs_before_actions_once() {
    init_config();
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2),
                FightEntityInfo {
                    passive_skill: vec![116330010],
                    ..entity(-2, 2)
                },
                FightEntityInfo {
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(109330114),
                        from_uid: Some(-3),
                        ..Default::default()
                    }],
                    ..entity(-3, 2)
                },
            ],
            sp_entitys: vec![entity(-4, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [116330010], []);
    for (version, early_count, expected_ordinary) in
        [(7, 1, vec![10, -2, -4]), (6, 0, vec![10, -1, -2, -3, -4])]
    {
        let fight = Fight {
            version: Some(version),
            ..fight.clone()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        for (team, create_uid) in [(1, 10), (2, -1)] {
            managers
                .field
                .execute_command(FieldCommand {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(50019, "AddMagicCircle"),
                    },
                    team,
                    operation: FieldOperation::DeployIfAbsent {
                        definition: FieldDefinition {
                            field_id: 20028,
                            duration: 2,
                        },
                        create_uid,
                        initial_level: 0,
                        thresholds: Vec::new(),
                    },
                })
                .unwrap();
        }

        let mut determinism = RoundDeterminism::default();
        let context = TargetContext {
            current_round: 5,
            defender_start_round: Some(5),
            ..Default::default()
        };
        let early = run_before_ai_round_start(
            BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
            2,
            &[],
            (version == 7).then_some(2),
        )
        .unwrap();
        let boss_grants = |result: &DrainResult| {
            result.events.iter().filter(|event| {
                matches!(event, BattleEvent::BuffAdded(change) if change.target_uid == -1 && change.buff_id == 116330011)
            }).count()
        };
        assert_eq!(boss_grants(&early), early_count);
        assert_eq!(managers.buff.has_buff_id(-2, 116330011), version == 7);
        for uid in [10, -3, -4] {
            assert!(!managers.buff.has_buff_id(uid, 116330011));
        }

        let ordinary = crate::engine::skill::subscriber::for_compiled_setup_stage(
            &pool,
            &managers,
            &catalog,
            SetupStage::BuffSync,
            0,
            None,
        )
        .unwrap();
        let owners = ordinary
            .iter()
            .map(|subscriber| subscriber.owner_uid)
            .collect::<Vec<_>>();
        assert_eq!(owners, expected_ordinary);
        let late = drain::run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            context,
            SetupStage::BuffSync,
            0,
        )
        .unwrap();
        assert_eq!(boss_grants(&late), 1 - early_count);
        assert!(!managers.buff.has_buff_id(-3, 116330011));
    }
}

#[test]
fn opposing_array_round_start_runs_for_its_living_field_receivers() {
    init_config();
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                passive_skill: vec![12510012],
                ..entity(-1, 2)
            }],
            sp_entitys: vec![entity(-2, 2), entity(-4, 2)],
            sub_entitys: vec![entity(-3, 2)],
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [1251001, 121300132], []);
    assert!(catalog.get(12510012).is_some());

    for (version, field) in [
        (7, Some(1251001)),
        (7, Some(1211001)),
        (7, None),
        (6, Some(1251001)),
    ] {
        let fight = Fight {
            version: Some(version),
            ..fight.clone()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let origin = CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(50019, "AddMagicCircle"),
        };
        if let Some(field_id) = field {
            managers
                .field
                .execute_command(FieldCommand {
                    origin,
                    team: 1,
                    operation: FieldOperation::DeployIfAbsent {
                        definition: FieldDefinition {
                            field_id,
                            duration: 2,
                        },
                        create_uid: 10,
                        initial_level: 0,
                        thresholds: Vec::new(),
                    },
                })
                .unwrap();
        }
        let subscribers = |managers: &BattleManagers, stage, priority| {
            crate::engine::skill::subscriber::for_compiled_setup_stage(
                &pool,
                managers,
                &catalog,
                stage,
                priority,
                Some(2),
            )
            .unwrap()
        };
        for priority in [101, 102] {
            assert!(subscribers(&managers, SetupStage::RoundStartCondition, priority).is_empty());
        }
        let late = subscribers(&managers, SetupStage::RoundStartLate, 0);
        let native = late
            .iter()
            .filter(|subscriber| subscriber.owner_uid == -1 && subscriber.skill_id == 12510012)
            .collect::<Vec<_>>();
        assert_eq!(native.len(), 1);
        assert!(native[0].enemy_array_side_uid.is_none());
        let round_start = |managers: &mut BattleManagers, team| {
            let mut determinism = RoundDeterminism::default();
            determinism.enqueue_random_buffs([3092, 5112, 31000241, 7111]);
            run_before_ai_round_start(
                BattleAccess::new(
                    managers,
                    &pool,
                    &catalog,
                    &mut determinism,
                    TargetContext::default(),
                ),
                2,
                &[],
                team,
            )
            .unwrap()
        };
        let grant_targets = |result: &DrainResult| {
            result
                .events
                .iter()
                .filter_map(|event| match event {
                    BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change)
                        if change.source_uid == change.target_uid =>
                    {
                        Some(change.target_uid)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let result = round_start(&mut managers, Some(2));
        let grants = grant_targets(&result);
        assert_eq!(grants.iter().filter(|&&uid| uid == -1).count(), 1);
        let expected = if version == 7 && field == Some(1251001) {
            &[-2, -4][..]
        } else {
            &[]
        };
        assert_eq!(
            grants
                .iter()
                .copied()
                .filter(|&uid| uid != -1)
                .collect::<Vec<_>>(),
            expected
        );
        if version == 7 && field == Some(1251001) {
            use crate::engine::manager::conduit::ConduitChange;

            let power_clear = result
                .outcomes
                .iter()
                .position(|outcome| {
                    matches!(
                        outcome,
                        RuleOutcome::Conduit(ConduitChange::PowersReset { team: 2 })
                    )
                })
                .unwrap();
            let applied_buffs = |outcomes: &[RuleOutcome]| {
                outcomes
                    .iter()
                    .filter(|outcome| matches!(outcome, RuleOutcome::Buff(_)))
                    .count()
            };
            assert_eq!(applied_buffs(&result.outcomes[..power_clear]), 0);
            assert_eq!(applied_buffs(&result.outcomes[power_clear + 1..]), 3);

            let mut skipped = BattleManagers::seeded(&fight);
            skipped.field = managers.field.clone();
            let result = round_start(&mut skipped, None);
            assert_eq!(grant_targets(&result), [-1]);
        }

        if field.is_some() {
            managers
                .field
                .execute_command(FieldCommand {
                    origin,
                    team: 1,
                    operation: FieldOperation::Remove,
                })
                .unwrap();
            let result = round_start(&mut managers, Some(2));
            assert!(!result.events.iter().any(
                |event| matches!(event, BattleEvent::BuffAdded(change) if change.target_uid != -1)
            ));
        }
        if version == 7 && field == Some(1251001) {
            managers
                .field
                .execute_command(FieldCommand {
                    origin,
                    team: 2,
                    operation: FieldOperation::DeployIfAbsent {
                        definition: FieldDefinition {
                            field_id: 1251001,
                            duration: 2,
                        },
                        create_uid: -1,
                        initial_level: 0,
                        thresholds: Vec::new(),
                    },
                })
                .unwrap();
            let mut determinism = RoundDeterminism::default();
            determinism.enqueue_random_buffs([3092, 5112]);
            let result = drain::run_round_sync_setup_in_owner_order(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext::default(),
                &[10, crate::engine::fight::rules::ATTACKER_SIDE_UID],
            )
            .unwrap();
            let grants = result.events.iter().filter(|event| {
                matches!(event, BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change)
                    if change.source_uid == 10 && change.target_uid == 10)
            });
            assert_eq!(grants.count(), 1);
        }
    }
}

#[test]
fn opposing_array_early_round_grants_once_on_the_live_receiving_side() {
    init_config();
    let actor = |uid, team, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    for (source, field, status, amount) in [
        (71600081, 20002, 7160022, 1),
        (71600082, 20003, 7160023, 1),
        (1173004, 20007, 117300101, 2),
        (1173005, 20008, 4150001, 3),
        (1173006, 20009, 117300301, 2),
        (1173010, 20010, 117300301, 2),
        (1201008, 20021, 117300301, 2),
    ] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![actor(10, 1, 1_000), actor(11, 1, 0)],
                sub_entitys: vec![actor(12, 1, 1_000)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![actor(-1, 2, 1_000)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [source], []);
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .field
            .execute_command(FieldCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(50019, "AddMagicCircle"),
                },
                team: 2,
                operation: FieldOperation::DeployIfAbsent {
                    definition: FieldDefinition {
                        field_id: field,
                        duration: 4,
                    },
                    create_uid: -1,
                    initial_level: 0,
                    thresholds: Vec::new(),
                },
            })
            .unwrap();
        let mut rng = RoundDeterminism::with_seed(421);
        drain::run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut rng,
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
            SetupStage::RoundStart,
            -1,
        )
        .unwrap();
        assert_eq!(
            managers.buff.buff_id_amount(10, status),
            amount,
            "field {field}"
        );
        for uid in [11, 12, -1] {
            assert!(!managers.buff.has_buff_id(uid, status));
        }
    }
}

#[test]
fn opposing_array_penalties_follow_the_casting_actor_and_exclude_the_ultimate_or_rank_three() {
    use crate::engine::skill::action::{
        SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget,
    };
    let db = crate::test_support::game_data();
    let entity = |uid, team, pos| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(pos),
        model_id: Some(3023),
        current_hp: Some(1000),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(1000),
            attack: Some(10),
            ..Default::default()
        }),
        skill_group1: vec![30230111, 30230112, 30230113],
        ex_skill: Some(30230131),
        ..Default::default()
    };
    for (field, spell, expected) in [
        (23001, 30230111, 850),
        (23001, 30230131, 1000),
        (23002, 30230111, 900),
        (23002, 30230112, 900),
        (23002, 30230113, 1000),
    ] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![entity(10, 1, 1), entity(11, 1, 2)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, 2, 1)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog =
            SkillEffectCatalog::from_roots(db, [231040171, 231040172, 231040173, spell], []);
        managers
            .field
            .execute_command(FieldCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(50019, "AddMagicCircle"),
                },
                team: 2,
                operation: FieldOperation::DeployIfAbsent {
                    definition: FieldDefinition {
                        field_id: field,
                        duration: 3,
                    },
                    create_uid: -1,
                    initial_level: 0,
                    thresholds: Vec::new(),
                },
            })
            .unwrap();
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: spell,
        });
        cast.target = SkillTarget::Explicit(-1);
        cast.mode = SkillExecutionMode::Active;
        cast.card_index = 1;
        drain::run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::with_seed(421),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            [RuleOp::Skill(cast)],
        )
        .unwrap();
        assert_eq!(
            managers.hp.current(10),
            expected,
            "field {field} spell {spell}"
        );
        assert_eq!(managers.hp.current(11), 1000);
    }
}

#[test]
fn opposing_array_round_end_uses_current_or_max_life_once_until_removed() {
    use crate::engine::event::kind::EventKind;
    let db = crate::test_support::game_data();
    let actor = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(1),
        current_hp: Some(800),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    for (field, skill, phase, expected) in [
        (20005, 901203653, EventKind::SmallRoundEnd, 750),
        (20012, 11950033, EventKind::RoundEnd, 640),
        (23001, 231040171, EventKind::RoundEndEntitySettlement, 680),
        (23002, 231040172, EventKind::RoundEndEntitySettlement, 720),
    ] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![actor(10, 1)],
                sub_entitys: vec![FightEntityInfo {
                    position: Some(-1),
                    ..actor(11, 1)
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![actor(-1, 2)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog =
            SkillEffectCatalog::from_roots(db, [skill, 231040173, 901203652, 11950032], []);
        let origin = CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(50019, "AddMagicCircle"),
        };
        managers
            .field
            .execute_command(FieldCommand {
                origin,
                team: 2,
                operation: FieldOperation::DeployIfAbsent {
                    definition: FieldDefinition {
                        field_id: field,
                        duration: 3,
                    },
                    create_uid: -1,
                    initial_level: 0,
                    thresholds: Vec::new(),
                },
            })
            .unwrap();
        let settle = |managers: &mut BattleManagers| {
            drain::run_owner_event(
                managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::with_seed(421),
                TargetContext {
                    current_round: 2,
                    ..Default::default()
                },
                BattleEvent::Kind(phase),
                &[10, 11],
            )
            .unwrap()
        };
        let mut replay = managers.clone();
        let result = settle(&mut managers);
        let repeated = settle(&mut replay);
        assert_eq!(
            crate::engine::packet::timeline::project_test(&result.frames).unwrap(),
            crate::engine::packet::timeline::project_test(&repeated.frames).unwrap()
        );
        assert_eq!(managers.hp.current(10), expected, "field {field}");
        assert_eq!(managers.hp.current(11), 800);
        assert_eq!(managers.hp.current(-1), 800);
        managers
            .field
            .execute_command(FieldCommand {
                origin,
                team: 2,
                operation: FieldOperation::Remove,
            })
            .unwrap();
        settle(&mut managers);
        assert_eq!(
            managers.hp.current(10),
            expected,
            "field {field} after removal"
        );
    }
}

#[test]
fn poison_array_condition_is_owned_by_living_opposing_entry_lanes() {
    init_config();
    let entity = |uid, team, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(hp),
        ..Default::default()
    };
    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 100), entity(-2, 2, 0)],
            sp_entitys: vec![entity(-3, 2, 100)],
            sub_entitys: vec![entity(-4, 2, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30980151], []);
    for (version, deployment) in [(7, true), (7, false), (6, true)] {
        fight.version = Some(version);
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        if deployment {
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
                            field_id: 22100003,
                            duration: 2,
                        },
                        create_uid: 10,
                        initial_level: 0,
                        thresholds: Vec::new(),
                    },
                })
                .unwrap();
        }
        let owners = |stage, priority| {
            crate::engine::skill::subscriber::for_compiled_setup_stage(
                &pool,
                &managers,
                &catalog,
                stage,
                priority,
                Some(2),
            )
            .unwrap()
            .into_iter()
            .filter_map(|subscriber| {
                subscriber
                    .enemy_array_side_uid
                    .map(|_| subscriber.owner_uid)
            })
            .collect::<Vec<_>>()
        };
        let expected: &[i64] = if version == 7 && deployment {
            &[-1, -3]
        } else {
            &[]
        };
        assert_eq!(owners(SetupStage::RoundStartCondition, 101), expected);
        assert!(owners(SetupStage::RoundStartLate, 0).is_empty());
    }
}
