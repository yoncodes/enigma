use super::*;

#[test]
fn burn_layer_limit_uses_only_the_target_owners_modifier() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(30940162),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);
    let hp = HpManager::default();

    manager.add_replacing_excluded(&hp, 10, 10, 4150001, 100);
    manager.add_replacing_excluded(&hp, 10, 11, 4150001, 100);
    manager.add_replacing_excluded(&hp, 10, -1, 4150001, 100);

    assert_eq!(manager.buff_id_amount(10, 4150001), 45);
    assert_eq!(manager.buff_id_amount(11, 4150001), 30);
    assert_eq!(manager.buff_id_amount(-1, 4150001), 30);
    assert_eq!(manager.grant_overflow(10, 10, 4150001, 1), 1);
    assert_eq!(manager.grant_overflow(10, -1, 4150001, 1), 1);
}

#[test]
fn capped_stack_does_not_create_a_loose_copy() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    manager.add_replacing_excluded(&HpManager::default(), 10, 10, 90071, 20);
    manager.add_replacing_excluded(&HpManager::default(), 10, 10, 90071, 10);
    let capped = manager.add_replacing_excluded(&HpManager::default(), 10, 10, 90071, 2);

    assert!(capped.added.is_none());
    assert!(capped.refreshed.is_empty());
    assert_eq!(manager.active_for(10).count(), 1);
    assert_eq!(manager.buff_id_amount(10, 90071), 30);
    assert_eq!(manager.added_count_for_team(1, &[90071]), 30);
}

#[test]
fn partially_capped_layer_refresh_counts_full_requested_gain() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    manager.add_replacing_excluded(&HpManager::default(), 10, 10, 90071, 25);
    let partial = manager.add_replacing_excluded(&HpManager::default(), 10, 10, 90071, 10);
    assert_eq!(manager.buff_id_amount(10, 90071), 30);
    assert_eq!(manager.added_count_for_team(1, &[90071]), 35);
    assert_eq!(
        partial.refreshed[0]
            .added_totals
            .map(|totals| (totals.added_amount, totals.team_total)),
        Some((10, Some(35)))
    );

    let already_capped = manager.add_replacing_excluded(&HpManager::default(), 10, 10, 90071, 2);
    assert!(already_capped.refreshed.is_empty());
    assert_eq!(manager.added_count_for_team(1, &[90071]), 35);
}

#[test]
fn capped_layer_echo_buff_keeps_its_no_change_refresh() {
    init_config();
    let mut manager = BuffManager::default();
    manager.add_replacing_excluded_with_layer_specified(
        &HpManager::default(),
        10,
        10,
        434015,
        20,
        true,
    );

    let result = manager.add_replacing_excluded_with_layer_specified(
        &HpManager::default(),
        10,
        10,
        434015,
        1,
        true,
    );

    assert_eq!(result.refreshed.len(), 1);
    assert_eq!(result.refreshed[0].before.layer, Some(20));
    assert_eq!(result.refreshed[0].after.layer, Some(20));
}

#[test]
fn typed_count_buff_refreshes_existing_copy() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let first = manager.add_replacing_excluded_with_layer_specified(
        &HpManager::default(),
        10,
        10,
        30631,
        0,
        false,
    );
    let second = manager.add_replacing_excluded_with_layer_specified(
        &HpManager::default(),
        10,
        10,
        30631,
        0,
        false,
    );

    assert_eq!(first.added.unwrap().buff.uid, Some(2));
    assert!(second.added.is_none());
    assert_eq!(second.refreshed.len(), 1);
    assert_eq!(second.refreshed[0].after.uid, Some(2));
    assert_eq!(second.refreshed[0].after.layer, Some(0));
    assert_eq!(second.refreshed[0].after.count, Some(2));
    assert_eq!(manager.active_for(10).count(), 1);

    let next = manager.add(&HpManager::default(), 10, 10, 101, 0).unwrap();
    assert_eq!(next.buff.uid, Some(4));
}

#[test]
fn typed_count_buff_repeat_adds_then_refreshes_same_copy() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = BuffManager::default();
    manager.seed(&fight);

    let result = manager.add_replacing_excluded_with_layer_specified(
        &HpManager::default(),
        10,
        10,
        30631,
        2,
        true,
    );

    let added = result.added.unwrap();
    assert_eq!(added.buff.uid, Some(2));
    assert_eq!(added.buff.layer, Some(0));
    assert_eq!(added.buff.count, Some(1));
    assert_eq!(result.refreshed.len(), 1);
    assert_eq!(result.refreshed[0].after.uid, Some(2));
    assert_eq!(result.refreshed[0].after.layer, Some(0));
    assert_eq!(result.refreshed[0].after.count, Some(2));
    assert_eq!(manager.active_for(10).count(), 1);

    let next = manager.add(&HpManager::default(), 10, 10, 101, 0).unwrap();
    assert_eq!(next.buff.uid, Some(5));
}

#[test]
fn counted_analysis_recast_retains_the_held_marker() {
    init_config();
    for marker_id in [31070121, 31070111] {
        let mut manager = BuffManager::default();
        let hp = HpManager::default();
        manager.seed(&Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(2),
                        from_uid: Some(10),
                        buff_id: Some(marker_id),
                        duration: Some(2),
                        act_common_params: Some("1003#5".into()),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        });
        let before = manager.snapshot(10, 2).unwrap();
        let repeat = manager.add_replacing_excluded(&hp, 10, 10, marker_id, 0);
        assert!(
            repeat.added.is_none(),
            "held Analysis {marker_id} re-grant created a duplicate"
        );
        assert!(repeat.removed.is_empty() && repeat.refreshed.is_empty());
        assert!(repeat.rejected.is_none());
        assert_eq!(manager.snapshot(10, 2), Some(before));
        assert_eq!(manager.active_for(10).count(), 1);
        assert_eq!(manager.delete(10, 2).len(), 1);
        let reentry = manager
            .add_replacing_excluded(&hp, 10, 10, marker_id, 0)
            .added
            .unwrap();
        assert_ne!(reentry.buff.uid, Some(2));
        assert_eq!(reentry.buff.act_common_params.as_deref(), Some("1003#0"));
        assert_eq!(manager.active_for(10).count(), 1);
    }
}

