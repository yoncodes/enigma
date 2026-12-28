use super::*;

#[test]
fn rejects_unknown_and_ambiguous_include_policy() {
    assert_eq!(
        validate_include_entries(100, true, &[(99, 0)]),
        Err(BuffPolicyError::UnknownIncludeType {
            buff_id: 100,
            include_type: 99,
        })
    );
    assert_eq!(
        validate_include_entries(100, true, &[(10, 3), (11, 2)]),
        Err(BuffPolicyError::AmbiguousStorage(100))
    );
    assert_eq!(
        validate_include_entries(100, false, &[]),
        Err(BuffPolicyError::MalformedIncludeTypes(100))
    );
}

#[test]
fn reports_only_include_entries_without_runtime_semantics() {
    crate::test_support::init_config();
    let game = crate::test_support::game_data();

    assert_eq!(
        BuffPolicy::configured(game, 6200501),
        BuffPolicy::try_for_buff_id(6200501)
    );
    assert_eq!(
        BuffPolicy::configured(game, -1),
        Err(BuffPolicyError::MissingDefinition(-1))
    );

    assert!(
        BuffPolicy::try_for_buff_id(31170002)
            .unwrap()
            .unresolved_include_entries
            .is_empty()
    );
    let proven_shield_family = BuffPolicy::try_for_buff_id(31170002).unwrap();
    assert_eq!(
        proven_shield_family.match_existing,
        ExistingBuffMatch::SameIdAndDuration
    );
    let shared_type = BuffPolicy::try_for_buff_id(400301).unwrap();
    assert!(shared_type.unresolved_include_entries.is_empty());
    assert_eq!(
        shared_type.match_existing,
        ExistingBuffMatch::SharedTypeFamily
    );
    let exclusive_state = BuffPolicy::try_for_buff_id(500101).unwrap();
    assert!(exclusive_state.unresolved_include_entries.is_empty());
    assert_eq!(
        exclusive_state.match_existing,
        ExistingBuffMatch::SharedTypeFamily
    );
    assert_eq!(
        exclusive_state.on_duplicate,
        DuplicateGrant::ReplaceIfLongerDuration
    );
    assert!(
        BuffPolicy::try_for_buff_id(31050145)
            .unwrap()
            .unresolved_include_entries
            .is_empty()
    );
    let same_type_capacity = BuffPolicy::try_for_buff_id(6200501).unwrap();
    assert!(same_type_capacity.unresolved_include_entries.is_empty());
    assert_eq!(same_type_capacity.same_type_capacity, Some(10));
    let beryl_count = BuffPolicy::try_for_buff_id(31130123).unwrap();
    assert!(beryl_count.unresolved_include_entries.is_empty());
    assert_eq!(beryl_count.storage, BuffStorage::Counted);
    assert_eq!(
        BuffPolicy::try_for_buff_id(31080111)
            .unwrap()
            .uid
            .normal_reservations_before_reapply,
        0
    );
    let tower_power = BuffPolicy::try_for_buff_id(130100112).unwrap();
    assert!(tower_power.unresolved_include_entries.is_empty());
    assert_eq!(tower_power.storage, BuffStorage::SeparateCopies);
    assert_eq!(
        tower_power.shared_group_capacity,
        Some(SharedGroupCapacity {
            group_id: 10,
            max_instances: 4,
        })
    );
    assert_eq!(
        BuffPolicy::try_for_buff_id(30950113)
            .unwrap()
            .uid
            .normal_reservations_after_first_apply,
        0
    );
}

#[test]
fn include_type_8_replaces_shorter_duration_and_discards_weaker_with_uid_commit() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        version: Some(7),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let origin = crate::engine::skill::rule::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
    };
    let grant_taunt = |managers: &mut crate::engine::manager::BattleManagers| {
        managers
            .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
                crate::engine::manager::buff::BuffGrant {
                    origin,
                    source_uid: -1,
                    target_uid: -1,
                    buff_id: 5042,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
            ))
            .unwrap()
    };

    let first = grant_taunt(&mut managers);
    let first_added = first.change.added.as_ref().unwrap();
    let first_uid = first_added.buff.uid.unwrap();
    assert_eq!(first_added.buff.duration, Some(2));

    // Reapplying duration=2 onto duration=2 discards weaker (no add/remove) while advancing Normal UID.
    let equal = grant_taunt(&mut managers);
    assert!(equal.change.added.is_none());
    assert!(equal.change.removed.is_empty());

    // After ticking duration 2 -> 1, reapplying duration=2 replaces existing with a new UID.
    managers
        .execute_buff(crate::engine::manager::buff::BuffCommand::ChangeDuration(
            crate::engine::manager::buff::BuffChangeDuration {
                origin,
                target_uid: -1,
                selector: crate::engine::manager::buff::BuffDurationSelector::Buff(
                    crate::engine::manager::buff::BuffSelector::Uid(first_uid),
                ),
                delta: -1,
            },
        ))
        .unwrap();
    let longer = grant_taunt(&mut managers);
    assert_eq!(longer.change.removed.len(), 1);
    assert_eq!(longer.change.removed[0].buff.uid, Some(first_uid));
    let longer_added = longer.change.added.as_ref().unwrap();
    let longer_uid = longer_added.buff.uid.unwrap();
    assert_eq!(longer_added.buff.duration, Some(2));
    assert_eq!(longer_uid, first_uid + 4);

    // Permanent (duringTime=0, buff 5040) beats timed (duringTime=2, buff 5042) in both directions.
    let grant_permanent = |managers: &mut crate::engine::manager::BattleManagers| {
        managers
            .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
                crate::engine::manager::buff::BuffGrant {
                    origin,
                    source_uid: -1,
                    target_uid: -1,
                    buff_id: 5040,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
            ))
            .unwrap()
    };
    let permanent_over_timed = grant_permanent(&mut managers);
    assert_eq!(permanent_over_timed.change.removed.len(), 1);
    assert_eq!(
        permanent_over_timed.change.removed[0].buff.uid,
        Some(longer_uid)
    );
    let permanent_added = permanent_over_timed.change.added.as_ref().unwrap();
    assert_eq!(permanent_added.buff.buff_id, Some(5040));
    assert_eq!(permanent_added.buff.duration, Some(0));

    let timed_over_permanent = grant_taunt(&mut managers);
    assert!(timed_over_permanent.change.added.is_none());
    assert!(timed_over_permanent.change.removed.is_empty());
}
