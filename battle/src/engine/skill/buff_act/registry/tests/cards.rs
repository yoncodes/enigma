use super::*;

#[test]
fn sovereign_card_generation_has_an_exact_runtime_route() {
    let definition = find(1133, "UnnamedAddSpCard").expect("special-card generation rule");
    assert!(definition.validate_arguments(None, &[31472131, 9, 31470001, 4], None));
    assert_eq!(
        runtime_event(1133, "UnnamedAddSpCard", 105),
        Some(EventKind::RoundStartCard)
    );
    assert!(definition.completion_gap.is_some());
    assert!(definition.runtime.execution.handler.is_some());
    for args in [
        &[31472131, 9, 31470001][..],
        &[31472131, 0, 31470001, 4],
        &[31472131, 9, 31470001, 0],
    ] {
        assert!(!definition.validate_arguments(None, args, None));
    }
    assert!(find(1133, "AddSpTempCard").is_none());
}

#[test]
fn card_level_add_keeps_exact_arguments_and_round_start_subscription() {
    let definition = find(701, "CardLevelAdd").expect("CardLevelAdd must be registered exactly");
    assert_eq!(definition.kind, BuffActKind::CardLevelAdd);
    assert_eq!(
        runtime_event(701, "CardLevelAdd", 102),
        Some(EventKind::RoundStart)
    );
    assert!(subscribes_to_event(
        701,
        "CardLevelAdd",
        102,
        EventKind::RoundStart
    ));
    assert!(!subscribes_to_event(
        701,
        "CardLevelAdd",
        102,
        EventKind::RoundEnd
    ));
    assert!(find(701, "CardLevelChange").is_none());
    assert!(find(50011, "CardLevelAdd").is_none());

    let supports = definition
        .supports
        .expect("CardLevelAdd validates arguments");
    for args in [[1], [2], [9]] {
        assert!(supports(&args));
        assert!(has_destination(701, "CardLevelAdd", &args));
    }
    for args in [
        &[][..],
        &[0][..],
        &[3][..],
        &[1, 1][..],
        &[2, 0][..],
        &[9, 1][..],
    ] {
        assert!(!supports(args));
        assert!(!has_destination(701, "CardLevelAdd", args));
    }

    let wire = definition.wire.expect("CardLevelAdd has an add marker");
    assert_eq!(
        wire.markers(super::super::super::wire::WirePhase::Add),
        &[sonettobuf::effect_type_enum::EffectType::Cardleveladd as i32]
    );
    assert!(
        wire.markers(super::super::super::wire::WirePhase::Static)
            .is_empty()
    );
    assert!(
        wire.markers(super::super::super::wire::WirePhase::Refresh)
            .is_empty()
    );
}

#[test]
fn emitter_card_allocation_is_an_exact_state_consumer() {
    let definition = find(879, "EmitterCardAllocateChange").unwrap();
    let args = [1, 300, 1, 2];

    assert_eq!(definition.kind, BuffActKind::EmitterCardAllocateChange);
    assert!(definition.state.consumer);
    assert!(!definition.runtime.subscription.effect_time_subscription);
    assert_eq!(
        destination(None, 879, "EmitterCardAllocateChange", &args, None),
        Some(BuffActDestination::StateConsumer)
    );
    assert!(has_destination(879, "EmitterCardAllocateChange", &args));
    assert_eq!(runtime_event(879, "EmitterCardAllocateChange", 105), None);
    assert!(!subscribes_to_event(
        879,
        "EmitterCardAllocateChange",
        105,
        EventKind::RoundStartCard
    ));
}

#[test]
fn hedone_counter_keeps_its_exact_hit_and_round_routes() {
    let definition = find(1158, "HedoneHurtCounter").unwrap();

    assert_eq!(definition.kind, BuffActKind::HedoneHurtCounter);
    assert_eq!(definition.state.lifecycle.initial, None);
    assert_eq!(
        definition.setup.routes,
        &[
            (SetupStage::EnterBattleStatic, 0),
            (
                SetupStage::AfterRoundStart,
                crate::engine::skill::rule::setup_priority::AFTER_ROUND_START_SETTLEMENT,
            ),
        ]
    );
    assert_eq!(
        definition.setup_frame(SetupStage::EnterBattleStatic, 0),
        (SetupFrameScope::SideSubscriberFrame, 0)
    );
    assert_eq!(
        definition.setup_frame(
            SetupStage::AfterRoundStart,
            crate::engine::skill::rule::setup_priority::AFTER_ROUND_START_SETTLEMENT,
        ),
        (SetupFrameScope::SideSubscriberFrame, 0)
    );
    let wire = definition.wire.unwrap();
    assert_eq!(
        wire.markers(super::super::super::wire::WirePhase::Add),
        &[sonettobuf::effect_type_enum::EffectType::None as i32]
    );
    assert!(
        wire.markers(super::super::super::wire::WirePhase::Static)
            .is_empty()
    );
    assert!(
        wire.markers(super::super::super::wire::WirePhase::Refresh)
            .is_empty()
    );
    assert!(definition.state.consumer);
    assert!(subscribes_to_event(
        1158,
        "HedoneHurtCounter",
        0,
        EventKind::TargetAttacked
    ));
    assert_eq!(
        definition.runtime.schedule.publication,
        crate::engine::event::subscription::PublicationPhase::BeforePublish
    );
    assert!(!subscribes_to_event(
        1158,
        "HedoneHurtCounter",
        0,
        EventKind::RoundEndAfterFinalSettlement
    ));
    assert!(has_destination(
        1158,
        "HedoneHurtCounter",
        &[100, 31560121, 100, 4]
    ));
    assert!(!has_destination(
        1158,
        "HedoneHurtCounter",
        &[100, 31560121, 100]
    ));
    assert!(find(1158, "FoundationCounter").is_none());
}

