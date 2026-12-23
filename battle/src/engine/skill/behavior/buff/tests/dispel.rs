use super::*;

#[test]
fn disperse_one_compiles_status_arguments_into_one_manager_command() {
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(30003, "Disperse1"),
        vec![1, 3, 5],
        vec!["1".into(), "3".into(), "5".into()],
    );

    let Some(commands) = dispel_commands(-1, &behavior) else {
        panic!("expected a status dispel command");
    };
    let [BuffCommand::Dispel(command)] = commands.as_slice() else {
        panic!("expected a status dispel command");
    };
    assert_eq!(command.target_uid, -1);
    assert_eq!(command.count, 0);
    assert_eq!(
        command.statuses,
        vec![
            BuffStatus::StatsUp,
            BuffStatus::Counter,
            BuffStatus::PositiveStatus,
        ]
    );
    assert!(command.origin.key.matches(30003, "Disperse1"));

    let definition = registry::find_key(30003, "Disperse1").unwrap();
    assert!(
        definition
            .supports
            .is_some_and(|supports| supports(&behavior))
    );
    let unsupported = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(30003, "Disperse1"),
        vec![99],
        vec!["99".into()],
    );
    assert!(
        !definition
            .supports
            .is_some_and(|supports| supports(&unsupported))
    );
}

#[test]
fn ordered_dispel_commits_by_category_and_retains_shield() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                buffs: [30560101, 4021, 30980125, 30980145, 30470151]
                    .into_iter()
                    .enumerate()
                    .map(|(index, buff_id)| BuffInfo {
                        buff_id: Some(buff_id),
                        uid: Some(index as i64 + 1),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    for (opcode, name, expected) in [
        (30016, "Disperse3", [3, 2, 1, 4]),
        (30003, "Disperse1", [1, 2, 3, 4]),
    ] {
        let spec = crate::engine::skill::behavior::classify::BehaviorSpec::new(opcode, name);
        let behavior = ParsedBehavior::from_spec(
            spec,
            vec![2, 4, 6],
            ["2", "4", "6"].map(str::to_owned).to_vec(),
        );
        let definition = registry::find(&behavior).unwrap();
        assert!(
            definition
                .supports
                .is_some_and(|supports| supports(&behavior))
        );
        let mut managers = BattleManagers::seeded(&fight);
        let mut commands = dispel_commands(-1, &behavior).unwrap();
        assert_eq!(commands.len(), 1);
        let changes = managers.execute_buff(commands.remove(0)).unwrap();
        let removed = changes.change.removed;
        assert_eq!(
            removed
                .iter()
                .filter_map(|change| change.buff.uid)
                .collect::<Vec<_>>(),
            expected
        );
        assert!(removed.iter().all(|change| change.config_effect == opcode));
        assert!(managers.buff.has_buff_id(-1, 30470151));
    }

    let definition = registry::find_key(30016, "Disperse3").unwrap();
    for (args, raw) in [
        (vec![5], vec!["5"]),
        (vec![2, 6], vec!["2", "6"]),
        (vec![6, 4, 2], vec!["6", "4", "2"]),
    ] {
        let spec = crate::engine::skill::behavior::classify::BehaviorSpec::new(30016, "Disperse3");
        let behavior =
            ParsedBehavior::from_spec(spec, args, raw.into_iter().map(str::to_owned).collect());
        assert!(!definition.supports.unwrap()(&behavior));
    }
}

#[test]
fn purify_all_uses_every_argument_as_a_removable_status() {
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(20003, "Purify1"),
        Vec::new(),
        vec!["2,4,6".into()],
    );

    let definition = crate::engine::skill::behavior::registry::find(&behavior).unwrap();
    assert!(
        definition
            .supports
            .is_some_and(|supports| supports(&behavior))
    );

    let Some(commands) = dispel_commands(11, &behavior) else {
        panic!("expected a purify command");
    };
    let [BuffCommand::Dispel(command)] = commands.as_slice() else {
        panic!("expected a purify command");
    };
    assert_eq!(command.target_uid, 11);
    assert_eq!(command.count, 0);
    assert_eq!(
        command.statuses,
        vec![
            BuffStatus::StatsDown,
            BuffStatus::Control,
            BuffStatus::NegativeStatus,
        ]
    );
    assert_eq!(command.order, DispelOrder::ConfiguredStatus);
    assert!(command.origin.key.matches(20003, "Purify1"));
}

