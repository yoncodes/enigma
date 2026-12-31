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

#[test]
fn opposing_array_fear_loads_the_threshold_skill_before_the_tenth_layer() {
    let db = crate::test_support::game_data();
    for (status, threshold) in [
        (12110011, 10),
        (817000032, 10),
        (9270204, 10),
        (900045124, 10),
    ] {
        for layers in [threshold - 1, threshold] {
            let fight = Fight {
                version: Some(7),
                attacker: Some(FightTeam {
                    entitys: vec![FightEntityInfo {
                        uid: Some(10),
                        team_type: Some(1),
                        position: Some(1),
                        current_hp: Some(1_000),
                        attr: Some(sonettobuf::HeroAttribute {
                            hp: Some(1_000),
                            ..Default::default()
                        }),
                        buffs: vec![sonettobuf::BuffInfo {
                            uid: Some(920),
                            buff_id: Some(status),
                            from_uid: Some(10),
                            layer: Some(layers),
                            duration: Some(-1),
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
            let catalog = SkillEffectCatalog::from_fight(db, &fight);
            assert!(catalog.get(12110011).is_some());
            drain::run_owner_event(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::with_seed(421),
                TargetContext {
                    current_round: 3,
                    ..Default::default()
                },
                BattleEvent::Kind(crate::engine::event::kind::EventKind::SmallRoundEnd),
                &[10],
            )
            .unwrap();
            assert_eq!(
                managers.hp.current(10),
                if layers == threshold { 100 } else { 1_000 },
                "buff {status} layers {layers}"
            );
        }
    }
}
