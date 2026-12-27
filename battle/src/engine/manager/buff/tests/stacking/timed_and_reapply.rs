use super::*;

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