#[test]
fn purify1_commits_removals_in_configured_status_order() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                buffs: [4150001, 31340001, 30810104, 300403, 300404]
                    .into_iter()
                    .enumerate()
                    .map(|(index, buff_id)| BuffInfo {
                        buff_id: Some(buff_id),
                        uid: Some(index as i64 + 1),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(20003, "Purify1"),
        vec![2, 4, 6],
        ["2", "4", "6"].map(str::to_owned).to_vec(),
    );
    let mut managers = BattleManagers::seeded(&fight);
    let mut commands = dispel_commands(-1, &behavior).unwrap();
    assert_eq!(commands.len(), 1);
    let changes = managers.execute_buff(commands.remove(0)).unwrap();
    let removed_uids = changes
        .change
        .removed
        .iter()
        .filter_map(|change| change.buff.uid)
        .collect::<Vec<_>>();
    assert_eq!(removed_uids, vec![3, 4, 5, 1, 2]);
    assert!(
        changes
            .change
            .removed
            .iter()
            .all(|change| change.config_effect == 20003)
    );
}

#[test]
fn disperse_unknown_status_arguments_match_buff_id_or_type() {
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(30009, "Disperse2"),
        vec![9290109],
        vec!["9290109".into()],
    );

    let commands = dispel_commands(11, &behavior).unwrap();

    assert!(matches!(
        commands.as_slice(),
        [BuffCommand::Remove(BuffRemove {
            target_uid: 11,
            selector: BuffRemoveSelector::IdOrType(9290109),
            ..
        })]
    ));
    let BuffCommand::Remove(command) = &commands[0] else {
        unreachable!();
    };
    assert!(command.origin.key.matches(30009, "Disperse2"));
}

#[test]
fn disperse_two_removes_buff_matching_type_id() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-3),
                buffs: vec![BuffInfo {
                    buff_id: Some(30251),
                    uid: Some(1135),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(30009, "Disperse2"),
        vec![8011],
        vec!["8011".into()],
    );

    let mut managers = BattleManagers::seeded(&fight);
    let mut commands = dispel_commands(-3, &behavior).unwrap();
    assert_eq!(commands.len(), 1);
    let changes = managers.execute_buff(commands.remove(0)).unwrap();

    assert_eq!(
        changes
            .change
            .removed
            .iter()
            .map(|change| (change.buff.buff_id, change.buff.uid, change.config_effect))
            .collect::<Vec<_>>(),
        vec![(Some(30251), Some(1135), 30009)]
    );
    assert!(!managers.buff.has_buff_id(-3, 30251));
}

#[test]
fn disperse_configured_buff_keeps_its_exact_registry_identity() {
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(30004, "Disperse2"),
        vec![530000111],
        vec!["530000111".into()],
    );

    let definition = registry::find(&behavior).unwrap();
    assert!(
        definition
            .supports
            .is_some_and(|supports| supports(&behavior))
    );
    let commands = dispel_commands(11, &behavior).unwrap();
    let [BuffCommand::Remove(command)] = commands.as_slice() else {
        panic!("expected one buff removal command");
    };
    assert_eq!(command.target_uid, 11);
    assert_eq!(command.selector, BuffRemoveSelector::IdOrType(530000111));
    assert!(command.origin.key.matches(30004, "Disperse2"));
}

#[test]
fn eagle_exit_dispel_removes_the_configured_buff_type_family() {
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(90002, "Disperse2"),
        vec![8001],
        vec!["8001".into()],
    );

    let definition = registry::find(&behavior).unwrap();
    assert_eq!(definition.kind, BehaviorKind::DisperseTypeId);
    assert!(
        definition
            .supports
            .is_some_and(|supports| supports(&behavior))
    );
    let operations = remove_each_buff_family_ops(-1, &behavior).unwrap();
    let [RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(command)))] =
        operations.as_slice()
    else {
        panic!("expected one buff-family removal command");
    };
    assert_eq!(command.target_uid, -1);
    assert_eq!(command.selector, BuffRemoveSelector::IdOrType(8001));
    assert!(command.origin.key.matches(90002, "Disperse2"));

    for invalid in [Vec::new(), vec![0], vec![-1], vec![8001, 8002]] {
        assert!(
            !definition
                .supports
                .is_some_and(|supports| supports(&ParsedBehavior::new(
                    90002,
                    "Disperse2",
                    invalid
                )))
        );
    }
    let grouped = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(90002, "Disperse2"),
        vec![8001],
        vec!["8001,8002".into()],
    );
    assert!(
        !definition
            .supports
            .is_some_and(|supports| supports(&grouped))
    );
    assert!(registry::find_key(90002, "Disperse1").is_none());
}

