use super::*;

fn grant(target_uid: i64, buff_id: i32) -> BuffCommand {
    BuffCommand::Grant(BuffGrant {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "AddBuff"),
        },
        source_uid: target_uid,
        target_uid,
        buff_id,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    })
}

#[test]
fn attacker_side_buffs_can_be_granted_and_removed() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight::default());
    let hp = HpManager::default();
    let side_uid = crate::engine::fight::rules::ATTACKER_SIDE_UID;

    manager.execute(&hp, grant(side_uid, 109320001)).unwrap();
    assert!(manager.has_active_buff_id(side_uid, 109320001));

    let changes = manager
        .execute(
            &hp,
            BuffCommand::Remove(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60010, "DisperseForce2"),
                },
                target_uid: side_uid,
                selector: BuffRemoveSelector::ExactId(109320001),
            }),
        )
        .unwrap();

    assert!(!manager.has_active_buff_id(side_uid, 109320001));
    assert!(matches!(
        changes.events().as_slice(),
        [BattleEvent::BuffRemoved(change)] if !change.expiry.expired()
    ));
}

#[test]
fn attacker_side_meter_can_be_consumed_by_its_type() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight::default());
    let hp = HpManager::default();
    let side_uid = crate::engine::fight::rules::ATTACKER_SIDE_UID;
    for _ in 0..5 {
        manager.execute(&hp, grant(side_uid, 103370081)).unwrap();
    }
    assert_eq!(manager.buff_type_amount(side_uid, 103370081), 5);

    let changes = manager
        .execute(
            &hp,
            BuffCommand::Consume(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(50014, "ConsumeBuffByTypeId"),
                },
                target_uid: side_uid,
                selector: BuffSelector::IdOrType(103370081),
                amount: 99,
                depleted: DepletedBuff::Remove,
            }),
        )
        .unwrap();

    assert_eq!(manager.buff_type_amount(side_uid, 103370081), 0);
    assert_eq!(changes.change.removed.len(), 1);
}

#[test]
fn forced_expiry_publishes_an_expired_removal_with_its_behavior_identity() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight::default());
    let side_uid = crate::engine::fight::rules::ATTACKER_SIDE_UID;

    manager
        .execute(&HpManager::default(), grant(side_uid, 109320001))
        .unwrap();
    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::ForceExpire(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60010, "DisperseForce2"),
                },
                target_uid: side_uid,
                selector: BuffRemoveSelector::ExactId(109320001),
            }),
        )
        .unwrap();

    assert_eq!(changes.change.removed[0].config_effect, 60010);
    assert!(matches!(
        changes.events().as_slice(),
        [BattleEvent::BuffRemoved(change)]
            if change.buff_id == 109320001 && change.expiry.expired()
    ));
}

#[test]
fn ending_a_channel_clears_its_remaining_duration() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31050131),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::EndChannel(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "PaperCircleChannelEnd"),
                },
                target_uid: 10,
                selector: BuffRemoveSelector::Uid(20),
            }),
        )
        .unwrap();

    assert_eq!(changes.change.removed[0].buff.duration, Some(0));
    assert!(manager.snapshot(10, 20).is_none());
}

#[test]
fn remove_id_or_type_resolves_a_configured_type_id() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(2),
                    buff_id: Some(30482),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::Remove(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60010, "DisperseForce2"),
                },
                target_uid: 10,
                selector: BuffRemoveSelector::IdOrType(8112),
            }),
        )
        .unwrap();

    assert_eq!(changes.change.removed[0].buff.buff_id, Some(30482));
    assert!(manager.snapshot(10, 2).is_none());
}

#[test]
fn removal_snapshot_policy_owns_effect_count_clearing() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(119381171),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let remove = |manager: &mut BuffManager, command: fn(BuffRemove) -> BuffCommand| {
        manager.seed(&fight);
        manager
            .execute(
                &HpManager::default(),
                command(BuffRemove {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60010, "DisperseForce2"),
                    },
                    target_uid: -1,
                    selector: BuffRemoveSelector::Uid(20),
                }),
            )
            .unwrap()
            .change
            .removed
            .remove(0)
            .buff
            .count
    };
    let mut manager = BuffManager::default();

    assert_eq!(remove(&mut manager, BuffCommand::Remove), Some(1));
    assert_eq!(remove(&mut manager, BuffCommand::ExpireAction), Some(0));
}

#[test]
fn convert_consumes_one_exact_source_buff_before_granting_output() {
    crate::test_support::init_config();
    let entity = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(
                    10,
                    vec![BuffInfo {
                        uid: Some(1_000_001),
                        buff_id: Some(31020111),
                        count: Some(1),
                        ..Default::default()
                    }],
                ),
                entity(20, Vec::new()),
                entity(30, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60085, "DistributeBuff"),
    };
    let command = |target_uid| {
        BuffCommand::Convert(BuffConvert {
            origin,
            source_uid: 10,
            target_uid,
            source_buff_id: 31020111,
            output_buff_id: 31020118,
        })
    };

    let first = manager.execute(&hp, command(20)).unwrap();
    assert_eq!(first.change.removed.len(), 1);
    assert_eq!(
        first.change.added.as_ref().map(|added| added.target_uid),
        Some(20)
    );
    let exhausted = manager.execute(&hp, command(30)).unwrap();
    assert!(exhausted.change.removed.is_empty());
    assert!(exhausted.change.refreshed.is_empty());
    assert!(exhausted.change.added.is_none());
}

