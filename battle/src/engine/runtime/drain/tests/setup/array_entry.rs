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
            ParsedBehavior::new(1, "AddBuff", vec![401301]),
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
            BattleEvent::EntityEntered { target_uid, .. } => Some((*target_uid, 0)),
            BattleEvent::BuffAdded(change) => Some((change.target_uid, change.buff_id)),
            _ => None,
        })
        .collect();
    assert_eq!(
        settlements,
        [
            (-1, 401301),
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

#[test]
fn round_end_transmission_summons_both_combatants_in_one_cast() {
    use crate::engine::{
        fight::rules::OwnedBattleSkill,
        runtime::record::{FrameItem, SemanticFrame},
    };

    fn child(item: &FrameItem) -> Option<&SemanticFrame> {
        match item {
            FrameItem::Child(frame) => Some(frame),
            _ => None,
        }
    }

    let (pool, mut managers, mut catalog) = entry_halo_summon_fixture(7);
    let skill_id = 116330031;
    let configured = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], []);
    let mut effect = configured.get(skill_id).unwrap().clone();
    let mut other_event = SkillEffectSlot::new(
        ParsedBehavior::new(20002, "AddExPoint", vec![1]),
        TargetRequest::self_only(),
    );
    let opcode = 301;
    let kind = crate::engine::skill::condition::registry::parse(opcode, "None", &[]).unwrap();
    other_event.conditions.push(ParsedCondition {
        opcode,
        type_name: "None".to_owned(),
        kind,
        raw_args: Vec::new(),
    });
    other_event.compiled_route =
        ConditionRoute::compile(&other_event.conditions, Default::default());
    effect.slots.insert(1, other_event);
    catalog.insert(effect);
    managers.battle_rule.extend_owned_skills([OwnedBattleSkill {
        owner_uid: -1,
        skill_id,
    }]);

    let result = run_settlement_tail(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[-1],
        [],
    )
    .unwrap();

    let spawns: Vec<Vec<_>> = result
        .frames
        .iter()
        .flat_map(|root| root.items.iter().filter_map(child))
        .flat_map(|wrapper| wrapper.items.iter().filter_map(child))
        .filter(
            |cast| matches!(cast.owner, FrameOwner::Skill { skill_id: id, .. } if id == skill_id),
        )
        .map(|cast| {
            cast.items
                .iter()
                .filter_map(|item| match item {
                    FrameItem::Change(change) => match change.as_ref() {
                        BattleChange::Entity(change) => change.entity.uid,
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        })
        .collect();
    assert_eq!(spawns, [vec![-2, -3]]);
    assert!(!result.events.iter().any(|event| matches!(
        event,
        BattleEvent::ExPointChanged(change) if change.target_uid == -1
    )));
}

#[test]
fn reactive_combatant_summon_places_enter_fight_reactions_as_siblings_of_the_summon_cast() {
    use crate::engine::{
        runtime::{change::BattleChange, record::FrameItem},
        skill::action::{SkillActionEvent, SkillExecutionMode, SkillPhase},
    };

    let (pool, mut managers, mut catalog) = entry_halo_summon_fixture(7);
    deploy_poison_array(&mut managers);
    let mut effect = catalog.get(100).unwrap().clone();
    effect.slots.extend([
        SkillEffectSlot::new(
            ParsedBehavior::new(60008, "Summon", vec![116330100, 3]),
            TargetRequest::self_only(),
        ),
        SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![401301]),
            TargetRequest::self_only(),
        ),
    ]);
    catalog.insert(effect);

    let mut frames = Vec::new();
    let parent_action = push_root(
        &mut frames,
        FrameOwner::Skill {
            source_uid: -1,
            skill_id: 200,
            card_index: 1,
            target_uid: Some(10),
        },
        FrameTrigger::Active,
    );
    let trigger_event = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: -1,
        card_index: 1,
        target_uid: 10,
        skill_id: 200,
        is_attack: false,
        target_uids: vec![10],
        attacked_target_uids: Vec::new(),
        phase: SkillPhase::AfterHit,
        skill_slot: 0,
        rank: 1,
        skill_type: 0,
        effect_tag: 0,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 0,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Skill(entry_halo_summon()),
        trigger: SkillOpTrigger::Event(trigger_event),
        skill_execution: None,
        frame_path: None,
        parent_path: Some(parent_action),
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

    // No EnterFight frames leak out to the root past the parent active action.
    assert_eq!(result.frames.len(), 1);
    let FrameItem::Child(cast) = &result.frames[0].items[0] else {
        panic!("expected the reactive summon cast inside the active skill frame");
    };
    let spawns: Vec<_> = cast
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                BattleChange::Entity(change) => Some(change.entity.uid),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(spawns, [Some(-2), Some(-3)]);

    let sibling_frames: Vec<_> = result.frames[0].items[1..]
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
        sibling_frames,
        [
            (-2, 109320245),
            (-2, 109330114),
            (0, 0),
            (-3, 109320245),
            (-3, 109330114),
            (0, 0),
        ]
    );
}
