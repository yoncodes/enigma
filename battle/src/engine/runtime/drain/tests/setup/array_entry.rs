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

#[test]
fn nested_combatant_summons_settle_each_entrant_after_the_cast() {
    use crate::engine::runtime::{change::BattleChange, record::FrameItem};

    let (pool, mut managers, mut catalog) = entry_halo_summon_fixture(7);
    deploy_poison_array(&mut managers);
    let mut effect = catalog.get(100).unwrap().clone();
    effect.slots.extend([
        SkillEffectSlot::new(
            ParsedBehavior::new(60008, "Summon", vec![116330100, 3]),
            TargetRequest::self_only(),
        ),
        SkillEffectSlot::new(
            ParsedBehavior::new(20002, "AddExPoint", vec![1]),
            TargetRequest::self_only(),
        ),
    ]);
    catalog.insert(effect);

    let mut frames = Vec::new();
    let parent = push_root(&mut frames, FrameOwner::EventRule, FrameTrigger::Active);
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Skill(entry_halo_summon()),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: None,
        parent_path: Some(parent),
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);
    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    let FrameItem::Child(cast) = &result.frames[0].items[0] else {
        panic!("expected the nested summon cast");
    };
    let spawns: Vec<_> = cast
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                BattleChange::Entity(change) => Some((change.entity.uid, change.entity.position)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(spawns, [(Some(-2), Some(2)), (Some(-3), Some(3))]);
    let entry_frames: Vec<_> = result.frames[0].items[1..]
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(frame) => match frame.owner {
                FrameOwner::Skill {
                    source_uid,
                    skill_id,
                    ..
                } => Some((source_uid, skill_id)),
                FrameOwner::BuffRule { .. } => Some((0, 0)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(
        entry_frames,
        [
            (-2, 109320245),
            (-2, 109330114),
            (0, 0),
            (-3, 109320245),
            (-3, 109330114),
            (0, 0),
        ]
    );
    let settlements: Vec<_> = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::ExPointChanged(change) if change.target_uid == -1 => Some((-1, 0)),
            BattleEvent::EntityEntered { target_uid, .. } => Some((*target_uid, 0)),
            BattleEvent::BuffAdded(change) => Some((change.target_uid, change.buff_id)),
            _ => None,
        })
        .collect();
    assert_eq!(
        settlements,
        [
            (-1, 0),
            (-2, 0),
            (-2, 109320106),
            (-2, 109330114),
            (-2, 109320111),
            (-2, 30980131),
            (-3, 0),
            (-3, 109320106),
            (-3, 109330114),
            (-3, 109320111),
            (-3, 30980131),
        ]
    );
}
