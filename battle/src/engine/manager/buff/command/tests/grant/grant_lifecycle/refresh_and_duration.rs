use super::*;

#[test]
fn precision_region_grant_acknowledges_its_held_carrier() {
    use crate::engine::skill::buff_act::registry;

    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 222001,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();

    assert!(manager.has_buff_id_or_type(10, 222001));
    let added = changes.change.added.unwrap();
    assert_eq!(added.buff.buff_id, Some(222001));
    assert_eq!(
        added.markers.len(),
        1,
        "Precision carrier grant must emit its activation"
    );
    let marker = &added.markers[0];
    assert_eq!(marker.target_uid, 10);
    assert_eq!(
        marker.effect_type,
        sonettobuf::effect_type_enum::EffectType::Precisionregion as i32
    );
    assert_eq!(marker.effect_num, 0);
    assert_eq!(marker.buff_act_id, 0);
    assert!(added.buff.act_info.is_empty());

    let valid = registry::resolve_feature(config::try_get(), "831").unwrap();
    assert!(valid.arguments_supported);
    assert_eq!(
        registry::destination_for_feature(config::try_get(), &valid),
        Some(registry::BuffActDestination::StateConsumer)
    );
    let malformed = registry::resolve_feature(config::try_get(), "831#1").unwrap();
    assert!(!malformed.arguments_supported);
    assert!(registry::destination_for_feature(config::try_get(), &malformed).is_none());
    assert!(registry::find(831, "WrongPrecisionRegion").is_none());
}

#[test]
fn passive_attribute_copies_preserve_marker_regrant() {
    use crate::engine::entity::attr::AttrId;

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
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
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    let grant = |buff_id| {
        BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };
    let first = manager.execute(&hp, grant(12590011)).unwrap().change;
    let second = manager.execute(&hp, grant(12590011)).unwrap().change;
    assert!(second.removed.is_empty());
    assert_ne!(
        first.added.unwrap().buff.uid,
        second.added.unwrap().buff.uid
    );
    assert_eq!(manager.attribute_delta(10, AttrId::UltimateMight), 120);

    let first = manager.execute(&hp, grant(23392)).unwrap().change;
    let second = manager.execute(&hp, grant(23392)).unwrap().change;
    assert!(second.removed.is_empty());
    assert_ne!(
        first.added.unwrap().buff.uid,
        second.added.unwrap().buff.uid
    );
    assert_eq!(manager.attribute_delta(10, AttrId::DmgTakenReduction), -100);

    let first = manager.execute(&hp, grant(70020)).unwrap().change;
    let second = manager.execute(&hp, grant(70020)).unwrap().change;
    assert!(second.removed.is_empty());
    assert_ne!(
        first.added.unwrap().buff.uid,
        second.added.unwrap().buff.uid
    );
    assert_eq!(manager.attribute_delta(10, AttrId::UltimateMight), -80);

    let first = manager.execute(&hp, grant(70021)).unwrap().change;
    let second = manager.execute(&hp, grant(70021)).unwrap().change;
    assert_eq!(
        second
            .removed
            .iter()
            .filter_map(|change| change.buff.uid)
            .collect::<Vec<_>>(),
        vec![first.added.unwrap().buff.uid.unwrap()]
    );
    assert_eq!(
        manager
            .active_for(10)
            .filter(|buff| buff.buff_id == Some(70021))
            .count(),
        1
    );

    let first = manager.execute(&hp, grant(109330262)).unwrap().change;
    let second = manager.execute(&hp, grant(109330262)).unwrap().change;
    assert!(second.added.is_none());
    assert!(second.removed.is_empty());
    assert_eq!(
        manager
            .active_for(10)
            .find(|buff| buff.buff_id == Some(109330262))
            .unwrap()
            .uid,
        first.added.unwrap().buff.uid
    );
}

