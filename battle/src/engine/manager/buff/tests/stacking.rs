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

#[test]
fn include_type_four_stores_one_timed_copy_per_buff_id() {
    init_config();
    let policy = BuffPolicy::for_buff_id(30600101).expect("timed attribute definition");

    assert_eq!(policy.storage, BuffStorage::Single);
    assert_eq!(policy.on_duplicate, DuplicateGrant::ReplaceExisting);
}

#[test]
fn include_type_five_uses_one_permanent_mechanic_carrier() {
    init_config();
    let policy = BuffPolicy::for_buff_id(31050145).expect("force-field carrier definition");

    assert_eq!(policy.storage, BuffStorage::Single);
    assert_eq!(policy.match_existing, ExistingBuffMatch::SameId);
    assert_eq!(policy.on_duplicate, DuplicateGrant::ReplaceExisting);
    assert_eq!(policy.uid.allocation, UidAllocationPolicy::Normal);
    assert!(policy.unresolved_include_entries.is_empty());
}

#[test]
fn shared_type_family_replaces_the_resident_variant() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();

    let first = manager.add_replacing_excluded(&hp, 10, 10, 400401, 0);
    let first_uid = first.added.expect("rank-one family member").buff.uid;
    let second = manager.add_replacing_excluded(&hp, 10, 10, 400403, 0);
    let second_uid = second
        .added
        .as_ref()
        .expect("rank-two family member")
        .buff
        .uid;

    let policy = BuffPolicy::for_buff_id(400403).unwrap();
    assert!(policy.unresolved_include_entries.is_empty());
    assert_eq!(policy.storage, BuffStorage::Single);
    assert_eq!(policy.match_existing, ExistingBuffMatch::SharedTypeFamily);
    assert_eq!(policy.on_duplicate, DuplicateGrant::ReplaceExisting);
    assert_eq!(second.removed.len(), 1);
    assert_eq!(second.removed[0].buff.buff_id, Some(400401));
    assert_eq!(second.removed[0].buff.uid, first_uid);
    assert_ne!(second_uid, first_uid);
    assert_eq!(
        manager
            .active_for(10)
            .filter_map(|buff| buff.buff_id)
            .collect::<Vec<_>>(),
        vec![400403]
    );
}

#[test]
fn replace_rank_type_rule_replaces_only_the_held_rank_of_its_type() {
    use crate::engine::entity::attr::AttrId;

    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    let low_atk = 31460111;
    let high_atk = 31460113;
    let hp_up = 31460121;
    manager.add_replacing_excluded(&hp, 10, 10, hp_up, 0);
    manager.add_replacing_excluded(&hp, 11, 11, high_atk, 0);
    let low_uid = manager
        .add_replacing_excluded(&hp, 10, 10, low_atk, 0)
        .added
        .unwrap()
        .buff
        .uid;
    let raised = manager.add_replacing_excluded(&hp, 10, 10, high_atk, 0);
    assert_eq!(raised.removed.len(), 1);
    assert_eq!(raised.removed[0].buff.uid, low_uid);
    assert_eq!(raised.added.as_ref().unwrap().buff.duration, Some(3));
    assert_eq!(manager.attribute_delta(10, AttrId::Attack), 140);
    let lowered = manager.add_replacing_excluded(&hp, 10, 10, low_atk, 0);
    assert_eq!(lowered.removed.len(), 1);
    assert_eq!(lowered.removed[0].buff.uid, raised.added.unwrap().buff.uid);
    assert_eq!(manager.attribute_delta(10, AttrId::Attack), 120);
    assert!(!manager.has_buff_id(10, high_atk));
    assert!(manager.has_buff_id(10, hp_up));
    assert!(manager.has_buff_id(11, high_atk));
    let raised_hp = manager.add_replacing_excluded(&hp, 10, 10, 31460122, 0);
    assert_eq!(raised_hp.removed.len(), 1);
    assert!(!manager.has_buff_id(10, hp_up));
    assert!(manager.has_buff_id(10, 31460122));

    manager.add_replacing_excluded(&hp, 10, 10, 215033301, 0);
    let plumage = manager.add_replacing_excluded(&hp, 10, 10, 8290506, 0);
    assert!(plumage.removed.is_empty());
    assert!(manager.has_buff_id(10, 215033301));
    assert!(manager.has_buff_id(10, 8290506));
}