#[test]
fn duration_advance_uses_its_exact_effect_time_command() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(-10),
                    buff_id: Some(530000414),
                    duration: Some(2),
                    from_uid: Some(-1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    let advance = BuffDurationAdvance::new(
        crate::engine::skill::buff_act::effect_time::ROUND_END_ENTITY_SETTLEMENT,
        vec![-1],
        None,
    )
    .unwrap();

    let changes = manager
        .execute(&HpManager::default(), BuffCommand::AdvanceDuration(advance))
        .unwrap();

    assert_eq!(changes.origin.domain, RuleDomain::EffectTime);
    assert_eq!(changes.change.refreshed[0].after.duration, Some(1));
}

#[test]
fn duration_advance_does_not_echo_a_layered_buffs_previous_snapshot() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31200142),
                    duration: Some(3),
                    layer: Some(2),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    let advance = BuffDurationAdvance::new(
        crate::engine::skill::buff_act::effect_time::ROUND_START_DURATION,
        vec![10],
        None,
    )
    .unwrap();

    let changes = manager
        .execute(&HpManager::default(), BuffCommand::AdvanceDuration(advance))
        .unwrap();

    assert_eq!(changes.change.refreshed[0].before.duration, Some(3));
    assert_eq!(changes.change.refreshed[0].after.duration, Some(2));
    assert!(!changes.refresh_wire[0].echo_before);
}

#[test]
fn duration_expiry_preserves_the_typed_buffs_previous_count() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30810116),
                    duration: Some(1),
                    count: Some(1),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::AdvanceDuration(
                BuffDurationAdvance::new(
                    crate::engine::skill::buff_act::effect_time::ROUND_START_CARD_STAGES[0],
                    vec![10],
                    None,
                )
                .unwrap(),
            ),
        )
        .unwrap();

    assert_eq!(changes.change.removed[0].buff.duration, Some(0));
    assert_eq!(changes.change.removed[0].buff.count, Some(1));
}

#[test]
fn duration_advance_preserves_owner_order_across_refresh_and_expiry() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(101),
                        buff_id: Some(530000112),
                        duration: Some(2),
                        from_uid: Some(-1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(99),
                        buff_id: Some(530000412),
                        duration: Some(1),
                        from_uid: Some(-1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    let advance = BuffDurationAdvance::new(
        crate::engine::skill::buff_act::effect_time::ROUND_END_ENTITY_SETTLEMENT,
        vec![10, 20],
        None,
    )
    .unwrap();

    let changes = manager
        .execute(&HpManager::default(), BuffCommand::AdvanceDuration(advance))
        .unwrap();

    assert!(matches!(
        changes.lifecycle_transitions.as_slice(),
        [
            BuffLifecycleTransition::Refreshed(refresh),
            BuffLifecycleTransition::Removed(removed),
        ] if refresh.target_uid == 10 && removed.target_uid == 20
    ));
}

#[test]
fn replacement_uses_the_exact_configured_output_without_inferring_a_family_variant() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1387),
                    buff_id: Some(30810305),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    let hp = HpManager::default();
    let origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(1, "ReplaceBuff"),
    };

    let plan = manager
        .plan(
            &hp,
            BuffCommand::Replace(BuffReplace {
                origin,
                source_uid: 10,
                target_uid: 10,
                sources: vec![BuffSelector::IdOrType(30810101)],
                replacement_id_or_type: 30810102,
            }),
        )
        .unwrap();
    assert!(manager.has_buff_id(10, 30810305));

    let changes = manager.commit(&hp, plan);
    assert_eq!(changes.origin, origin);
    assert_eq!(changes.change.removed[0].buff.buff_id, Some(30810305));
    let added = changes.change.added.unwrap().buff;
    assert_eq!(added.buff_id, Some(30810102));
    assert_eq!(added.uid, Some(1388));
    assert_eq!(added.layer, Some(0));
    assert!(!manager.has_buff_id(10, 30810305));
}

