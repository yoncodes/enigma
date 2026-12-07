use super::*;
use crate::engine::manager::{
    buff::array::ArrayBuffOwner,
    field::{FieldCommand, FieldDefinition, FieldOperation},
};

fn deploy_poison_array(managers: &mut BattleManagers) -> ArrayBuffOwner {
    let owner = ArrayBuffOwner {
        team: 1,
        field_id: 22100003,
        caster_uid: 10,
    };
    managers
        .execute_field(FieldCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: owner.team,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: owner.field_id,
                    duration: 3,
                },
                create_uid: owner.caster_uid,
                initial_level: 0,
                thresholds: Vec::new(),
            },
        })
        .unwrap();
    owner
}

#[test]
fn opposing_poison_lock_follows_the_summons_entry_skill_and_halo() {
    let (pool, mut managers, catalog) = entry_halo_summon_fixture(7);
    let owner = deploy_poison_array(&mut managers);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        entry_halo_summon(),
        Default::default(),
    )
    .unwrap();
    let target = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::EntityEntered { target_uid, .. } => Some(*target_uid),
            _ => None,
        })
        .expect("summon enters");
    let grants: Vec<_> = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::BuffAdded(change) if change.target_uid == target => Some(change),
            _ => None,
        })
        .collect();
    let position = |buff_id| {
        grants
            .iter()
            .position(|grant| grant.buff_id == buff_id)
            .expect("entry grant")
    };
    let passive = position(109330114);
    let halo = position(109320111);
    let lock = grants
        .iter()
        .position(|grant| grant.buff_id == 30980131)
        .expect("Poison-duration lock grant");
    assert!(passive < halo && halo < lock);

    let lock = grants[lock];
    assert_eq!(lock.source_uid, owner.caster_uid);
    assert_eq!(
        managers.buff.array_buff_uids(owner).collect::<Vec<_>>(),
        [(target, lock.buff_uid)]
    );
    assert!(!managers.buff.has_buff_id(-1, 30980131));

    let repeated = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::ArrayEntry {
            target_uid: target,
        })],
    )
    .unwrap();
    assert!(repeated.events.is_empty());
    assert_eq!(
        managers.buff.array_buff_uids(owner).collect::<Vec<_>>(),
        [(target, lock.buff_uid)]
    );
}

#[test]
fn legacy_summon_does_not_inherit_the_opposing_array() {
    let (pool, mut managers, catalog) = entry_halo_summon_fixture(6);
    let owner = deploy_poison_array(&mut managers);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        entry_halo_summon(),
        Default::default(),
    )
    .unwrap();
    assert!(
        result
            .events
            .iter()
            .any(|event| matches!(event, BattleEvent::EntityEntered { .. }))
    );
    assert!(managers.buff.array_buff_uids(owner).next().is_none());
}
