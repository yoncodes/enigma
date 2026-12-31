use super::*;
use crate::engine::manager::hp::HpManager;

#[test]
fn weaker_family_grant_is_discarded_without_prolonging_or_reactivation() {
    crate::test_support::init_config();
    let hp = HpManager::default();
    for (stronger, weaker) in [
        (30880151, 30880150),
        (712314, 120380010),
        (304121213, 304111213),
    ] {
        let mut manager = BuffManager::default();
        manager.seed(&sonettobuf::Fight {
            version: Some(7),
            ..Default::default()
        });
        let held = manager
            .add_replacing_excluded(&hp, 10, 10, stronger, 0)
            .added
            .unwrap();
        manager.advance_durations(103);
        let before = manager.snapshot(10, held.buff.uid.unwrap()).unwrap();
        let discarded = manager.add_replacing_excluded(&hp, 20, 10, weaker, 0);
        assert!(discarded.added.is_none());
        assert!(discarded.removed.is_empty());
        assert!(discarded.refreshed.is_empty());
        assert_eq!(manager.snapshot(10, held.buff.uid.unwrap()), Some(before));
        assert_eq!(manager.buffs.len(), 1);
        let mut next_grant = manager.clone();
        let next = next_grant
            .add_replacing_excluded(&hp, 20, 30, weaker, 0)
            .added
            .unwrap();
        assert_eq!(next.buff.uid, held.buff.uid.map(|uid| uid + 4));
        manager.advance_durations(103);
        manager.advance_durations(103);
        assert!(manager.active_for(10).next().is_none());

        let fresh = manager
            .add_replacing_excluded(&hp, 20, 10, weaker, 0)
            .added
            .unwrap();
        assert_ne!(fresh.buff.uid, held.buff.uid);
        let equal = manager.add_replacing_excluded(&hp, 30, 10, weaker, 0);
        assert_eq!(equal.removed.len(), 1);
        assert_ne!(equal.added.unwrap().buff.uid, fresh.buff.uid);
    }
}

#[test]
fn equal_strength_shared_family_replacement_retains_longer_duration() {
    crate::test_support::init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&sonettobuf::Fight {
        version: Some(7),
        ..Default::default()
    });

    let first = manager
        .add_replacing_excluded(&hp, 10, 10, 712314, 0)
        .added
        .unwrap();
    assert_eq!(first.buff.duration, Some(3));

    let replaced = manager.add_replacing_excluded(&hp, 10, 10, 712313, 0);
    assert_eq!(replaced.removed.len(), 1);
    let second = replaced.added.unwrap();
    assert_eq!(second.buff.buff_id, Some(712313));
    assert_eq!(second.buff.duration, Some(3));

    let rereplaced = manager.add_replacing_excluded(&hp, 10, 10, 712313, 0);
    assert_eq!(rereplaced.removed.len(), 1);
    let third = rereplaced.added.unwrap();
    assert_eq!(third.buff.buff_id, Some(712313));
    assert_eq!(third.buff.duration, Some(3));

    manager.advance_durations(103);
    manager.advance_durations(103);
    let refreshed_from_shorter = manager
        .add_replacing_excluded(&hp, 10, 10, 712313, 0)
        .added
        .unwrap();
    assert_eq!(refreshed_from_shorter.buff.duration, Some(2));
}

