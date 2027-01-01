use super::*;
use crate::engine::skill::condition::extra::ExtraSkillKind;

#[test]
fn invocation_keeps_runtime_target_and_action_kind() {
    let invocation = SkillInvocation {
        plan: SkillRequest {
            source_uid: 10,
            skill_id: 20,
        },
        card_index: 4,
        additional_moxie: 0,
        moxie_spent: 0,
        paid_ultimate: None,
        action_payment: None,
        condition_key: Some(DefinitionKey::new(30, "TestCondition")),
        passive_source: Default::default(),
        reaction_multiplicity_key: None,
        condition_slots: ConditionSlots::One(2),
        reaction_batch_id: None,
        reaction_occurrence: 0,
        reaction_action_path: None,
        phase: Some(SkillPhase::AfterDamage),
        target: SkillTarget::Explicit(-1),
        requires_live_pair: false,
        frame_target: None,
        extra_skill_kind: Some(ExtraSkillKind::FollowUp),
        target_observed_extra_action: None,
        rate_modifier: None,
        channel_rate_buff: None,
        trigger: SkillTrigger::Explicit(30),
        mode: SkillExecutionMode::Nested,
        converted_incantation: false,
        start: SkillStart::Immediate,
        release_progress: None,
        refund_rule_progress: None,
        action_hand_settlement: None,
        card_enchants: Vec::new(),
        red_or_blue_counts: RedOrBlueCounts::default(),
        recorded_skill: None,
        round_cap: None,
        target_hp_below_permille: None,
    };

    assert_eq!(invocation.target, SkillTarget::Explicit(-1));
    assert_eq!(
        invocation.condition_key,
        Some(DefinitionKey::new(30, "TestCondition"))
    );
    assert_eq!(invocation.card_index, 4);
    assert_eq!(invocation.condition_slots, ConditionSlots::One(2));
    assert_eq!(invocation.phase, Some(SkillPhase::AfterDamage));
    assert_eq!(invocation.extra_skill_kind.unwrap().id(), 2);
    assert_eq!(invocation.trigger, SkillTrigger::Explicit(30));
}

#[test]
fn plain_configured_skill_does_not_inherit_runtime_context() {
    let invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 20,
    }
    .into();

    assert_eq!(invocation.target, SkillTarget::Configured);
    assert_eq!(invocation.trigger, SkillTrigger::None);
}