#[test]
fn hedone_card_marks_only_its_add() {
    let definition = find(1159, "HedoneCard").unwrap();
    let wire = definition.wire.unwrap();

    assert_eq!(definition.kind, BuffActKind::HedoneCard);
    assert_eq!(
        wire.markers(super::super::super::wire::WirePhase::Add),
        &[sonettobuf::effect_type_enum::EffectType::None as i32]
    );
    assert!(
        wire.markers(super::super::super::wire::WirePhase::Static)
            .is_empty()
    );
    assert!(
        wire.markers(super::super::super::wire::WirePhase::Refresh)
            .is_empty()
    );
}

#[test]
fn card_blocking_is_declared_only_by_the_control_acts() {
    let mut blocking: Vec<_> = definitions()
        .filter_map(|definition| {
            definition
                .state
                .restrictions
                .card_block
                .map(|rule| (definition.key.opcode, rule))
        })
        .collect();
    blocking.sort_unstable_by_key(|(opcode, _)| *opcode);
    assert_eq!(
        blocking,
        [
            (401, CardBlock::Every),
            (402, CardBlock::Every),
            (403, CardBlock::Every),
            (404, CardBlock::Every),
            (405, CardBlock::Disarm),
            (406, CardBlock::Forbid),
            (407, CardBlock::Ultimate),
            (408, CardBlock::SpecifiedEffects),
            (731, CardBlock::Every),
            (836, CardBlock::Every),
            (837, CardBlock::Every),
            (842, CardBlock::Every),
        ]
    );
    assert!(CardBlock::Ultimate.blocks(0, true));
    assert!(!CardBlock::Ultimate.blocks(0, false));
}

#[test]
fn passive_and_ex_skill_blocking_are_declared_by_their_own_acts() {
    let declared = |flag: fn(&BuffActDefinition) -> bool| {
        definitions()
            .filter(|definition| flag(definition))
            .map(|definition| definition.key)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        declared(|definition| definition.state.restrictions.blocks_passive_rules),
        [DefinitionKey::new(706, "PassiveSkillInvalid")]
    );
    assert_eq!(
        declared(|definition| definition.state.restrictions.blocks_ex_skill_gain),
        [DefinitionKey::new(722, "CantGetExskill")]
    );
}

#[test]
fn grant_policies_are_declared_by_their_own_acts() {
    let declared = |field: fn(&BuffActDefinition) -> bool| {
        let mut opcodes = definitions()
            .filter(|definition| field(definition))
            .map(|definition| definition.key.opcode)
            .collect::<Vec<_>>();
        opcodes.sort_unstable();
        opcodes
    };
    assert_eq!(
        declared(|definition| definition.state.lifecycle.reapply_uid_reservations == 1),
        [10005]
    );
    assert_eq!(
        declared(|definition| definition.state.lifecycle.timed_apply_uid_reservations == 1),
        [511]
    );
    assert_eq!(
        declared(|definition| definition.state.lifecycle.grant_params.is_some()),
        [770]
    );
    assert_eq!(
        declared(|definition| definition.state.lifecycle.initial_common_params == Some("0")),
        [770, 806, 1002, 1003, 1004]
    );
    assert_eq!(
        declared(|definition| definition.state.lifecycle.initial_common_params == Some("1,0,0")),
        [10000]
    );
}

#[test]
fn outside_round_start_frame_buff_acts_match_registry() {
    let settling = crate::engine::skill::buff_act::registry::definitions()
        .filter(|definition| {
            definition.runtime.schedule.round_start.recurring
                == RecurringRoundStart::OutsideRoundStartFrame
        })
        .map(|definition| definition.key)
        .collect::<Vec<_>>();
    assert_eq!(
        settling,
        [
            crate::engine::skill::rule::DefinitionKey::new(201, "Cure"),
            crate::engine::skill::rule::DefinitionKey::new(1107, "EnemyExitNumAddBuff"),
        ]
    );
}