#[test]
fn critical_rate_rank_replaces_timed_grants_on_the_holder() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.add_replacing_excluded(&hp, 10, 10, 117371063, 0);
    manager.add_replacing_excluded(&hp, 11, 20, 30630112, 0);
    let mut previous = manager
        .add_replacing_excluded(&hp, 11, 10, 30630112, 0)
        .added
        .unwrap()
        .buff;

    for (source, buff_id) in [(12, 400702), (11, 30630112), (12, 30950151)] {
        let change = manager.add_replacing_excluded(&hp, source, 10, buff_id, 0);
        assert_eq!(change.removed.len(), 1);
        assert_eq!(change.removed[0].buff.uid, previous.uid);
        assert!(manager.snapshot(10, previous.uid.unwrap()).is_none());
        let added = change.added.unwrap().buff;
        assert_eq!(added.buff_id, Some(buff_id));
        assert_eq!(added.from_uid, Some(source));
        assert_ne!(added.uid, previous.uid);
        previous = added;
    }

    assert!(manager.has_buff_id(10, 117371063));
    assert!(manager.has_buff_id(20, 30630112));
}

#[test]
fn include_type_four_replaces_a_timed_damage_reduction_rank() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    let previous = manager
        .add_replacing_excluded(&hp, 11, 10, 400402, 0)
        .added
        .unwrap()
        .buff;

    let replacement = manager.add_replacing_excluded(&hp, 12, 10, 500304, 0);

    assert_eq!(replacement.removed.len(), 1);
    assert_eq!(replacement.removed[0].buff.uid, previous.uid);
    let added = replacement.added.unwrap().buff;
    assert_eq!(added.buff_id, Some(500304));
    assert_eq!(added.duration, Some(1));
    assert_ne!(added.uid, previous.uid);
}

#[test]
fn include_type_four_rank_keeps_a_counted_buff_of_the_same_type() {
    init_config();
    let counted = 63013521;
    let timed = 600801;
    let counted_policy = BuffPolicy::for_buff_id(counted).unwrap();
    let timed_policy = BuffPolicy::for_buff_id(timed).unwrap();
    assert_eq!(
        counted_policy.effective_type_id,
        timed_policy.effective_type_id
    );
    assert_eq!(counted_policy.storage, BuffStorage::Counted);
    assert_eq!(
        timed_policy.match_existing,
        ExistingBuffMatch::SameTimedType
    );

    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.add_replacing_excluded(&hp, 10, 10, counted, 0);
    let addition = manager.add_replacing_excluded(&hp, 10, 10, timed, 0);

    assert!(addition.removed.is_empty());
    assert!(manager.has_buff_id(10, counted));
    assert!(manager.has_buff_id(10, timed));
}

#[test]
fn include_type_four_regrant_replaces_the_held_copy_from_any_source() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    // Corrode 420404 (other source) and DMG Taken Reduction Up 31430171 (same source) are bare
    // include type 4; live deletes the held copy and adds a new UID on each re-grant.
    for (buff_id, first_source, next_source) in [(420404, 11, 12), (31430171, 11, 11)] {
        let first = manager
            .add_replacing_excluded(&hp, first_source, 10, buff_id, 0)
            .added
            .unwrap()
            .buff;
        let next = manager.add_replacing_excluded(&hp, next_source, 10, buff_id, 0);
        assert_eq!(next.removed.len(), 1, "{buff_id}");
        assert_eq!(next.removed[0].buff.uid, first.uid);
        assert!(manager.snapshot(10, first.uid.unwrap()).is_none());

        let added = next.added.unwrap().buff;
        assert_ne!(added.uid, first.uid);
        assert_eq!(added.from_uid, Some(next_source));
        assert_eq!(manager.buff_id_amount(10, buff_id), 1);
    }
}

