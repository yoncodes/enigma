use super::*;

#[test]
fn stateful_grant_markers_use_the_committed_buff_params() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();

    let changes = manager
        .execute(
            &HpManager::default(),
            BuffCommand::GrantStateful(BuffGrantChild {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 31080143,
                amount: None,
                params: Some("882#10".to_owned()),
                act_info: None,
            }),
        )
        .unwrap();

    let marker = changes
        .change
        .added
        .unwrap()
        .markers
        .into_iter()
        .find(|marker| {
            marker.effect_type == sonettobuf::effect_type_enum::EffectType::Fixattrteamenergy as i32
        })
        .unwrap();
    assert_eq!(marker.effect_num, 10);
}

#[test]
fn timed_fixed_hurt_reserves_the_next_normal_uid_after_its_first_add() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    let hp = HpManager::default();
    manager.seed(&Fight {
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
    });
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let grant = |buff_id| {
        BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };

    let fixed = manager.execute(&hp, grant(2_112_021)).unwrap();
    let following = manager.execute(&hp, grant(5_230_012)).unwrap();

    assert_eq!(fixed.change.added.unwrap().buff.uid, Some(1002));
    assert_eq!(following.change.added.unwrap().buff.uid, Some(1006));

    let mut version_six = BuffManager::default();
    version_six.seed(&Fight {
        version: Some(6),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    version_six.execute(&hp, grant(2_112_021)).unwrap();
    let following = version_six.execute(&hp, grant(5_230_012)).unwrap();
    assert_eq!(following.change.added.unwrap().buff.uid, Some(4));
}

#[test]
fn fixed_hurt_without_duration_ticks_does_not_reserve_a_normal_uid() {
    crate::test_support::init_config();
    let hp = HpManager::default();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let grant = |buff_id| {
        BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: -1,
            target_uid: -1,
            buff_id,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };

    for buff_id in [7_254_036, 512_011_202] {
        let mut manager = BuffManager::default();
        manager.seed(&fight);
        let fixed = manager.execute(&hp, grant(buff_id)).unwrap();
        let following = manager.execute(&hp, grant(5_230_012)).unwrap();

        assert_eq!(fixed.change.added.unwrap().buff.uid, Some(1002));
        assert_eq!(following.change.added.unwrap().buff.uid, Some(1004));
    }
}

#[test]
fn effect_count_consumption_is_internal_state_not_a_stack_change() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                buffs: vec![BuffInfo {
                    buff_id: Some(530000711),
                    uid: Some(20),
                    count: Some(1),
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
            BuffCommand::ConsumeEffectCount(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(503, "AddToTarget"),
                },
                target_uid: -1,
                selector: BuffSelector::Uid(20),
                amount: 1,
                depleted: DepletedBuff::Keep,
            }),
        )
        .unwrap();

    assert_eq!(manager.snapshot(-1, 20).unwrap().count, Some(0));
    assert!(manager.has_buff_id(-1, 530000711));
    assert_eq!(changes.change, BuffReplaceResult::default());
    assert!(changes.events().is_empty());
}

#[test]
fn action_expired_add_to_target_carrier_reserves_child_before_reapply() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let grant = || {
        BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: -1,
            target_uid: -1,
            buff_id: 530000712,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };
    let first = manager
        .execute(&HpManager::default(), grant())
        .unwrap()
        .change
        .added
        .unwrap()
        .buff
        .uid
        .unwrap();
    let expired = manager
        .execute(
            &HpManager::default(),
            BuffCommand::ExpireAction(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(9, "OwnerCastSkillSlot"),
                },
                target_uid: -1,
                selector: BuffRemoveSelector::Uid(first),
            }),
        )
        .unwrap();
    assert_eq!(expired.change.removed[0].buff.count, Some(0));
    assert_eq!(expired.change.removed[0].config_effect, 0);

    let plan = manager
        .plan(&HpManager::default(), grant())
        .expect("reapply plans");
    let plan = grant_plan(&plan);
    assert_eq!(plan.pre_add_uids.len(), 1);
    assert_eq!(plan.uid.unwrap().uid, first + 3);
}