#[test]
fn only_be_attacked_attr_calculation_charges_on_a_defeating_hit() {
    let charging = crate::engine::skill::buff_act::registry::definitions()
        .filter(|definition| definition.state.hooks.defeating_hit_charge.is_some())
        .map(|definition| definition.key)
        .collect::<Vec<_>>();
    assert_eq!(
        charging,
        [crate::engine::skill::rule::DefinitionKey::new(
            112,
            "AttrOnlyCalDamageBeAttacked"
        )]
    );
}

#[test]
fn opening_round_start_lane_resolution_matches_registry_semantics() {
    assert_eq!(
        OpeningRoundStart::Standard.lane_for(None),
        Some(OpeningRoundStartLane::BeforeSettlement)
    );
    assert_eq!(
        OpeningRoundStart::BeforeSettlementAt(103).lane_for(Some(103)),
        Some(OpeningRoundStartLane::HealthSettlement)
    );
    assert_eq!(
        OpeningRoundStart::BeforeSettlementAt(103).lane_for(Some(102)),
        Some(OpeningRoundStartLane::BeforeSettlement)
    );
    assert_eq!(
        OpeningRoundStart::BeforeSettlementAt(103).lane_for(None),
        Some(OpeningRoundStartLane::BeforeSettlement)
    );
    assert_eq!(
        OpeningRoundStart::BeforeSkills.lane_for(Some(102)),
        Some(OpeningRoundStartLane::BeforeSkills)
    );
    assert_eq!(OpeningRoundStart::LaterRoundsOnly.lane_for(Some(102)), None);
}

#[test]
fn round_start_schedule_routes_lanes_for_scheduled_buff_acts() {
    use crate::engine::event::dispatcher::{ReactionLane, RoundStartBuffLane};
    use crate::engine::event::subscription::ReactionTiming;

    let before = ReactionLane::RoundStart(RoundStartBuffLane::BeforeReactionDuration);
    let before_channel = ReactionLane::RoundStart(RoundStartBuffLane::BeforeChannelResolution);
    let after = ReactionLane::RoundStart(RoundStartBuffLane::AfterReactionDuration);
    let channel = ReactionLane::RoundStart(RoundStartBuffLane::ChannelResolution);
    let all_before = ReactionLane::RoundStart(RoundStartBuffLane::AllBeforeSettlement);

    assert!(!before.accepts_buff_act(
        1003,
        "SpecialCountContinueChannelBuff",
        Some(104),
        ReactionTiming::Immediate
    ));
    assert!(before_channel.accepts_buff_act(
        1003,
        "SpecialCountContinueChannelBuff",
        Some(104),
        ReactionTiming::Immediate
    ));
    assert!(after.accepts_buff_act(
        1003,
        "SpecialCountContinueChannelBuff",
        Some(104),
        ReactionTiming::Immediate
    ));
    assert!(!channel.accepts_buff_act(
        1003,
        "SpecialCountContinueChannelBuff",
        Some(104),
        ReactionTiming::Immediate
    ));
    assert!(!before.accepts_buff_act(731, "CastChannel", Some(1041), ReactionTiming::Immediate));
    assert!(!before_channel.accepts_buff_act(
        731,
        "CastChannel",
        Some(1041),
        ReactionTiming::Immediate
    ));
    assert!(!after.accepts_buff_act(731, "CastChannel", Some(1041), ReactionTiming::Immediate));
    assert!(channel.accepts_buff_act(731, "CastChannel", Some(1041), ReactionTiming::Immediate));
    assert!(all_before.accepts_buff_act(731, "CastChannel", Some(1041), ReactionTiming::Immediate));
    assert!(all_before.accepts_buff_act(
        1003,
        "SpecialCountContinueChannelBuff",
        Some(104),
        ReactionTiming::Immediate
    ));
    assert!(before.accepts_buff_act(201, "Cure", Some(102), ReactionTiming::Immediate));
    assert!(!after.accepts_buff_act(201, "Cure", Some(102), ReactionTiming::Immediate));
    assert!(
        !ReactionLane::Opening(OpeningRoundStartLane::BeforeSettlement).accepts_buff_act(
            201,
            "Cure",
            Some(102),
            ReactionTiming::Immediate
        )
    );
    assert!(
        ReactionLane::Opening(OpeningRoundStartLane::HealthSettlement).accepts_buff_act(
            1042,
            "Raspberry",
            Some(103),
            ReactionTiming::Immediate
        )
    );
    assert!(
        ReactionLane::Opening(OpeningRoundStartLane::BeforeSkills).accepts_buff_act(
            1059,
            "FictionHp",
            Some(102),
            ReactionTiming::Immediate
        )
    );
}

#[test]
fn forbid_spec_effect_rejects_unverified_argument_sets() {
    let supported = |args: &[i32]| {
        crate::engine::skill::buff_act::registry::has_destination(408, "ForbidSpecEffect", args)
    };
    assert!(supported(&[1, 2, 3, 4, 5, 6, 7, 9]));
    assert!(!supported(&[11]));
    assert!(!supported(&[3, 4]));
    assert!(!supported(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 11]));
    assert!(!supported(&[]));
}