#[test]
fn external_refresh_keeps_the_current_applier() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    buff_id: Some(103374114),
                    uid: Some(1109),
                    from_uid: Some(10),
                    duration: Some(2),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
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
                source_uid: -2,
                target_uid: 10,
                buff_id: 103374114,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();

    assert!(matches!(
        changes.events().as_slice(),
        [BattleEvent::BuffChanged(change)] if change.source_uid == -2
    ));
}

#[test]
fn provoke_regrant_replaces_the_held_copy_and_reserves_one_uid() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    buff_id: Some(229103),
                    uid: Some(1106),
                    from_uid: Some(20),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let command = BuffCommand::Grant(BuffGrant {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "AddBuff"),
        },
        source_uid: 10,
        target_uid: -1,
        buff_id: 229103,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    });
    let plan = manager.plan(&hp, command.clone()).unwrap();
    assert_eq!(grant_plan(&plan).post_add_uids.len(), 1);

    let changes = manager.execute(&hp, command).unwrap();

    assert_eq!(changes.change.removed.len(), 1);
    assert_eq!(changes.change.removed[0].buff.uid, Some(1106));
    assert!(manager.snapshot(-1, 1106).is_none());
    assert_eq!(
        manager
            .active_for(-1)
            .filter(|buff| buff.buff_id == Some(229103))
            .count(),
        1
    );
}

#[test]
fn replacement_removal_clears_the_stale_duration() {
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
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31450131),
                    from_uid: Some(10),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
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
                target_uid: -1,
                buff_id: 31450131,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();

    assert_eq!(changes.change.removed.len(), 1);
    assert_eq!(changes.change.removed[0].buff.uid, Some(20));
    assert_eq!(changes.change.removed[0].buff.duration, Some(0));
    assert_eq!(
        changes.change.added.as_ref().unwrap().buff.duration,
        Some(3)
    );
}

#[test]
fn counted_channel_starts_from_its_configured_private_count() {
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
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let added = manager
        .execute(
            &hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 31000441,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap()
        .change
        .added
        .unwrap();

    assert_eq!(added.buff.ex_info, Some(7));

    let unsupported = manager
        .execute(
            &hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 900045412,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap()
        .change
        .added
        .unwrap();

    assert_eq!(unsupported.buff.ex_info, Some(0));
}

#[test]
fn configured_round_bonus_extends_matching_buff_at_grant_time() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    buff_id: Some(72006),
                    uid: Some(1),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let added = manager
        .execute(
            &hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 30630112,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap()
        .change
        .added
        .unwrap();

    assert_eq!(added.buff.duration, Some(3));
}

#[test]
fn configured_type_round_bonus_extends_matching_buff_at_grant_time() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        buff_id: Some(21241),
                        uid: Some(1),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let added = manager
        .execute(
            &hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 20,
                buff_id: 300704,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap()
        .change
        .added
        .unwrap();

    assert_eq!(added.buff.duration, Some(3));
}

#[test]
fn configured_type_round_bonus_scales_with_source_buff_count() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: [1, 2]
                        .map(|uid| BuffInfo {
                            buff_id: Some(11410011),
                            uid: Some(uid),
                            from_uid: Some(10),
                            count: Some(2),
                            ..Default::default()
                        })
                        .to_vec(),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let added = manager
        .execute(
            &hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 20,
                buff_id: 300704,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap()
        .change
        .added
        .unwrap();

    assert_eq!(added.buff.duration, Some(4));
}

#[test]
fn work_as_one_grant_acknowledges_its_installed_follow_up() {
    crate::test_support::init_config();
    let changes = BuffManager::default()
        .execute(
            &HpManager::default(),
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 31370193,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();

    let added = changes.change.added.unwrap();
    assert_eq!(added.buff.buff_id, Some(31370193));
    assert_eq!(added.markers.len(), 1);
    let marker = &added.markers[0];
    assert_eq!(marker.target_uid, 10);
    assert_eq!(
        marker.effect_type,
        sonettobuf::effect_type_enum::EffectType::None as i32
    );
    assert_eq!(marker.effect_num, 0);
    assert_eq!(marker.buff_act_id, 0);
}