#[test]
fn include_type_seventeen_stores_capped_separate_counter_instances() {
    init_config();
    let policy = BuffPolicy::for_buff_id(23390015).expect("Manifest Dream counter definition");

    assert_eq!(policy.storage, BuffStorage::SeparateCopies);
    assert_eq!(policy.on_duplicate, DuplicateGrant::AddSeparateCopy);
    assert_eq!(policy.instance_limit, Some(3));

    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    for _ in 0..3 {
        let change = manager.add_replacing_excluded(&hp, -99999, -99999, 23390015, 0);
        assert!(change.added.is_some());
    }
    let capped = manager.add_replacing_excluded(&hp, -99999, -99999, 23390015, 0);

    assert_eq!(manager.active_for(-99999).count(), 3);
    assert_eq!(manager.buff_type_amount(-99999, 23390015), 3);
    assert!(capped.added.is_none());
    assert!(capped.refreshed.is_empty());
    assert!(capped.removed.is_empty());
    assert!(capped.rejected.is_none());
}

#[test]
fn include_type_fourteen_keeps_each_stack_as_a_capped_copy() {
    init_config();
    let policy = BuffPolicy::for_buff_id(11410011).expect("Poison Feather definition");

    assert_eq!(policy.storage, BuffStorage::SeparateCopies);
    assert_eq!(policy.on_duplicate, DuplicateGrant::AddSeparateCopy);
    assert_eq!(policy.instance_limit, Some(2));
    assert!(super::super::grants_stacks_as_copies(11410011));

    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    for _ in 0..2 {
        let change = manager.add_replacing_excluded(&hp, -1, -1, 11410011, 0);
        let added = change.added.expect("a fresh copy below the cap");
        assert_eq!(added.buff.layer.unwrap_or_default(), 0);
    }
    let capped = manager.add_replacing_excluded(&hp, -1, -1, 11410011, 0);

    assert_eq!(manager.active_for(-1).count(), 2);
    assert!(capped.added.is_none());
    assert!(capped.refreshed.is_empty());
    assert_eq!(manager.buff_id_amount(-1, 11410011), 2);
    assert_eq!(manager.buff_type_layer(-1, 11410011), 2);
    assert_eq!(
        manager.attribute_delta(-1, crate::engine::entity::attr::AttrId::DmgTakenReduction),
        200
    );
}

#[test]
fn capped_include_fourteen_grant_still_spends_a_normal_uid() {
    init_config();
    let hp = HpManager::default();
    let next_uid = |refused: bool| {
        let mut manager = BuffManager::default();
        for _ in 0..2 {
            manager.add_replacing_excluded(&hp, -1, -1, 11410011, 0);
        }
        if refused {
            assert!(
                manager
                    .add_replacing_excluded(&hp, -1, -1, 11410011, 0)
                    .added
                    .is_none()
            );
        }
        manager
            .add_replacing_excluded(&hp, -2, -1, 304, 0)
            .added
            .and_then(|added| added.buff.uid)
            .unwrap()
    };

    assert_eq!(next_uid(true), next_uid(false) + 2);
}

#[test]
fn value_bearing_type_seven_evicts_the_oldest_same_type_instance() {
    init_config();
    let policy = BuffPolicy::for_buff_id(6200501).expect("Incantation Might definition");

    assert_eq!(policy.storage, BuffStorage::SeparateCopies);
    assert_eq!(policy.on_duplicate, DuplicateGrant::AddSeparateCopy);
    assert_eq!(policy.same_type_capacity, Some(10));
    assert!(policy.unresolved_include_entries.is_empty());

    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    let definition = BuffDefinition::get(6200501).expect("shared type definition");
    manager.buffs.push(ActiveBuff {
        owner_uid: 10,
        team_type: 1,
        type_id: definition.effective_type_id(),
        definition: Some(definition),
        fanout_emitter_uid: None,
        fanout_carrier_uid: None,
        array_owner: None,
        effective: true,
        moxie_field: None,
        buff: BuffInfo {
            buff_id: Some(6200599),
            uid: Some(1),
            ..Default::default()
        },
    });
    for _ in 0..9 {
        let change = manager.add_replacing_excluded(&hp, 10, 10, 6200501, 0);
        change.added.expect("same-type instance");
    }

    let overflow = manager.add_replacing_excluded(&hp, 10, 10, 6200501, 0);

    assert_eq!(manager.buff_type_amount(10, 6200501), 10);
    assert_eq!(overflow.removed.len(), 1);
    assert_eq!(overflow.removed[0].buff.buff_id, Some(6200599));
    assert_eq!(overflow.removed[0].buff.uid, Some(1));
    assert_eq!(
        overflow.removed[0].delete_reason,
        Some(BuffDeleteReason::Overflow)
    );
    assert!(overflow.added.is_some());
}

