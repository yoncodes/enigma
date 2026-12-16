use super::*;
use crate::engine::skill::rule::DefinitionKey;
use crate::engine::{
    event::payload::ExPointChangeEvent,
    manager::buff::BuffBankExPointOverflow,
    runtime::record::{push_child, push_root},
    skill::rule::CommandOrigin,
};

fn bank_op(owner: i64, overflow: i32, capacity: i32) -> RuleOp {
    RuleOp::Command(BattleCommand::Buff(BuffCommand::BankExPointOverflow(
        BuffBankExPointOverflow {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(806, "ExPointOverflowBank"),
            },
            target_uid: owner,
            buff_uid: 20,
            overflow,
            capacity,
        },
    )))
}

fn overflow_trigger(
    source_uid: i64,
    target_uid: i64,
    requested_delta: i32,
    applied_delta: i32,
    overflow: i32,
) -> SkillOpTrigger {
    SkillOpTrigger::Event(BattleEvent::ExPointOverflow(ExPointChangeEvent {
        spent: false,
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(20002, "AddExPoint"),
        },
        source_uid,
        target_uid,
        kind: ExPointKind::Common,
        before: 5 - applied_delta,
        requested_delta,
        applied_delta,
        after: 5,
        overflow,
    }))
}

#[test]
fn only_a_self_owned_round_end_bank_releases_the_skill_frame() {
    let owner = 10;
    let round_end = FrameTrigger::Event(BattleEvent::Kind(EventKind::RoundEnd));
    let mut frames = Vec::new();
    let phase = push_root(&mut frames, FrameOwner::EventRule, round_end.clone());
    let skill = FrameOwner::Skill {
        source_uid: owner,
        target_uid: Some(owner),
        skill_id: 1,
        card_index: 0,
    };
    let phase_skill = push_child(&mut frames, &phase, skill.clone(), round_end);
    let active_skill = push_root(&mut frames, skill, FrameTrigger::Active);
    let bank = bank_op(owner, 1, 2);
    let overflow = |source, applied_delta| {
        overflow_trigger(source, owner, 1 + applied_delta, applied_delta, 1)
    };
    assert_eq!(
        storage_scope(&frames, Some(&phase_skill), &overflow(owner, 0), &bank),
        Some(phase.as_slice())
    );
    for (path, trigger) in [
        (&active_skill, overflow(owner, 0)),
        (&phase_skill, overflow(owner, 1)),
        (&phase_skill, overflow(11, 0)),
    ] {
        assert_eq!(storage_scope(&frames, Some(path), &trigger, &bank), None);
    }
}

#[test]
fn ally_action_self_overflow_hoists_under_active_parent_only_for_empty_delta() {
    let owner = 10;
    let mut frames = Vec::new();
    let active_parent = push_root(
        &mut frames,
        FrameOwner::Skill {
            source_uid: 11,
            target_uid: Some(-1),
            skill_id: 2,
            card_index: 1,
        },
        FrameTrigger::Active,
    );
    let ally_action_trigger = FrameTrigger::Event(BattleEvent::AllyAction(
        crate::engine::skill::action::ActionEvent {
            source_uid: 11,
            skill_id: 2,
            ..Default::default()
        },
    ));
    let ally_reaction = push_child(
        &mut frames,
        &active_parent,
        FrameOwner::Skill {
            source_uid: owner,
            target_uid: Some(-1),
            skill_id: 30920103,
            card_index: 0,
        },
        ally_action_trigger,
    );
    let bank = bank_op(owner, 2, 5);
    let overflow =
        |source_uid, applied_delta| overflow_trigger(source_uid, owner, 2, applied_delta, 2);

    assert_eq!(
        storage_scope(&frames, Some(&ally_reaction), &overflow(owner, 0), &bank),
        Some(active_parent.as_slice())
    );
    for trigger in [overflow(owner, 1), overflow(11, 0)] {
        assert_eq!(
            storage_scope(&frames, Some(&ally_reaction), &trigger, &bank),
            None
        );
    }
}

#[test]
fn buff_feature_self_overflow_hoists_only_on_empty_delta() {
    let owner = 10;
    let mut frames = Vec::new();
    let active_parent = push_root(
        &mut frames,
        FrameOwner::Skill {
            source_uid: owner,
            target_uid: Some(-1),
            skill_id: 310201421,
            card_index: 1,
        },
        FrameTrigger::Active,
    );
    let feature_reaction = push_child(
        &mut frames,
        &active_parent,
        FrameOwner::Skill {
            source_uid: owner,
            target_uid: Some(-1),
            skill_id: 31020151,
            card_index: 0,
        },
        FrameTrigger::Event(BattleEvent::BuffFeatureTriggered(
            crate::engine::event::payload::BuffFeatureTriggeredEvent {
                action_skill_id: 310201421,
                owner_uid: owner,
                source_uid: owner,
                target_uid: -1,
                buff_uid: 10,
                buff_id: 31020111,
                act_id: 827,
            },
        )),
    );
    let bank = bank_op(owner, 1, 5);
    let overflow = |applied_delta| overflow_trigger(owner, owner, 1, applied_delta, 1);

    assert_eq!(
        storage_scope(&frames, Some(&feature_reaction), &overflow(0), &bank),
        Some(active_parent.as_slice())
    );
    assert_eq!(
        storage_scope(&frames, Some(&feature_reaction), &overflow(1), &bank),
        None
    );
}
