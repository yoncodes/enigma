use super::*;

#[test]
fn barcarola_buff_behaviors_require_their_configured_operands() {
    assert!(supports_duration_change(&ParsedBehavior::new(
        20005,
        "AddBuffRound",
        vec![31080131, 1],
    )));
    assert!(!supports_duration_change(&ParsedBehavior::new(
        20005,
        "AddBuffRound",
        vec![31080131, 0],
    )));
    assert!(supports_consume_power_add_multi_buff(&ParsedBehavior::new(
        60150,
        "ConsumePowerAddMultiBuff1",
        vec![2, 3, 31080131, 1, 1, 31080111, 31080111],
    )));
    assert!(!supports_consume_power_add_multi_buff(
        &ParsedBehavior::new(60150, "ConsumePowerAddMultiBuff1", vec![2, 3, 31080131],)
    ));
}

#[test]
fn descriptor_reports_all_multi_buff_dependencies() {
    let behavior = ParsedBehavior::new(
        60150,
        "ConsumePowerAddMultiBuff1",
        vec![5, 3, 101, 1, 2, 102, 103],
    );

    assert_eq!(references(&behavior).buffs, vec![101, 102, 103]);
}

#[test]

fn replace_buff2_compiles_to_one_grant_without_consuming_sources() {
    crate::test_support::init_config();
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60176, "ReplaceBuff2"),
        vec![31140143, 10, 2],
        vec![
            "31140111,31140112".into(),
            "31140143".into(),
            "10".into(),
            "2".into(),
        ],
    );
    let definition = super::super::super::registry::find(&behavior).unwrap();
    assert!(
        definition
            .supports
            .is_some_and(|supports| supports(&behavior))
    );
    for raw in [
        "31140111,31140112#31140143#0#2",
        "31140111,,31140112#31140143#10#2",
        "31140111,31140111#31140143#10#2",
        "31140111,31140112#31140143#10#2#1",
    ] {
        let malformed = ParsedBehavior::from_spec(
            behavior.spec.clone(),
            Vec::new(),
            raw.split('#').map(str::to_owned).collect(),
        );
        assert!(!supports_layer_reward(&malformed), "{raw}");
    }
    assert!(supports_layer_reward(&ParsedBehavior::new(
        60176,
        "ReplaceBuff2",
        vec![31140111, 31140143, 10, 2],
    )));
    let mut trailing_empty = behavior.clone();
    trailing_empty.raw_arity = 5;
    assert!(!supports_layer_reward(&trailing_empty));
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(11),
                current_hp: Some(100),
                buffs: vec![
                    BuffInfo {
                        uid: Some(1),
                        buff_id: Some(31140111),
                        layer: Some(12),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(2),
                        buff_id: Some(31140112),
                        layer: Some(9),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 11,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &TargetPool::default(),
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))] = ops.as_slice() else {
        panic!("expected one buff grant");
    };

    assert_eq!(
        grant.origin.key,
        crate::engine::skill::rule::DefinitionKey::new(60176, "ReplaceBuff2")
    );
    assert_eq!((grant.buff_id, grant.amount), (31140143, Some(2)));
    managers.execute_buff(BuffCommand::Grant(*grant)).unwrap();
    assert_eq!(managers.buff.buff_id_amount(11, 31140111), 12);
    assert_eq!(managers.buff.buff_id_amount(11, 31140112), 9);
    assert_eq!(managers.buff.buff_id_amount(11, 31140143), 2);
}

#[test]
fn replace_buff2_counts_upgraded_source_buffs_sharing_base_type_id() {
    crate::test_support::init_config();
    for (sources, replacement, held_a, held_b) in [
        ("31140111,31140112", 31140143, 31140113, 31140114),
        ("311401111,311401121", 311401431, 311401131, 311401141),
    ] {
        let behavior = ParsedBehavior::from_spec(
            crate::engine::skill::behavior::classify::BehaviorSpec::new(60176, "ReplaceBuff2"),
            vec![replacement, 10, 2],
            vec![
                sources.into(),
                replacement.to_string(),
                "10".into(),
                "2".into(),
            ],
        );
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    buffs: vec![
                        BuffInfo {
                            uid: Some(1),
                            buff_id: Some(held_a),
                            layer: Some(12),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(2),
                            buff_id: Some(held_b),
                            layer: Some(9),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        let mut target = crate::engine::skill::target::TargetContext::default();
        let ops = super::super::super::rule_ops(
            BehaviorOpContext {
                source_uid: 11,
                source_team: 1,
                target_uid: 11,
                active_skill_id: 0,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &TargetPool::default(),
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();
        let [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))] = ops.as_slice()
        else {
            panic!("expected one buff grant for {sources}");
        };
        assert_eq!((grant.buff_id, grant.amount), (replacement, Some(2)));
        managers.execute_buff(BuffCommand::Grant(*grant)).unwrap();
        assert_eq!(managers.buff.buff_id_amount(11, replacement), 2);
    }
}

#[test]
fn replace_buff_uses_the_configured_counter_threshold_and_manager_transaction() {
    crate::test_support::init_config();
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(50032, "ReplaceBuff"),
        vec![30810108, 10, 30810101, 30810114],
        vec![
            "30810108".into(),
            "10".into(),
            "30810101".into(),
            "30810114".into(),
        ],
    );
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(11),
                current_hp: Some(100),
                buffs: vec![
                    BuffInfo {
                        uid: Some(1),
                        buff_id: Some(30810108),
                        layer: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(2),
                        buff_id: Some(30810101),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 11,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &TargetPool::default(),
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(command @ BuffCommand::Replace(_)))] = ops.as_slice()
    else {
        panic!("expected one buff replacement");
    };

    managers.execute_buff(command.clone()).unwrap();
    assert_eq!(managers.buff.buff_id_amount(11, 30810101), 0);
    assert_eq!(managers.buff.buff_id_amount(11, 30810108), 10);
    assert_eq!(managers.buff.buff_id_amount(11, 30810114), 1);

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 11,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &TargetPool::default(),
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    let [RuleOp::Command(BattleCommand::Buff(BuffCommand::ReserveChildUids(reservation)))] =
        ops.as_slice()
    else {
        panic!("expected one child UID reservation when threshold is met without source buff");
    };
    assert_eq!((reservation.target_uid, reservation.count), (11, 1));
    let reserved = managers
        .execute_buff(BuffCommand::ReserveChildUids(*reservation))
        .unwrap();
    assert!(reserved.change.added.is_none());
    assert!(reserved.change.removed.is_empty());

    let below_threshold = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(50032, "ReplaceBuff"),
        vec![30810108, 11, 30810101, 30810114],
        vec![
            "30810108".into(),
            "11".into(),
            "30810101".into(),
            "30810114".into(),
        ],
    );
    let below_ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 11,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &TargetPool::default(),
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &below_threshold,
    )
    .unwrap();
    assert!(below_ops.is_empty());
}