#[test]
fn stack_transition_is_part_of_the_grant_plan() {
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
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    let changes = manager
        .execute(
            &hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 5100,
                amount: Some(4),
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();

    assert!(!manager.has_buff_id(10, 5100));
    assert!(manager.has_buff_id(10, 5101));
    assert_eq!(changes.change.added.unwrap().buff.buff_id, Some(5101));
    assert!(
        changes
            .change
            .refreshed
            .iter()
            .all(|refresh| refresh.after.buff_id != Some(5100))
    );
}

#[test]
fn stack_transition_replaces_the_state_before_the_triggering_stack() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1_145),
                    buff_id: Some(2295013),
                    from_uid: Some(10),
                    layer: Some(7),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let changes = manager
        .execute(&HpManager::default(), grant(10, 2295013))
        .unwrap();

    assert_eq!(changes.change.removed[0].buff.layer, Some(7));
    let replacement = changes.change.added.unwrap().buff;
    assert_eq!(replacement.buff_id, Some(2295023));
    assert_eq!(replacement.layer, Some(0));
}

#[test]
fn stack_transition_applies_replacement_exclusions_after_source_removal() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![
                    BuffInfo {
                        uid: Some(1_050),
                        buff_id: Some(23511),
                        from_uid: Some(10),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(1_085),
                        buff_id: Some(23512),
                        from_uid: Some(10),
                        layer: Some(2),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let changes = manager
        .execute(&HpManager::default(), grant(10, 23512))
        .unwrap();

    let removed_ids: Vec<_> = changes
        .change
        .removed
        .iter()
        .map(|entry| entry.buff.buff_id)
        .collect();
    assert_eq!(removed_ids, vec![Some(23512), Some(23511)]);
    assert_eq!(
        changes
            .change
            .added
            .as_ref()
            .and_then(|entry| entry.buff.buff_id),
        Some(23513)
    );
    assert!(!manager.has_buff_id(10, 23511));
    assert!(!manager.has_buff_id(10, 23512));
    assert!(manager.has_buff_id(10, 23513));
}

#[test]
fn single_instance_transition_counts_reapplications_per_target() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(20)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    manager.execute(&hp, grant(10, 303941)).unwrap();
    manager.execute(&hp, grant(20, 303941)).unwrap();
    let source = manager
        .active_for(10)
        .find(|buff| buff.buff_id == Some(303941))
        .unwrap();
    assert_eq!(source.count, Some(0));
    assert_eq!(source.layer, Some(0));

    let changes = manager.execute(&hp, grant(10, 303941)).unwrap();

    assert!(!manager.has_buff_id(10, 303941));
    assert!(manager.has_buff_id(10, 30395));
    assert!(manager.has_buff_id(20, 303941));
    assert!(!manager.has_buff_id(20, 30395));
    assert_eq!(
        changes
            .change
            .removed
            .iter()
            .filter_map(|removed| removed.buff.buff_id)
            .collect::<Vec<_>>(),
        vec![303941]
    );
    assert_eq!(changes.change.added.unwrap().buff.buff_id, Some(30395));
}

#[test]
fn seeded_single_instance_transition_starts_with_one_application() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1_000_001),
                    buff_id: Some(303941),
                    from_uid: Some(10),
                    count: Some(0),
                    layer: Some(0),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    manager
        .execute(&HpManager::default(), grant(10, 303941))
        .unwrap();

    assert!(!manager.has_buff_id(10, 303941));
    assert!(manager.has_buff_id(10, 30395));
}

#[test]
fn single_instance_transition_progress_survives_entity_registration() {
    crate::test_support::init_config();
    let entity = FightEntityInfo {
        uid: Some(10),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity.clone()],
            ..Default::default()
        }),
        ..Default::default()
    };
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    manager.execute(&hp, grant(10, 23572)).unwrap();
    manager.execute(&hp, grant(10, 23572)).unwrap();
    assert!(manager.has_buff_id(10, 23572));

    let mut registered = entity;
    registered.buffs = manager
        .active_for(10)
        .filter(|buff| buff.buff_id == Some(23572))
        .cloned()
        .collect();
    manager.register_entity(&registered, 1);
    manager.execute(&hp, grant(10, 23572)).unwrap();

    assert!(!manager.has_buff_id(10, 23572));
    assert!(manager.has_buff_id(10, 23571));
}

#[test]
fn rejected_single_instance_grant_does_not_advance_transition_progress() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![
                    BuffInfo {
                        uid: Some(1_000_001),
                        buff_id: Some(4081),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(1_000_002),
                        buff_id: Some(32820101),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let changes = manager
        .execute(&HpManager::default(), grant(10, 4081))
        .unwrap();

    assert!(changes.change.rejected.is_some());
    assert_eq!(manager.transition_progress.get(&(10, 4081)), Some(&1));
}

#[test]
fn removing_single_instance_source_resets_transition_progress() {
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
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    manager.execute(&hp, grant(10, 303941)).unwrap();
    manager
        .execute(
            &hp,
            BuffCommand::Remove(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60010, "DisperseForce2"),
                },
                target_uid: 10,
                selector: BuffRemoveSelector::ExactId(303941),
            }),
        )
        .unwrap();

    manager.execute(&hp, grant(10, 303941)).unwrap();

    assert!(manager.has_buff_id(10, 303941));
    assert!(!manager.has_buff_id(10, 30395));
}