#[test]
fn purify_two_removes_each_configured_family() {
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(20004, "Purify2"),
        vec![6003, 31040001, 31041001],
        vec!["6003".into(), "31040001".into(), "31041001".into()],
    );
    let definition = registry::find(&behavior).unwrap();

    assert_eq!(definition.kind, BehaviorKind::Purify2);
    assert!(definition.supports.unwrap()(&behavior));
    let operations = remove_each_buff_family_ops(10, &behavior).unwrap();
    assert!(matches!(
        operations.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                selector: BuffRemoveSelector::IdOrType(6003),
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                selector: BuffRemoveSelector::IdOrType(31040001),
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                selector: BuffRemoveSelector::IdOrType(31041001),
                ..
            }))),
        ]
    ));
    assert!(!definition.supports.unwrap()(&ParsedBehavior::new(
        20004,
        "Purify2",
        vec![6003, 0]
    )));
    assert!(!definition.supports.unwrap()(&ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(20004, "Purify2"),
        vec![6003],
        vec!["6003".into(), "bad".into()],
    )));
    assert!(registry::find_key(20004, "Purify1").is_none());
}

#[test]
fn eagle_death_dispatches_the_exact_cleanup_through_buff_manager() {
    use crate::engine::{
        event::payload::{BattleEvent, EntityDiedEvent},
        manager::BattleManagers,
        runtime::{determinism::RoundDeterminism, drain},
        skill::{effect::SkillEffectCatalog, target::TargetContext},
    };

    crate::test_support::init_config();
    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![30060141],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    buff_id: Some(30061),
                    uid: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    fight.attacker.as_mut().unwrap().entitys[0].current_hp = Some(0);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    drain::run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityDied(EntityDiedEvent {
            source_uid: -1,
            target_uid: 10,
        }),
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(-1, 30061));
}