#[test]
fn replacement_grant_applies_its_configured_type_exclusions() {
    crate::test_support::init_config();
    let prelude_to_interlude =
        ParsedBehavior::new(50032, "ReplaceBuff", vec![30810108, 15, 30810305, 30810312]);
    let behavior =
        ParsedBehavior::new(50032, "ReplaceBuff", vec![30810108, 40, 30810312, 30810321]);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(11),
                current_hp: Some(100),
                buffs: vec![
                    BuffInfo {
                        uid: Some(100),
                        buff_id: Some(30810108),
                        layer: Some(40),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(101),
                        buff_id: Some(30810312),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(110),
                        buff_id: Some(201),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    // Standalone 30810321 replacement does not reserve extra UIDs for excluded Heat (30810108).
    let mut standalone = managers.clone();
    let standalone_ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 11,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &standalone,
            pool: &TargetPool::default(),
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(standalone_cmd @ BuffCommand::Replace(_)))] =
        standalone_ops.as_slice()
    else {
        panic!("expected one buff replacement");
    };
    let standalone_changes = standalone.execute_buff(standalone_cmd.clone()).unwrap();
    assert_eq!(
        standalone_changes.change.added.unwrap().buff.uid,
        Some(1001)
    );

    // When Seven Veils (30810311) runs first at Heat=40 while Prelude is absent, it reserves 1001
    // and Seven Veils III (30810321) then allocates 1002 for Finale while excluding Heat.
    let prelude_ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 11,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &TargetPool::default(),
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &prelude_to_interlude,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(prelude_cmd @ BuffCommand::ReserveChildUids(_)))] =
        prelude_ops.as_slice()
    else {
        panic!("expected child UID reservation from threshold-met ReplaceBuff without source");
    };
    managers.execute_buff(prelude_cmd.clone()).unwrap();

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 11,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &TargetPool::default(),
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(command @ BuffCommand::Replace(_)))] = ops.as_slice()
    else {
        panic!("expected one buff replacement");
    };

    let changes = managers.execute_buff(command.clone()).unwrap();

    assert_eq!(
        changes
            .change
            .removed
            .iter()
            .filter_map(|removed| removed.buff.buff_id)
            .collect::<Vec<_>>(),
        vec![30810312, 30810108]
    );
    assert_eq!(
        changes.change.added.as_ref().map(|added| &added.buff),
        managers
            .buff
            .active_for(11)
            .find(|buff| buff.buff_id == Some(30810321))
    );
    assert_eq!(changes.change.added.unwrap().buff.uid, Some(1002));
}

#[test]
fn remove_buff_to_add_buff_replaces_only_an_existing_configured_source() {
    use crate::engine::event::payload::{BattleEvent, BuffExpiry};

    crate::test_support::init_config();
    let behavior = ParsedBehavior::new(60029, "RemoveBuffToAddBuff", vec![30870311, 30870321]);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(30870311),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 30870331,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &TargetPool::default(),
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(command @ BuffCommand::ReplaceAndResetDuration(_)))] =
        ops.as_slice()
    else {
        panic!("expected one buff replacement");
    };

    let changes = managers.execute_buff(command.clone()).unwrap();
    let granted = &changes.change.added.as_ref().unwrap().buff;
    let granted_uid = granted.uid.unwrap();
    assert_ne!(granted_uid, 1);
    assert_eq!(changes.change.removed[0].buff.duration, Some(0));
    assert_eq!(granted.duration, Some(2));
    assert!(matches!(
        changes.events().as_slice(),
        [BattleEvent::BuffRemoved(removed), BattleEvent::BuffAdded(added)]
            if removed.buff_uid == 1 && removed.target_uid == 11
                && removed.expiry == BuffExpiry::None
                && added.buff_uid == granted_uid && added.source_uid == 10 && added.target_uid == 11
    ));
    assert!(!managers.buff.has_buff_id(11, 30870311));
    assert!(managers.buff.has_buff_id(11, 30870321));
}
