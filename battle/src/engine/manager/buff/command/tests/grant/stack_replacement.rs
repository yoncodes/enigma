use super::*;

#[test]
fn pardon_blocks_only_the_control_created_by_stack_replacement() {
    crate::test_support::init_config();
    let mut manager = BuffManager::default();
    manager.seed(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    buff_id: Some(31270408),
                    uid: Some(1_001),
                    count: Some(1),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let hp = HpManager::default();
    let paralyze = || {
        BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: -2,
            target_uid: 10,
            buff_id: 4101,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };

    let first_uid = manager
        .execute(&hp, paralyze())
        .unwrap()
        .change
        .added
        .unwrap()
        .buff
        .uid
        .unwrap();
    assert!(manager.has_buff_id(10, 4101));
    assert!(manager.has_buff_id(10, 31270408));

    let plan = manager.plan(&hp, paralyze()).unwrap();
    let threshold_uid = grant_plan(&plan).uid.unwrap().uid;
    let changes = manager.commit(&hp, plan);
    assert!(matches!(
        changes.events().as_slice(),
        [BattleEvent::BuffRemoved(stack), BattleEvent::BuffRejected(daze), BattleEvent::BuffRemoved(charge)]
            if (stack.buff_id, daze.buff_id, charge.buff_id) == (4101, 4011, 31270408)
    ));
    let charge = changes
        .immunity_charge_in_causing_action(manager.catalog())
        .unwrap();
    assert!(matches!(
        charge.lifecycle_transitions.as_slice(),
        [BuffLifecycleTransition::Removed(removed)] if removed.buff.uid == Some(1_001)
    ));
    let result = changes.change;
    let rejected = result.rejected.unwrap();
    assert_eq!(
        rejected.reason,
        BuffRejection::TimedImmunity {
            buff_id: 31270408,
            carrier_uid: 1_001,
            act: DefinitionKey::new(1069, "ImmunityTimes"),
        }
    );
    assert_eq!(rejected.buff.buff_id, Some(4011));
    assert_eq!(rejected.buff.from_uid, Some(-2));
    assert_eq!(rejected.buff.uid, Some(threshold_uid + 1));
    assert_eq!(result.removed[0].buff.uid, Some(first_uid));
    assert!(result.added.is_none());
    assert_eq!(
        result
            .removed
            .iter()
            .filter_map(|entry| entry.buff.buff_id)
            .collect::<Vec<_>>(),
        [4101, 31270408],
    );
    assert!(!manager.has_buff_id(10, 4101));
    assert!(!manager.has_buff_id(10, 4011));
    assert!(!manager.has_buff_id(10, 31270408));

    manager.execute(&hp, paralyze()).unwrap();
    let replacement = manager.execute(&hp, paralyze()).unwrap().change;
    assert_eq!(replacement.added.unwrap().buff.buff_id, Some(4011));
    assert!(manager.has_buff_id(10, 4011));
}
