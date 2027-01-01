use super::*;
use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};

const ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Behavior,
    key: DefinitionKey::new(40009, "AddSummoned"),
};

#[test]
fn commands_commit_add_level_and_remove_through_one_owner() {
    let mut summons = SummonManager::default();
    let added = summons
        .execute_command(SummonCommand {
            origin: ORIGIN,
            owner_uid: 10,
            summoned_id: 150011,
            operation: SummonOperation::Add {
                target_uid: 10,
                count: 1,
                level: 1,
            },
        })
        .unwrap();
    assert_eq!(added.after.unwrap().level, 1);
    assert_eq!(added.events().len(), 1);

    summons
        .execute_command(SummonCommand {
            origin: ORIGIN,
            owner_uid: 10,
            summoned_id: 150011,
            operation: SummonOperation::AddLevel { delta: 1 },
        })
        .unwrap();
    assert_eq!(summons.get(10, 150011).unwrap().level, 2);

    summons
        .execute_command(SummonCommand {
            origin: ORIGIN,
            owner_uid: 10,
            summoned_id: 150011,
            operation: SummonOperation::Remove { level: 0, count: 0 },
        })
        .unwrap();
    assert!(summons.get(10, 150011).is_none());
}

#[test]
fn summon_keeps_level_until_removed() {
    let mut summons = SummonManager::default();
    assert_eq!(summons.add(10, 10, 150011, 1, 1)[0].uid, 2);
    assert_eq!(summons.count(10, 150011, 1), 1);
    assert_eq!(summons.add_level(10, 150011, 1).unwrap().level, 2);
    assert_eq!(summons.change_level(10, 150011, 4).unwrap().level, 4);
    assert!(summons.remove(10, 150011, 0));
    assert!(summons.add_level(10, 150011, 1).is_none());
}

#[test]
fn multi_instance_summons_track_independent_uids_levels_and_filtered_removals() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let mut summons = SummonManager::default();

    let first = summons
        .execute_command_with_catalog(
            Some(catalog),
            SummonCommand {
                origin: ORIGIN,
                owner_uid: -2,
                summoned_id: 15001,
                operation: SummonOperation::Add {
                    target_uid: -2,
                    count: 1,
                    level: 1,
                },
            },
        )
        .unwrap();
    assert_eq!(first.applied.len(), 1);
    assert_eq!((first.applied[0].uid, first.applied[0].level), (2, 1));

    let grow1 = summons
        .execute_command_with_catalog(
            Some(catalog),
            SummonCommand {
                origin: ORIGIN,
                owner_uid: -2,
                summoned_id: 15001,
                operation: SummonOperation::AddLevel { delta: 1 },
            },
        )
        .unwrap();
    assert_eq!(grow1.applied.len(), 1);
    assert_eq!((grow1.applied[0].uid, grow1.applied[0].level), (2, 2));

    let second = summons
        .execute_command_with_catalog(
            Some(catalog),
            SummonCommand {
                origin: ORIGIN,
                owner_uid: -2,
                summoned_id: 15001,
                operation: SummonOperation::Add {
                    target_uid: -2,
                    count: 1,
                    level: 1,
                },
            },
        )
        .unwrap();
    assert_eq!(second.applied.len(), 1);
    assert_eq!((second.applied[0].uid, second.applied[0].level), (3, 1));

    let capped = summons
        .execute_command_with_catalog(
            Some(catalog),
            SummonCommand {
                origin: ORIGIN,
                owner_uid: -2,
                summoned_id: 15001,
                operation: SummonOperation::Add {
                    target_uid: -2,
                    count: 1,
                    level: 1,
                },
            },
        )
        .unwrap();
    assert!(capped.applied.is_empty());
    assert_eq!(summons.count(-2, 15001, 0), 2);

    for _ in 0..2 {
        summons
            .execute_command_with_catalog(
                Some(catalog),
                SummonCommand {
                    origin: ORIGIN,
                    owner_uid: -2,
                    summoned_id: 15001,
                    operation: SummonOperation::AddLevel { delta: 1 },
                },
            )
            .unwrap();
    }
    assert_eq!(summons.count(-2, 15001, 4), 1);
    assert_eq!(summons.count(-2, 15001, 3), 1);

    let removed = summons
        .execute_command_with_catalog(
            Some(catalog),
            SummonCommand {
                origin: ORIGIN,
                owner_uid: -2,
                summoned_id: 15001,
                operation: SummonOperation::Remove { level: 4, count: 1 },
            },
        )
        .unwrap();
    assert_eq!(removed.applied.len(), 1);
    assert_eq!((removed.applied[0].uid, removed.applied[0].level), (2, 4));
    assert_eq!(summons.count(-2, 15001, 4), 0);
    assert_eq!(summons.count(-2, 15001, 3), 1);

    let third = summons
        .execute_command_with_catalog(
            Some(catalog),
            SummonCommand {
                origin: ORIGIN,
                owner_uid: -2,
                summoned_id: 15001,
                operation: SummonOperation::Add {
                    target_uid: -2,
                    count: 1,
                    level: 1,
                },
            },
        )
        .unwrap();
    assert_eq!(third.applied.len(), 1);
    assert_eq!((third.applied[0].uid, third.applied[0].level), (4, 1));
}