#[test]
fn battlefield_cleanup_removes_every_listed_marker_in_configured_order() {
    use crate::engine::{
        event::{kind::EventKind, payload::BattleEvent},
        runtime::drain,
        skill::{effect::SkillEffectCatalog, target::TargetContext},
    };

    crate::test_support::init_config();
    let passive = 7253506;
    let saw_through = 7253502;
    let entity = |uid, buff_ids: &[i32]| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        passive_skill: vec![passive],
        buffs: buff_ids
            .iter()
            .enumerate()
            .map(|(index, &buff_id)| BuffInfo {
                uid: Some(uid * 10 + index as i64),
                buff_id: Some(buff_id),
                from_uid: Some(uid),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, &[7253505, 7253503, saw_through]),
                entity(11, &[7253504]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [passive], []);
    let mut managers = BattleManagers::seeded(&fight);
    let result = drain::run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::Kind(EventKind::RoundEndAfterSettlement),
    )
    .unwrap();

    let removed = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::BuffRemoved(change) => Some((change.target_uid, change.buff_id)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(removed, [(10, 7253503), (10, 7253505), (11, 7253504)]);
    assert!(managers.buff.has_buff_id(10, saw_through));
}

#[test]
fn force_dispel_requires_each_configured_id() {
    let supports = registry::find_key(60010, "DisperseForce2")
        .unwrap()
        .supports
        .unwrap();
    for (raw, arity, valid) in [
        (&["7253503"][..], 1, true),
        (&["7253503, 7253505"], 1, true),
        (&["7253503", "7253505"], 2, true),
        (&["7253503", "bad"], 2, false),
        (&["7253503", "0"], 2, false),
        (&["7253503", "7253505"], 3, false),
        (&["7253503,,7253505"], 1, false),
        (&["7253503，7253505"], 1, false),
    ] {
        let mut behavior = ParsedBehavior::from_spec(
            crate::engine::skill::behavior::classify::BehaviorSpec::new(60010, "DisperseForce2"),
            Vec::new(),
            raw.iter().map(|arg| (*arg).to_owned()).collect(),
        );
        behavior.raw_arity = arity;
        assert_eq!(supports(&behavior), valid, "{raw:?} with {arity} fields");
    }
}

#[test]
fn shell_death_cleanup_distinguishes_the_owner_from_the_carrier() {
    use crate::engine::{
        event::payload::{BattleEvent, EntityDiedEvent},
        mechanic::shell::ShellCommand,
        runtime::determinism::RoundDeterminism,
        skill::{action::SkillModifiers, behavior, target::TargetContext},
    };

    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                buffs: vec![BuffInfo {
                    uid: Some(52),
                    buff_id: Some(31090112),
                    layer: Some(3),
                    from_uid: Some(10),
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
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60010, "DisperseForce2"),
        vec![31090112],
        vec!["31090112".into()],
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    let mut resolve = |defeated_uid| {
        let event = BattleEvent::EntityDied(EntityDiedEvent {
            source_uid: -2,
            target_uid: defeated_uid,
        });
        behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 31090141,
                transfer_count: 1,
                event: Some(&event),
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap()
    };

    let ops = resolve(-1);
    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Shell(
            ShellCommand::Retrieve {
                source_uid: 10,
                target_uid: -1,
                stock_buff_id: 31090111,
                amount: -1,
                ..
            }
        ))]
    ));
    let own_defeat = resolve(10);
    let [RuleOp::Command(BattleCommand::Buff(command @ BuffCommand::ForceExpire(remove)))] =
        own_defeat.as_slice()
    else {
        panic!("expected removal of the deployed shell at the owner's defeat: {own_defeat:?}");
    };
    assert_eq!(remove.target_uid, -1);
    let changes = managers.execute_buff(command.clone()).unwrap();
    let [removed] = changes.change.removed.as_slice() else {
        panic!("expected one expired deployed shell");
    };
    assert_eq!(removed.config_effect, 60010);
    assert_eq!(removed.buff.layer, Some(3));
    assert_eq!(managers.buff.buff_id_amount(-1, 31090112), 0);
    assert_eq!(managers.buff.buff_id_amount(10, 31090111), 0);
}

#[test]
fn purify_x_keeps_the_limit_separate_from_status_arguments() {
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(20020, "PurifyX"),
        vec![1, 2, 4, 6],
        vec!["1".into(), "2".into(), "4".into(), "6".into()],
    );

    let Some(commands) = dispel_commands(11, &behavior) else {
        panic!("expected a limited purify command");
    };
    let [BuffCommand::Dispel(command)] = commands.as_slice() else {
        panic!("expected a limited purify command");
    };
    assert_eq!(command.target_uid, 11);
    assert_eq!(command.count, 1);
    assert_eq!(
        command.statuses,
        vec![
            BuffStatus::StatsDown,
            BuffStatus::Control,
            BuffStatus::NegativeStatus,
        ]
    );
    assert!(command.origin.key.matches(20020, "PurifyX"));
}

#[test]
fn enemy_purify_x_uses_its_exact_positive_status_row() {
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60064, "PurifyX"),
        vec![2, 1, 5],
        vec!["2".into(), "1".into(), "5".into()],
    );

    let commands = dispel_commands(-1, &behavior).unwrap();
    let [BuffCommand::Dispel(command)] = commands.as_slice() else {
        panic!("expected a limited enemy dispel command");
    };
    assert_eq!(command.count, 2);
    assert_eq!(
        command.statuses,
        vec![BuffStatus::StatsUp, BuffStatus::PositiveStatus]
    );
    assert!(command.origin.key.matches(60064, "PurifyX"));
}

#[test]
fn excluded_dispel_preserves_matching_buff_ids_and_types() {
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60060, "DisperseExclude"),
        vec![4150001, 2, 6],
        vec!["4150001".into(), "2,6".into()],
    );

    let BuffCommand::Dispel(command) = excluded_dispel_command(10, &behavior).unwrap() else {
        panic!("expected an excluded dispel command");
    };
    assert_eq!(
        command.statuses,
        vec![BuffStatus::StatsDown, BuffStatus::NegativeStatus]
    );
    assert_eq!(command.excluded_ids_or_types, vec![4150001]);
    assert!(command.origin.key.matches(60060, "DisperseExclude"));
}