#[test]
fn reapply_include_type_replaces_effect_count_buff() {
    init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let hp = HpManager::default();

    let first = manager.add_replacing_excluded(&hp, -2, -2, 530000712, 0);
    let second = manager.add_replacing_excluded(&hp, -2, -2, 530000712, 0);

    assert_eq!(first.added.unwrap().buff.uid, Some(100001));
    assert_eq!(second.removed.len(), 1);
    assert_eq!(second.removed[0].buff.uid, Some(100001));
    assert_eq!(second.added.unwrap().buff.uid, Some(100004));
    assert!(second.refreshed.is_empty());
}

#[test]
fn duplicate_policy_distinguishes_timed_reapplication_from_single_replacement() {
    init_config();

    assert_eq!(
        BuffPolicy::for_buff_id(30560101)
            .expect("poison definition")
            .on_duplicate,
        DuplicateGrant::AddSeparateCopy
    );
    assert_eq!(
        BuffPolicy::for_buff_id(30560101)
            .expect("poison definition")
            .storage,
        BuffStorage::SeparateCopies
    );
    assert_eq!(
        BuffPolicy::for_buff_id(101)
            .expect("attribute definition")
            .on_duplicate,
        DuplicateGrant::ReplaceExisting
    );
    let advancement = BuffPolicy::for_buff_id(30860131).expect("Advancement definition");
    assert_eq!(advancement.storage, BuffStorage::Single);
    assert_eq!(advancement.on_duplicate, DuplicateGrant::ReplaceExisting);
    let timed_layered = BuffPolicy::for_buff_id(7111).expect("timed layered definition");
    assert_eq!(timed_layered.storage, BuffStorage::Layered);
    assert_eq!(
        timed_layered.match_existing,
        ExistingBuffMatch::SameIdAndDuration
    );
    assert_eq!(timed_layered.on_duplicate, DuplicateGrant::MergeExisting);
}

#[test]
fn permanent_positive_status_is_retained_until_explicitly_removed() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();

    let policy = BuffPolicy::for_buff_id(30250001).expect("Restless Heart definition");
    assert_eq!(policy.storage, BuffStorage::Single);
    assert_eq!(policy.on_duplicate, DuplicateGrant::KeepExisting);

    let first = manager.add_replacing_excluded(&hp, 10, 10, 30250001, 0);
    let first_uid = first.added.expect("initial status").buff.uid;
    let duplicate = manager.add_replacing_excluded(&hp, 10, 10, 30250001, 0);

    assert!(duplicate.added.is_none());
    assert!(duplicate.removed.is_empty());
    assert!(duplicate.refreshed.is_empty());
    assert_eq!(manager.buff_id_amount(10, 30250001), 1);
    assert_eq!(
        manager
            .active_for(10)
            .find(|buff| buff.buff_id == Some(30250001))
            .and_then(|buff| buff.uid),
        first_uid
    );

    assert_eq!(manager.remove_by_id(10, 30250001).len(), 1);
    let readded = manager.add_replacing_excluded(&hp, 10, 10, 30250001, 0);
    assert_ne!(readded.added.expect("readded status").buff.uid, first_uid);
}

#[test]
fn permanent_buff_without_include_types_is_kept_whatever_its_status() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();

    let policy = BuffPolicy::for_buff_id(12510021).expect("overflow bank definition");
    assert_eq!(policy.on_duplicate, DuplicateGrant::KeepExisting);

    let first_uid = manager
        .add_replacing_excluded(&hp, 10, 10, 12510021, 0)
        .added
        .expect("initial grant")
        .buff
        .uid;
    let duplicate = manager.add_replacing_excluded(&hp, 10, 10, 12510021, 0);

    assert!(duplicate.added.is_none());
    assert!(duplicate.removed.is_empty());
    assert_eq!(manager.buff_id_uid(10, 12510021), first_uid);
}

#[test]
fn self_excluding_permanent_buff_survives_a_regrant() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();

    let policy = BuffPolicy::for_buff_id(6240517).expect("silent shedding definition");
    assert_ne!(policy.on_duplicate, DuplicateGrant::KeepExisting);

    manager.add_replacing_excluded(&hp, 10, 10, 6240517, 0);
    manager.add_replacing_excluded(&hp, 10, 10, 6240517, 0);

    assert_eq!(manager.buff_id_amount(10, 6240517), 1);
}

#[test]
fn explicit_replacement_policy_still_replaces_permanent_positive_status() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();

    for buff_id in [25582, 31350201] {
        let policy = BuffPolicy::for_buff_id(buff_id).expect("explicit replacement definition");
        assert_eq!(policy.storage, BuffStorage::Single);
        assert_eq!(policy.on_duplicate, DuplicateGrant::ReplaceExisting);

        manager.add_replacing_excluded(&hp, 10, 10, buff_id, 0);
        let replacement = manager.add_replacing_excluded(&hp, 10, 10, buff_id, 0);

        assert_eq!(replacement.removed.len(), 1);
        assert!(replacement.added.is_some());
    }
}