#[test]
fn include_type_eight_keeps_the_first_same_type_variant() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();

    let first = manager.add_replacing_excluded(&hp, 10, 10, 500101, 0);
    let first_uid = first.added.expect("rank-one variant").buff.uid;
    let second = manager.add_replacing_excluded(&hp, 10, 10, 500102, 0);

    assert!(second.added.is_none());
    assert!(second.refreshed.is_empty());
    assert!(second.removed.is_empty());
    assert!(second.rejected.is_none());
    let active = manager.active_for(10).collect::<Vec<_>>();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].buff_id, Some(500101));
    assert_eq!(active[0].uid, first_uid);
}

#[test]
fn timed_layer_grants_only_merge_with_an_instance_at_the_fresh_duration() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    buff_id: Some(31050111),
                    duration: Some(2),
                    uid: Some(40),
                    from_uid: Some(10),
                    layer: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let first = manager.add_replacing_excluded_with_layer_specified(&hp, 10, 10, 31050111, 1, true);

    assert!(first.removed.is_empty());
    assert!(first.refreshed.is_empty());
    let fresh = first.added.expect("fresh-duration Gust instance").buff;
    assert_eq!(fresh.duration, Some(3));
    assert_eq!(fresh.layer, Some(1));
    assert_eq!(manager.snapshot(10, 40).unwrap().layer, Some(10));

    let second =
        manager.add_replacing_excluded_with_layer_specified(&hp, 10, 10, 31050111, 1, true);

    assert!(second.added.is_none());
    assert_eq!(second.refreshed.len(), 1);
    assert_eq!(second.refreshed[0].before.uid, fresh.uid);
    assert_eq!(second.refreshed[0].after.uid, fresh.uid);
    assert_eq!(second.refreshed[0].after.duration, Some(3));
    assert_eq!(second.refreshed[0].after.layer, Some(2));
    assert_eq!(manager.active_for(10).count(), 2);
}

#[test]
fn refreshing_a_stacked_timed_attribute_merges_the_held_instance() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    buff_id: Some(434121),
                    duration: Some(2),
                    uid: Some(40),
                    from_uid: Some(10),
                    layer: Some(6),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let refreshed =
        manager.add_replacing_excluded_with_layer_specified(&hp, 10, 10, 434121, 6, true);

    assert!(refreshed.added.is_none());
    assert_eq!(refreshed.refreshed.len(), 1);
    assert_eq!(refreshed.refreshed[0].after.uid, Some(40));
    assert_eq!(refreshed.refreshed[0].after.layer, Some(12));
    assert_eq!(refreshed.refreshed[0].after.duration, Some(3));
    assert_eq!(manager.active_for(10).count(), 1);
}

#[test]
fn refreshing_a_timed_layer_merges_and_renews_the_held_instance() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    buff_id: Some(31450111),
                    duration: Some(1),
                    uid: Some(40),
                    from_uid: Some(20),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let refreshed =
        manager.add_replacing_excluded_with_layer_specified(&hp, 20, 10, 31450111, 0, false);

    assert!(refreshed.added.is_none());
    assert_eq!(refreshed.refreshed.len(), 1);
    assert_eq!(refreshed.refreshed[0].after.uid, Some(40));
    assert_eq!(refreshed.refreshed[0].after.layer, Some(2));
    assert_eq!(refreshed.refreshed[0].after.duration, Some(2));
    assert_eq!(manager.active_for(10).count(), 1);
}