#[test]
fn non_shared_family_and_stronger_replacements_keep_incoming_duration() {
    crate::test_support::init_config();
    let hp = HpManager::default();

    for (first_id, second_id, expected_first, expected_second) in
        [(400402, 500304, 2, 1), (30262, 722503, 3, 2)]
    {
        let mut manager = BuffManager::default();
        manager.seed(&sonettobuf::Fight {
            version: Some(7),
            ..Default::default()
        });
        let held = manager
            .add_replacing_excluded(&hp, 10, 10, first_id, 0)
            .added
            .unwrap();
        assert_eq!(held.buff.duration, Some(expected_first));

        let replacement = manager.add_replacing_excluded(&hp, 20, 10, second_id, 0);
        assert_eq!(replacement.removed.len(), 1);
        let added = replacement.added.unwrap();
        assert_eq!(added.buff.buff_id, Some(second_id));
        assert_eq!(added.buff.duration, Some(expected_second));
    }

    let mut manager = BuffManager::default();
    manager.seed(&sonettobuf::Fight {
        version: Some(7),
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(100),
                    buff_id: Some(120380010),
                    from_uid: Some(10),
                    duration: Some(4),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let upgraded = manager.add_replacing_excluded(&hp, 20, 10, 712313, 0);
    assert_eq!(upgraded.removed.len(), 1);
    let added = upgraded.added.unwrap();
    assert_eq!(added.buff.buff_id, Some(712313));
    assert_eq!(added.buff.duration, Some(2));
}

#[test]
fn stronger_stats_down_is_retained_against_weaker_shared_family_debuff() {
    crate::test_support::init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&sonettobuf::Fight {
        version: Some(7),
        ..Default::default()
    });

    // 722503: Reality DEF -30% (typeId 2002, duration 2)
    let stronger = manager
        .add_replacing_excluded(&hp, 10, -5, 722503, 0)
        .added
        .unwrap();
    assert_eq!(stronger.buff.buff_id, Some(722503));
    assert_eq!(stronger.buff.duration, Some(2));

    // 30262: Reality DEF -20% (typeId 2002, duration 3) is weaker and must not overwrite 722503.
    let weaker = manager.add_replacing_excluded(&hp, 20, -5, 30262, 0);
    assert!(weaker.added.is_none());
    assert!(weaker.removed.is_empty());
    assert!(manager.has_buff_id(-5, 722503));
    assert!(!manager.has_buff_id(-5, 30262));
}

#[test]
fn modify_attr_by_buff_layer_retains_stronger_and_upgrades_on_stronger_grant() {
    crate::test_support::init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&sonettobuf::Fight {
        version: Some(7),
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![
                sonettobuf::FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(50),
                        buff_id: Some(4150001),
                        from_uid: Some(10),
                        layer: Some(6),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(1),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(51),
                        buff_id: Some(4150001),
                        from_uid: Some(20),
                        layer: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(30),
                    team_type: Some(1),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(52),
                        buff_id: Some(4150001),
                        from_uid: Some(30),
                        layer: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });

    // Source 10 holds 6 Burn stacks -> 30940004 snapshots 15.0% DMG Bonus.
    let held = manager
        .add_replacing_excluded(&hp, 10, 10, 30940004, 0)
        .added
        .unwrap();
    assert_eq!(held.buff.act_common_params.as_deref(), Some("790#15.0"));
    manager.advance_durations(103);
    let before = manager.snapshot(10, held.buff.uid.unwrap()).unwrap();

    // Source 20 holds only 2 Burn stacks (5.0% DMG Bonus) -> weaker grant is discarded.
    let weaker = manager.add_replacing_excluded(&hp, 20, 10, 30940004, 0);
    assert!(weaker.added.is_none());
    assert!(weaker.removed.is_empty());
    assert_eq!(manager.snapshot(10, held.buff.uid.unwrap()), Some(before));

    // Source 30 holds 10 Burn stacks (25.0% DMG Bonus) -> stronger grant replaces held copy.
    let stronger = manager.add_replacing_excluded(&hp, 30, 10, 30940004, 0);
    assert_eq!(stronger.removed.len(), 1);
    let upgraded = stronger.added.unwrap();
    assert_eq!(upgraded.buff.act_common_params.as_deref(), Some("790#25.0"));
}

#[test]
fn static_stats_down_outranks_layer_scaled_stats_down_in_both_directions() {
    crate::test_support::init_config();
    let hp = HpManager::default();
    let mut manager = BuffManager::default();
    manager.seed(&sonettobuf::Fight {
        version: Some(7),
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(50),
                    buff_id: Some(4150001),
                    from_uid: Some(10),
                    layer: Some(24),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-3),
                team_type: Some(2),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(60),
                    buff_id: Some(304121314),
                    from_uid: Some(10),
                    layer: Some(14),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    // Boss holds 14 stacks -> 304131314 snapshots -22.4% Mental DEF.
    let held_dynamic = manager
        .add_replacing_excluded(&hp, -3, -3, 304131314, 0)
        .added
        .unwrap();
    assert_eq!(
        held_dynamic.buff.act_common_params.as_deref(),
        Some("790#-22.400000000000002")
    );

    // Static 300404 (-20.0% Mental DEF) replaces held 304131314 (-22.4%).
    let static_grant = manager.add_replacing_excluded(&hp, 10, -3, 300404, 0);
    assert_eq!(static_grant.removed.len(), 1);
    assert_eq!(static_grant.removed[0].buff.buff_id, Some(304131314));
    assert_eq!(
        static_grant.added.as_ref().and_then(|b| b.buff.buff_id),
        Some(300404)
    );
    assert!(manager.has_buff_id(-3, 300404));
    assert!(!manager.has_buff_id(-3, 304131314));

    // Held static 300404 (-20.0%) rejects incoming 304131314 (-20.8% at 13 stacks).
    manager.update(-3, 60, Some(13), None, None).unwrap();
    let rejected = manager.add_replacing_excluded(&hp, -3, -3, 304131314, 0);
    assert!(rejected.added.is_none());
    assert!(rejected.removed.is_empty());
    assert!(manager.has_buff_id(-3, 300404));
    assert!(!manager.has_buff_id(-3, 304131314));

    // StatsUp remains unchanged: 30940004 (+60.0%) replaces static 303201411 (+20.0%).
    assert!(
        manager
            .add_replacing_excluded(&hp, 10, 10, 303201411, 0)
            .added
            .is_some()
    );
    let stats_up_upgrade = manager.add_replacing_excluded(&hp, 10, 10, 30940004, 0);
    assert_eq!(stats_up_upgrade.removed.len(), 1);
    assert_eq!(stats_up_upgrade.removed[0].buff.buff_id, Some(303201411));
    assert_eq!(
        stats_up_upgrade
            .added
            .as_ref()
            .and_then(|b| b.buff.act_common_params.as_deref()),
        Some("790#60.0")
    );
}