#[test]
fn level_sweeps_touch_only_present_instances_and_preserve_unrelated_owners() {
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let mut summons = SummonManager::default();
    summons.add(10, 10, 150013, 1, 2);
    summons.add(20, 20, 150023, 1, 2);
    for operation in [
        SummonOperation::ChangeLevel { level: 3 },
        SummonOperation::AddLevel { delta: 1 },
    ] {
        for id in [150013, 150023] {
            let change = summons
                .execute_command_with_catalog(
                    Some(catalog),
                    SummonCommand {
                        origin: ORIGIN,
                        owner_uid: 10,
                        summoned_id: id,
                        operation,
                    },
                )
                .unwrap();
            let count = usize::from(id == 150013);
            assert_eq!(change.applied.len(), count);
            assert_eq!(change.events().len(), count);
        }
    }
    assert_eq!(summons.get(10, 150013).unwrap().level, 4);
    assert_eq!(summons.get(20, 150023).unwrap().level, 2);
    assert!(summons.get(10, 150023).is_none());
    let absent = SummonCommand {
        origin: ORIGIN,
        owner_uid: 10,
        summoned_id: 150023,
        operation: SummonOperation::Remove { level: 4, count: 1 },
    };
    assert_eq!(
        summons.execute_command(absent),
        Err(SummonCommandError::MissingSummon)
    );
    assert_eq!(
        summons.execute_command(SummonCommand {
            summoned_id: i32::MAX,
            operation: SummonOperation::AddLevel { delta: 1 },
            ..absent
        }),
        Err(SummonCommandError::MissingSummon)
    );
}

#[test]
fn equal_lane_skills_follow_the_live_summon_uid_order() {
    let db = crate::test_support::game_data();
    for (first, second) in [(15001, 15002), (15002, 15001)] {
        let mut summons = SummonManager::default();
        summons.add(10, 10, first, 1, 1);
        summons.add(10, 10, second, 1, 1);
        let expected =
            [first, second].map(|id| (10, crate::catalog::summoned_unique_skills(db, id)[0]));
        assert_eq!(summons.active_unique_skills(db), expected);
        assert!(summons.remove(10, first, 1));
        summons.add(10, 10, first, 1, 1);
        assert_eq!(summons.active_unique_skills(db), [expected[1], expected[0]]);
    }
}

#[test]
fn active_unique_skills_use_the_selected_catalog_and_summon_order() {
    crate::test_support::init_config();
    let game_data = crate::test_support::game_data();
    let catalog = crate::catalog::BattleCatalog::new(game_data);
    let mut summons = SummonManager::default();
    summons.add(20, 20, 15_001, 1, 1);
    summons.add(10, 10, 15_001, 1, 1);
    summons.add(10, 10, 150_011, 1, 1);
    let expected = vec![(10, 307_401_711), (10, 30_740_171), (20, 30_740_171)];

    assert_eq!(summons.active_unique_skills(game_data), expected);
    assert_eq!(
        summons.skill_owners(|summoned_id| catalog.summoned_unique_skills(summoned_id)),
        expected
    );
}

#[test]
fn mushroom_group_capacity_is_shared_across_species_and_isolated_by_owner_and_group() {
    let db = crate::test_support::game_data();
    let catalog = crate::catalog::BattleCatalog::new(db);
    let ids = db
        .summoned
        .iter()
        .filter(|row| row.group == 3074 && row.level == 1)
        .map(|row| row.id)
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 14);
    for &first in &ids {
        for &second in &ids {
            let mut summons = SummonManager::default();
            let plant = |owner, species, count| SummonCommand {
                origin: ORIGIN,
                owner_uid: owner,
                summoned_id: species,
                operation: SummonOperation::Add {
                    target_uid: owner,
                    count,
                    level: 1,
                },
            };
            let mut add = |owner, species, count| {
                summons
                    .execute_command_with_catalog(Some(catalog), plant(owner, species, count))
                    .unwrap()
            };
            assert_eq!(add(10, first, 1).applied.len(), 1);
            let partial = add(10, second, 2);
            assert_eq!(partial.applied.len(), 1, "{first} + {second}");
            assert_eq!(partial.applied[0].uid, 3);
            let full = add(10, first, 1);
            assert!(full.applied.is_empty() && full.events().is_empty());
            assert_eq!(add(10, 316301311, 1).applied[0].uid, 4);
            assert_eq!(add(-1, first, 2).applied.len(), 2);
            assert!(summons.remove(10, first, 1));
            let next = summons
                .execute_command_with_catalog(Some(catalog), plant(10, second, 2))
                .unwrap();
            assert_eq!(next.applied.len(), 1);
            assert_eq!(next.applied[0].uid, 7);
        }
    }
}
