use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    manager::BattleManagers,
    skill::{behavior, target::TargetPool},
};

#[test]
fn status_extension_updates_existing_negative_status_duration() {
    crate::test_support::init_config();
    let buff = |uid, buff_id, duration| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        duration,
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    buffs: vec![
                        buff(1, 304, None),
                        buff(2, 31090131, Some(1)),
                        buff(3, 4021, Some(1)),
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    buffs: vec![buff(4, 31090131, Some(1))],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::new(20017, "AddBuffRound2", vec![6, 1]);
    let definition = behavior::registry::find(&behavior).unwrap();
    assert!((definition.references)(&behavior).buffs.is_empty());
    let ops = behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 1252012,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut Default::default(),
            modifiers: &mut Default::default(),
            target: &mut Default::default(),
        },
        &behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Buff(command))] = ops.as_slice() else {
        panic!("expected a single buff command");
    };
    let changes = managers.execute_buff(command.clone()).unwrap();
    assert!(changes.change.added.is_none());
    assert!(changes.change.removed.is_empty());
    let updated = changes
        .change
        .refreshed
        .iter()
        .map(|change| (change.after.uid, change.after.duration))
        .collect::<Vec<_>>();
    assert_eq!(updated, [(Some(1), Some(1)), (Some(2), Some(2))]);
    for (target, uid) in [(-1, 3), (-2, 4)] {
        assert_eq!(
            managers.buff.snapshot(target, uid).unwrap().duration,
            Some(1)
        );
    }
}
