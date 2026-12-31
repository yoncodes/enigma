use super::*;

#[test]
fn attack_spends_bullets_until_the_final_charge_is_protected() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![
                    BuffInfo {
                        buff_id: Some(30920156),
                        uid: Some(2),
                        count: Some(2),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(31020117),
                        uid: Some(3),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let hp = HpManager::default();
    let consume = BuffCommand::ConsumeAttackCharge(BuffConsume {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(503, "AddToTarget"),
        },
        target_uid: 10,
        selector: BuffSelector::Uid(2),
        amount: 1,
        depleted: DepletedBuff::Remove,
    });

    manager.execute(&hp, consume.clone()).unwrap();
    assert_eq!(manager.snapshot(10, 2).unwrap().count, Some(1));
    let protected = manager.execute(&hp, consume.clone()).unwrap();
    assert!(protected.events().is_empty());
    assert_eq!(manager.snapshot(10, 2).unwrap().count, Some(1));

    manager.delete(10, 3);
    manager.execute(&hp, consume).unwrap();
    assert!(manager.snapshot(10, 2).is_none());
}

#[test]
fn id_or_type_consume_plans_update_then_depletion_removal() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    buff_id: Some(30631),
                    uid: Some(2),
                    count: Some(3),
                    layer: Some(0),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let origin = CommandOrigin {
        domain: RuleDomain::Condition,
        key: DefinitionKey::new(19004, "HasBuffId"),
    };
    let consume = |amount, depleted| {
        BuffCommand::Consume(BuffConsume {
            origin,
            target_uid: 10,
            selector: BuffSelector::IdOrType(8178),
            amount,
            depleted,
        })
    };

    let kept = manager
        .execute(&HpManager::default(), consume(1, DepletedBuff::Keep))
        .unwrap();
    assert_eq!(kept.change.refreshed[0].after.count, Some(2));
    assert!(matches!(
        kept.events().as_slice(),
        [BattleEvent::BuffChanged(event)]
            if event.buff_id == 30631
                && event.before_amount == 3
                && event.after_amount == 2
    ));

    let removed = manager
        .execute(&HpManager::default(), consume(2, DepletedBuff::Remove))
        .unwrap();
    assert_eq!(removed.change.removed.len(), 1);
    assert_eq!(removed.change.removed[0].before_amount, 2);
    assert_eq!(removed.change.removed[0].buff.count, Some(0));
    assert!(matches!(
        removed.events().as_slice(),
        [BattleEvent::BuffRemoved(event)]
            if event.buff_uid == 2
                && event.buff_id == 30631
                && event.before_amount == 2
                && event.after_amount == 0
    ));
    assert!(!manager.has_buff_id(10, 30631));
}

#[test]
fn zero_cost_consume_keeps_and_snapshots_the_current_amount() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    buff_id: Some(31280113),
                    uid: Some(2),
                    layer: Some(110),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::Consume(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(1031, "ConsumeBuffAddBuffContinueChannel"),
                },
                target_uid: 10,
                selector: BuffSelector::IdOrType(31280113),
                amount: 0,
                depleted: DepletedBuff::Remove,
            }),
        )
        .unwrap();

    assert_eq!(changes.change.refreshed[0].before.layer, Some(110));
    assert_eq!(changes.change.refreshed[0].after.layer, Some(110));
    assert!(manager.has_buff_id(10, 31280113));
}

#[test]
fn layered_consume_publishes_only_the_resulting_amount() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    buff_id: Some(31260141),
                    uid: Some(20),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::Consume(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(1024, "MonitorContinueChannel"),
                },
                target_uid: 10,
                selector: BuffSelector::Uid(20),
                amount: 1,
                depleted: DepletedBuff::Remove,
            }),
        )
        .unwrap();

    assert_eq!(changes.change.refreshed[0].before.layer, Some(2));
    assert_eq!(changes.change.refreshed[0].after.layer, Some(1));
    assert!(!changes.refresh_wire[0].echo_before);
}

#[test]
fn depleted_stacked_consume_keeps_the_last_visible_layer_in_the_delete_snapshot() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    buff_id: Some(31250191),
                    uid: Some(20),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::Consume(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(50014, "ConsumeBuffByTypeId"),
                },
                target_uid: 10,
                selector: BuffSelector::IdOrType(31250191),
                amount: 1,
                depleted: DepletedBuff::Remove,
            }),
        )
        .unwrap();

    assert!(manager.snapshot(10, 20).is_none());
    assert_eq!(changes.change.removed[0].before_amount, 1);
    assert_eq!(changes.change.removed[0].buff.layer, Some(1));
    assert!(matches!(
        changes.events().as_slice(),
        [BattleEvent::BuffRemoved(event)]
            if event.before_amount == 1 && event.after_amount == 0
    ));
}

#[test]
fn depleted_capped_stack_keeps_only_the_last_single_layer_in_the_removal() {
    crate::test_support::init_config();
    for (before_layer, removed_layer) in [(1, 1), (7, 0)] {
        let mut manager = BuffManager::default();
        manager.seed(&Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    buffs: vec![BuffInfo {
                        buff_id: Some(116330001),
                        uid: Some(20),
                        layer: Some(before_layer),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        });

        let changes = manager
            .execute(
                &HpManager::default(),
                BuffCommand::Consume(BuffConsume {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(50014, "ConsumeBuffByTypeId"),
                    },
                    target_uid: 10,
                    selector: BuffSelector::IdOrType(116330001),
                    amount: 10,
                    depleted: DepletedBuff::Remove,
                }),
            )
            .unwrap();

        assert!(manager.snapshot(10, 20).is_none());
        assert_eq!(changes.change.removed[0].before_amount, before_layer);
        assert_eq!(changes.change.removed[0].buff.layer, Some(removed_layer));
        assert!(matches!(
            changes.events().as_slice(),
            [BattleEvent::BuffRemoved(event)]
                if event.before_amount == before_layer && event.after_amount == 0
        ));
    }
}