#[test]
fn include_type_two_timed_grant_prolongs_the_held_copy() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.add_replacing_excluded(&hp, 10, 10, 2292031, 0);
    let held = manager
        .active_for(10)
        .find(|buff| buff.buff_id == Some(2292031))
        .and_then(|buff| buff.uid);

    let second = manager.add_replacing_excluded(&hp, 10, 10, 2292031, 0);

    // [Fighting Experience]: "Can be stacked to prolong the duration".
    assert!(second.added.is_none());
    assert_eq!(second.refreshed.len(), 1);
    assert_eq!(second.refreshed[0].after.uid, held);
    assert_eq!(second.refreshed[0].after.duration, Some(6));
    assert_eq!(manager.active_for(10).count(), 1);
}

#[test]
fn include_type_two_grant_prolongs_the_held_copy_of_its_type_family() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.add_replacing_excluded(&hp, 10, 10, 2292041, 0);

    let second = manager.add_replacing_excluded(&hp, 10, 10, 2292031, 0);

    // Both Fighting Experience ranks share one type: the held copy keeps its id and gains 3 rounds.
    assert!(second.added.is_none());
    assert_eq!(second.refreshed.len(), 1);
    assert_eq!(second.refreshed[0].after.buff_id, Some(2292041));
    assert_eq!(second.refreshed[0].after.duration, Some(7));
    assert_eq!(manager.active_for(10).count(), 1);
}

#[test]
fn include_type_two_grant_never_prolongs_a_permanent_family_member() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.add_replacing_excluded(&hp, 10, 10, 801650341, 0);

    let timed = manager.add_replacing_excluded(&hp, 10, 10, 4031, 0);

    assert!(timed.added.is_some());
    assert!(timed.refreshed.is_empty());
    assert!(
        manager
            .active_for(10)
            .any(|buff| buff.buff_id == Some(801650341) && buff.duration.unwrap_or_default() == 0)
    );
}

#[test]
fn timed_channel_with_empty_include_types_retains_existing_and_reserves_normal_uid() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(2),
                    from_uid: Some(10),
                    buff_id: Some(31200193),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    let before = manager.snapshot(10, 2).unwrap();
    let repeat = manager.add_replacing_excluded(&hp, 10, 10, 31200193, 0);
    assert!(repeat.added.is_none());
    assert!(repeat.removed.is_empty() && repeat.refreshed.is_empty());
    assert!(repeat.rejected.is_none());
    assert_eq!(manager.snapshot(10, 2), Some(before));

    // Kept timed Channel re-grants reserve 1 normal UID (+2) on battle=116320001 round 3:
    // 31200193 (1540) -> 31200142 child (1541) -> kept 31200193 (+2 -> 1543) -> 31200142 child (1544)
    // -> 103370071 child (1545) -> 433031 normal (1547).
    let next = manager.add_replacing_excluded(&hp, 10, 10, 101, 0);
    assert_eq!(next.added.unwrap().buff.uid, Some(6));

    // Negative control: includeTypes=1 replaces existing Channel.
    manager.add_replacing_excluded(&hp, 10, 10, 31280115, 0);
    let replaced = manager.add_replacing_excluded(&hp, 10, 10, 31280115, 0);
    assert!(replaced.added.is_some());
    assert_eq!(replaced.removed.len(), 1);

    // Negative control: includeTypes=2 prolongs existing Channel in place.
    manager.add_replacing_excluded(&hp, 10, 10, 31320114, 0);
    let prolonged = manager.add_replacing_excluded(&hp, 10, 10, 31320114, 0);
    assert!(prolonged.added.is_none());
    assert!(prolonged.removed.is_empty());
    assert_eq!(prolonged.refreshed.len(), 1);
}