#[test]
fn purify_x_selects_observed_random_buff_types_over_earlier_active_buffs() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                buffs: [2130015, 22301643, 30470151]
                    .into_iter()
                    .enumerate()
                    .map(|(index, buff_id)| BuffInfo {
                        buff_id: Some(buff_id),
                        uid: Some(index as i64 + 1),
                        from_uid: Some(-1),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = crate::engine::skill::effect::SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31270121],
        [],
    );
    let slot = catalog
        .get(31270121)
        .unwrap()
        .slots
        .iter()
        .find(|slot| slot.behavior.spec.kind == BehaviorKind::PurifyX)
        .expect("31270121 PurifyX slot");
    let definition = registry::find(&slot.behavior).unwrap();
    let rule = crate::engine::skill::rule::ConfiguredRuleKey::new(
        slot.behavior.effect_id,
        slot.behavior.slot,
        definition.key,
    );

    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::with_seed(1);
    determinism.replace_random_buff_pools([
        crate::engine::runtime::determinism::RandomBuffChoice {
            rule,
            source_uid: 10,
            target_uid: 10,
            buff_ids: vec![22301643],
        },
    ]);
    let mut modifiers = crate::engine::skill::behavior::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let ops = crate::engine::skill::behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31270121,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot.behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(command))] = ops.as_slice() else {
        panic!("expected one PurifyX command: {ops:?}");
    };
    let changes = managers.execute_buff(command.clone()).unwrap();
    let removed_ids = changes
        .change
        .removed
        .iter()
        .filter_map(|change| change.buff.buff_id)
        .collect::<Vec<_>>();
    assert_eq!(removed_ids, vec![22301643]);
    assert!(managers.buff.has_buff_id(10, 2130015));
    assert!(managers.buff.has_buff_id(10, 30470151));

    // Unseeded fallback still selects exactly one removable eligible debuff type and leaves shields untouched.
    let mut unseeded_managers = BattleManagers::seeded(&fight);
    let mut unseeded_determinism =
        crate::engine::runtime::determinism::RoundDeterminism::with_seed(42);
    let ops = crate::engine::skill::behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31270121,
            transfer_count: 1,
            event: None,
            managers: &unseeded_managers,
            pool: &pool,
            determinism: &mut unseeded_determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot.behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(command))] = ops.as_slice() else {
        panic!("expected one unseeded PurifyX command: {ops:?}");
    };
    let changes = unseeded_managers.execute_buff(command.clone()).unwrap();
    assert_eq!(changes.change.removed.len(), 1);
    let removed_id = changes.change.removed[0].buff.buff_id.unwrap();
    assert!(matches!(removed_id, 2130015 | 22301643));
    assert!(unseeded_managers.buff.has_buff_id(10, 30470151));
}

#[test]
fn disperse_force1_60011_supports_configured_status_lists_and_ignores_cannot_remove() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = crate::engine::skill::effect::SkillEffectCatalog::from_roots(
        db,
        [117371036, 117371055],
        [],
    );
    assert!(catalog.issues(117371036).is_empty());
    assert!(catalog.issues(117371055).is_empty());

    let slot = catalog
        .get(117371036)
        .unwrap()
        .slots
        .iter()
        .find(|slot| slot.behavior.spec.key.opcode == 60011)
        .expect("117371036 slot 2 should compile 60011 DisperseForce1");

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                buffs: vec![
                    BuffInfo {
                        buff_id: Some(31270301),
                        uid: Some(1),
                        layer: Some(2),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(117371065),
                        uid: Some(2),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded_with_catalog(
        crate::catalog::BattleCatalog::new(db),
        &fight,
        crate::engine::fight::versions::FightVersion::V7,
    )
    .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = crate::engine::skill::behavior::rule_ops(
        BehaviorOpContext {
            source_uid: -5,
            source_team: 2,
            target_uid: 10,
            active_skill_id: 117371036,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot.behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(command))] = ops.as_slice() else {
        panic!("expected single BuffCommand::Dispel: {ops:?}");
    };
    let changes = managers.execute_buff(command.clone()).unwrap();
    let removed_ids: Vec<_> = changes
        .change
        .removed
        .iter()
        .filter_map(|removed| removed.buff.buff_id)
        .collect();
    // 117371065 (type 1) is dispelled before 31270301 (type 5, cannotRemove=true).
    assert_eq!(removed_ids, vec![117371065, 31270301]);
}