#[test]
fn depleted_uncapped_stack_keeps_last_layer_in_removal() {
    crate::test_support::init_config();
    for (before_layer, removed_layer) in [(1, 1), (2, 0)] {
        let mut manager = BuffManager::default();
        manager.seed(&Fight {
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-4),
                    buffs: vec![BuffInfo {
                        buff_id: Some(109390001),
                        uid: Some(1155),
                        layer: Some(before_layer),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        });

        let changes = manager
            .execute(
                &HpManager::default(),
                BuffCommand::Consume(BuffConsume {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(50014, "ConsumeBuffByTypeId"),
                    },
                    target_uid: -4,
                    selector: BuffSelector::IdOrType(109390001),
                    amount: 99,
                    depleted: DepletedBuff::Remove,
                }),
            )
            .unwrap();

        assert!(manager.snapshot(-4, 1155).is_none());
        assert_eq!(changes.change.removed[0].before_amount, before_layer);
        assert_eq!(changes.change.removed[0].buff.layer, Some(removed_layer));
        assert!(matches!(
            changes.events().as_slice(),
            [BattleEvent::BuffRemoved(event)]
                if event.before_amount == before_layer && event.after_amount == 0
        ));
    }
}

#[test]
fn explicit_zero_layer_removal_clears_a_depleted_stack_snapshot() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    buff_id: Some(31270101),
                    uid: Some(20),
                    layer: Some(3),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::Consume(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60260, "ConsumeBuffLayerAndOtherAddBuff"),
                },
                target_uid: 10,
                selector: BuffSelector::IdOrType(31270101),
                amount: 3,
                depleted: DepletedBuff::RemoveWithZeroLayer,
            }),
        )
        .unwrap();

    assert!(manager.snapshot(10, 20).is_none());
    assert_eq!(changes.change.removed[0].buff.layer, Some(0));
}

#[test]
fn timed_independent_stack_depletion_clears_layer_in_delete_snapshot() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    buff_id: Some(31550004),
                    uid: Some(20),
                    layer: Some(6),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::Consume(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(50014, "ConsumeBuffByTypeId"),
                },
                target_uid: 10,
                selector: BuffSelector::IdOrType(31550004),
                amount: 6,
                depleted: DepletedBuff::Remove,
            }),
        )
        .unwrap();

    assert!(manager.snapshot(10, 20).is_none());
    assert_eq!(changes.change.removed[0].buff.layer, Some(0));

    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    buff_id: Some(31460002),
                    uid: Some(21),
                    duration: Some(2),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let timed = manager
        .execute(
            &HpManager::default(),
            BuffCommand::Consume(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(50014, "ConsumeBuffByTypeId"),
                },
                target_uid: 10,
                selector: BuffSelector::IdOrType(31460002),
                amount: 2,
                depleted: DepletedBuff::Remove,
            }),
        )
        .unwrap();

    assert!(manager.snapshot(10, 21).is_none());
    assert_eq!(timed.change.removed[0].buff.layer, Some(2));
}

#[test]
fn depleted_layer_consume_reports_zero_in_the_delete_snapshot() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    buff_id: Some(31260141),
                    uid: Some(20),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::Consume(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(1024, "MonitorContinueChannel"),
                },
                target_uid: 10,
                selector: BuffSelector::Uid(20),
                amount: 1,
                depleted: DepletedBuff::Remove,
            }),
        )
        .unwrap();

    assert!(manager.snapshot(10, 20).is_none());
    assert_eq!(changes.change.removed[0].before_amount, 1);
    assert_eq!(changes.change.removed[0].buff.layer, Some(0));
}

#[test]
fn depleted_dispellable_stack_clears_multi_layer_snapshot() {
    crate::test_support::init_config();
    for (before_layer, removed_layer) in [(1, 1), (5, 0)] {
        let mut manager = BuffManager::default();
        manager.seed(&Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    buffs: vec![BuffInfo {
                        buff_id: Some(30530102),
                        uid: Some(20),
                        layer: Some(before_layer),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        });

        let changes = manager
            .execute(
                &HpManager::default(),
                BuffCommand::Consume(BuffConsume {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(50014, "ConsumeBuffByTypeId"),
                    },
                    target_uid: 10,
                    selector: BuffSelector::IdOrType(30530102),
                    amount: 5,
                    depleted: DepletedBuff::Remove,
                }),
            )
            .unwrap();

        assert!(manager.snapshot(10, 20).is_none());
        assert_eq!(changes.change.removed[0].before_amount, before_layer);
        assert_eq!(changes.change.removed[0].buff.layer, Some(removed_layer));
        assert!(matches!(
            changes.events().as_slice(),
            [BattleEvent::BuffRemoved(event)]
                if event.before_amount == before_layer && event.after_amount == 0
        ));
    }
}