#[test]
fn readded_existing_refresh_add_to_target_bullet_does_not_reserve_extra_uid() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(20021, "AddRandomBullet"),
    };
    let grant = || {
        BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id: 91_130_035,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };
    let first = manager
        .execute(&HpManager::default(), grant())
        .unwrap()
        .change
        .added
        .unwrap()
        .buff
        .uid
        .unwrap();
    manager
        .execute(
            &HpManager::default(),
            BuffCommand::ConsumeAttackCharge(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(827, "Bullet"),
                },
                target_uid: 10,
                selector: BuffSelector::Uid(first),
                amount: 1,
                depleted: DepletedBuff::Remove,
            }),
        )
        .unwrap();

    let plan = manager
        .plan(&HpManager::default(), grant())
        .expect("re-added bullet plans");
    let plan = grant_plan(&plan);
    assert!(plan.pre_add_uids.is_empty());
    assert_eq!(plan.uid.unwrap().uid, first + 2);
}

#[test]
fn action_expiry_preserves_the_removed_stack_layer() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(2130015),
                    from_uid: Some(-1),
                    layer: Some(2),
                    count: Some(0),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let expired = manager
        .execute(
            &HpManager::default(),
            BuffCommand::ExpireAction(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(9, "OwnerCastSkillSlot"),
                },
                target_uid: 10,
                selector: BuffRemoveSelector::Uid(20),
            }),
        )
        .unwrap();

    assert_eq!(expired.change.removed[0].buff.layer, Some(2));
    assert_eq!(expired.change.removed[0].buff.count, Some(0));
}

#[test]
fn emitter_attack_count_carrier_does_not_reserve_extra_normal_uids_before_reapply() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let command = || {
        BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 31080111,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };

    let first = manager
        .execute(&HpManager::default(), command())
        .unwrap()
        .change
        .added
        .unwrap()
        .buff
        .uid;
    manager
        .execute(
            &HpManager::default(),
            BuffCommand::Remove(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(3, "RoundEnd"),
                },
                target_uid: 10,
                selector: BuffRemoveSelector::Uid(first.unwrap()),
            }),
        )
        .unwrap();
    let planned = manager.plan(&HpManager::default(), command()).unwrap();
    let grant = grant_plan(&planned);

    assert_eq!(first, Some(1002));
    assert!(grant.pre_add_uids.is_empty());
    assert_eq!(grant.uid.unwrap().uid, 1004);
}

#[test]
fn timed_bare_include_type_seven_coexists_without_reapply_uid_reservation() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let command = || {
        BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 434025,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };

    let first = manager
        .execute(&HpManager::default(), command())
        .unwrap()
        .change;
    let second = manager
        .execute(&HpManager::default(), command())
        .unwrap()
        .change;

    assert!(second.removed.is_empty());
    assert_eq!(first.added.unwrap().buff.uid, Some(1002));
    assert_eq!(second.added.unwrap().buff.uid, Some(1004));
    assert_eq!(
        manager
            .active_for(10)
            .filter(|buff| buff.buff_id == Some(434025))
            .count(),
        2
    );
}

#[test]
fn unrelated_bare_include_type_seven_does_not_reserve_emitter_uids() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let command = || {
        BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 30480241,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };

    let first = manager
        .execute(&HpManager::default(), command())
        .unwrap()
        .change
        .added
        .unwrap()
        .buff
        .uid
        .unwrap();
    manager
        .execute(
            &HpManager::default(),
            BuffCommand::Remove(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(3, "RoundEnd"),
                },
                target_uid: 10,
                selector: BuffRemoveSelector::Uid(first),
            }),
        )
        .unwrap();
    let planned = manager.plan(&HpManager::default(), command()).unwrap();
    let grant = grant_plan(&planned);

    assert_eq!(first, 1002);
    assert!(grant.pre_add_uids.is_empty());
    assert_eq!(grant.uid.unwrap().uid, 1004);
}