#[test]
fn reapply_reserve_poison_expands_explicit_count_as_separate_copies() {
    init_config();
    let policy = BuffPolicy::for_buff_id(823100101).expect("Sootikiki Poison policy");
    assert_eq!(policy.storage, BuffStorage::SeparateCopies);
    assert_eq!(policy.on_duplicate, DuplicateGrant::AddSeparateCopy);
    assert!(!policy.uid.reserve_normal_on_kept_reapply);
    assert!(super::super::grants_stacks_as_copies(823100101));
    assert!(!super::super::grants_stacks_as_copies(31280115));
    assert!(!super::super::grants_stacks_as_copies(4150001));

    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        version: Some(7),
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
    });
    let grant = BuffGrant {
        origin: CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Behavior,
            key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
        },
        source_uid: -1,
        target_uid: -1,
        buff_id: 823100101,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    };
    let first = manager
        .execute(&hp, BuffCommand::Grant(grant))
        .unwrap()
        .change
        .added
        .expect("first copy");
    let second = manager
        .execute(&hp, BuffCommand::GrantUsingChildUid(grant))
        .unwrap()
        .change
        .added
        .expect("second copy");
    let first_uid = first.buff.uid.expect("first uid");
    assert_eq!(second.buff.uid, Some(first_uid + 1));
    assert_eq!(first.buff.layer.unwrap_or_default(), 0);
    assert_eq!(second.buff.layer.unwrap_or_default(), 0);
    assert_eq!(manager.buff_id_amount(-1, 823100101), 2);
}

#[test]
fn permanent_uncapped_reapply_reserve_buff_reapplies_as_separate_copy() {
    init_config();
    let policy = BuffPolicy::for_buff_id(23515).expect("Wither policy");
    assert_eq!(policy.storage, BuffStorage::SeparateCopies);
    assert_eq!(policy.on_duplicate, DuplicateGrant::AddSeparateCopy);
    assert_eq!(policy.lifetime.duration, 0);
    assert_eq!(policy.same_type_capacity, None);

    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    let first = manager.add_replacing_excluded(&hp, -2, -2, 23515, 0);
    let second = manager.add_replacing_excluded(&hp, -2, -2, 23515, 0);

    let first_uid = first.added.expect("first Wither copy").buff.uid.unwrap();
    let second_uid = second.added.expect("second Wither copy").buff.uid.unwrap();
    assert_ne!(first_uid, second_uid);
    assert!(second.removed.is_empty());
    assert_eq!(manager.buff_id_amount(-2, 23515), 2);

    let no_exclusions = BuffPolicy::for_buff_id(109330262).expect("passive marker policy");
    assert_eq!(no_exclusions.storage, BuffStorage::Single);
    assert_ne!(no_exclusions.on_duplicate, DuplicateGrant::AddSeparateCopy);

    let permanent_halo = BuffPolicy::for_buff_id(312401441).expect("Way of Ares halo policy");
    assert_eq!(permanent_halo.storage, BuffStorage::Single);
    assert_ne!(permanent_halo.on_duplicate, DuplicateGrant::AddSeparateCopy);

    let timed_reapply_reserve =
        BuffPolicy::for_buff_id(421511).expect("timed hidden includeTypes=7 policy");
    assert_eq!(timed_reapply_reserve.storage, BuffStorage::SeparateCopies);
    assert_eq!(
        timed_reapply_reserve.on_duplicate,
        DuplicateGrant::AddSeparateCopy
    );
}

#[test]
fn pragmatist_state_replace_rank_rule_replaces_held_variant() {
    init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    let first = manager
        .add_replacing_excluded(&hp, 10, 10, 30860203, 0)
        .added
        .expect("initial 30860203 state");
    assert_eq!(first.buff.buff_id, Some(30860203));

    let upgraded = manager.add_replacing_excluded(&hp, 10, 10, 30860204, 0);
    assert_eq!(upgraded.removed.len(), 1);
    assert_eq!(upgraded.removed[0].buff.buff_id, Some(30860203));
    assert_eq!(upgraded.removed[0].buff.uid, first.buff.uid);
    let added = upgraded.added.expect("replacement 30860204 state");
    assert_eq!(added.buff.buff_id, Some(30860204));
    assert_eq!(manager.active_for(10).count(), 1);
    assert!(!manager.has_buff_id(10, 30860203));
    assert!(manager.has_buff_id(10, 30860204));
}
