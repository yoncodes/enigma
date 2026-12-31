use super::*;

#[test]
fn parses_include_type_values_like_csharp() {
    assert_eq!(
        parse_include_entries("10#3|11#2,7#1"),
        Ok(vec![(10, 3), (11, 2), (7, 1)])
    );
    assert_eq!(parse_include_entries("1|10#3"), Ok(vec![(1, 0), (10, 3)]));
    assert!(parse_include_entries("1#10").is_err());
}

#[test]
fn parses_exact_exclude_type_ids() {
    assert_eq!(
        parse_exclude_type_ids("1#9|2#530000111,530000112"),
        vec![530000111, 530000112]
    );
    assert_eq!(
        parse_exclude_type_ids("2#530000111\u{ff0c}530000112"),
        vec![530000111, 530000112]
    );
}

#[test]
fn halo_fanout_keeps_add_markers_from_non_halo_features() {
    crate::test_support::init_config();

    for buff_id in [312401461, 312441464, 312441465] {
        assert_eq!(
            BuffDefinition::get(buff_id)
                .unwrap()
                .fanout_wire_markers(crate::engine::skill::buff_act::wire::WirePhase::Add,),
            vec![sonettobuf::effect_type_enum::EffectType::Attr as i32]
        );
    }
}

#[test]
fn bendith_grant_markers_come_from_its_two_acts() {
    use crate::engine::skill::buff_act::wire::WirePhase;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let none = EffectType::None as i32;
    for (opcode, name) in [
        (1138, "ReplaceEntitySkillGroup"),
        (1140, "SkillNoUseActPoint"),
    ] {
        let wire = crate::engine::skill::buff_act::wire::find(opcode, name).unwrap();
        assert_eq!(wire.markers(WirePhase::Add), [none], "{opcode}");
    }
    for buff_id in [31460133, 31460136, 31460137, 31460138, 31460140] {
        let definition = BuffDefinition::get(buff_id).unwrap();
        assert_eq!(definition.command_add_wire_markers(), [none, none]);
        assert!(definition.wire_markers(WirePhase::Refresh).is_empty());
        assert!(definition.wire_markers(WirePhase::Static).is_empty());
    }
}

#[test]
fn revival_token_reports_one_marker_only_on_grant() {
    use crate::engine::skill::buff_act::{registry, wire::WirePhase};
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let definition = BuffDefinition::get(108300001).unwrap();
    assert_eq!(
        definition.command_add_wire_markers(),
        [EffectType::None as i32]
    );
    assert!(definition.wire_markers(WirePhase::Refresh).is_empty());
    assert!(definition.wire_markers(WirePhase::Static).is_empty());

    let feature = registry::resolve_feature(None, "1058").unwrap();
    assert_eq!(registry::destination_for_feature(None, &feature), None);
}

#[test]
fn valley_wind_reports_one_marker_only_when_granted() {
    use crate::engine::skill::buff_act::wire::WirePhase;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let definition = BuffDefinition::get(31410202).unwrap();
    assert_eq!(
        definition.command_add_wire_markers(),
        [EffectType::None as i32]
    );
    assert!(definition.wire_markers(WirePhase::Refresh).is_empty());
    assert!(definition.wire_markers(WirePhase::Static).is_empty());
}

#[test]
fn probability_add_buff_emits_untagged_none_marker_only_when_supported_on_grant() {
    use crate::engine::skill::buff_act::wire::WirePhase;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let none = EffectType::None as i32;
    let slave_halo = EffectType::Slavehalo as i32;
    let poison_crit = EffectType::Poisonsettlecancrit as i32;

    let supported = BuffDefinition::get(30980142).unwrap();
    assert_eq!(
        supported.fanout_wire_markers(WirePhase::Add),
        [none, poison_crit]
    );
    assert_eq!(
        supported.command_add_wire_markers(),
        [slave_halo, none, poison_crit]
    );
    assert_eq!(supported.wire_markers(WirePhase::Refresh), [poison_crit]);
    assert_eq!(supported.wire_markers(WirePhase::Static), [poison_crit]);

    let unsupported = BuffDefinition::get(6210613).unwrap();
    assert_eq!(
        unsupported.fanout_wire_markers(WirePhase::Add),
        [poison_crit]
    );
    assert_eq!(
        unsupported.command_add_wire_markers(),
        [slave_halo, poison_crit]
    );
}

#[test]
fn halo_fanout_markers_preserve_configured_feature_order() {
    use crate::engine::skill::buff_act::wire::WirePhase;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let attr = EffectType::Attr as i32;
    let none = EffectType::None as i32;
    let slave_halo = EffectType::Slavehalo as i32;
    let poison_crit = EffectType::Poisonsettlecancrit as i32;

    // 303052010 configures `100#218#250|772#1` (Attr before SlaveHalo).
    let attr_first = BuffDefinition::get(303052010).unwrap();
    assert_eq!(
        attr_first.fanout_markers(WirePhase::Add),
        [attr, slave_halo]
    );
    assert_eq!(
        attr_first.fanout_markers(WirePhase::Refresh),
        [attr, slave_halo]
    );

    // 30980142 configures `772#1|...` (SlaveHalo before other feature markers).
    let halo_first = BuffDefinition::get(30980142).unwrap();
    assert_eq!(
        halo_first.fanout_markers(WirePhase::Add),
        [slave_halo, none, poison_crit]
    );
}

#[test]
fn reserve_cycle_reports_one_marker_only_when_granted() {
    use crate::engine::skill::buff_act::wire::WirePhase;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    for buff_id in [9260001, 116320000] {
        let definition = BuffDefinition::get(buff_id).unwrap();
        assert_eq!(
            definition.command_add_wire_markers(),
            [EffectType::None as i32]
        );
        assert_eq!(
            definition.fanout_wire_markers(WirePhase::Add),
            [EffectType::None as i32]
        );
        assert!(definition.wire_markers(WirePhase::Refresh).is_empty());
        assert!(definition.wire_markers(WirePhase::Static).is_empty());
    }

    let mut definition = BuffDefinition::get(9260001).unwrap();
    definition.replace_features_for_test(super::super::feature::resolve_features("931#1"));
    assert!(definition.command_add_wire_markers().is_empty());
    assert!(definition.fanout_wire_markers(WirePhase::Add).is_empty());

    let mut wrong_route = super::super::feature::resolve_features("931");
    wrong_route[0].effect_time = 0;
    definition.replace_features_for_test(wrong_route);
    assert!(definition.command_add_wire_markers().is_empty());
    assert!(definition.fanout_wire_markers(WirePhase::Add).is_empty());
}

#[test]
fn poison_lock_reports_one_marker_only_when_granted() {
    use crate::engine::skill::buff_act::wire::WirePhase;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let definition = BuffDefinition::get(30980131).unwrap();
    let marker = [EffectType::Lockpoison as i32];
    assert_eq!(definition.command_add_wire_markers(), marker);
    assert_eq!(definition.fanout_wire_markers(WirePhase::Add), marker);
    assert!(definition.wire_markers(WirePhase::Refresh).is_empty());
    assert!(definition.wire_markers(WirePhase::Static).is_empty());
}

#[test]
fn mapping_reports_markers_for_configured_features() {
    use super::super::feature::resolve_features;
    use crate::engine::skill::buff_act::{
        effect_time::ROUND_START_DURATION, registry, wire::WirePhase,
    };
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();

    for (buff_id, expected) in [
        (
            30770131,
            &[
                EffectType::Overflowpoweraddbuff as i32,
                EffectType::Powercantdecr as i32,
            ][..],
        ),
        (307701311, &[EffectType::Powercantdecr as i32][..]),
    ] {
        let definition = BuffDefinition::get(buff_id).unwrap();
        assert_eq!(definition.command_add_wire_markers(), expected);
        assert!(definition.wire_markers(WirePhase::Refresh).is_empty());
        assert!(definition.wire_markers(WirePhase::Static).is_empty());
    }

    let mut definition = BuffDefinition::get(30770131).unwrap();
    let unexpected_argument = registry::resolve_feature(None, "750#1").unwrap();
    assert!(!unexpected_argument.arguments_supported);
    definition.replace_features_for_test(resolve_features("750#1"));
    assert!(definition.command_add_wire_markers().is_empty());

    for (time, condition) in [(ROUND_START_DURATION, 0), (0, 1)] {
        let mut feature = registry::resolve_feature(None, "750").unwrap();
        feature.effect_time = time;
        feature.effect_condition = condition;
        assert_eq!(registry::destination_for_feature(None, &feature), None);

        let mut wrong_route = resolve_features("750");
        wrong_route[0].effect_time = time;
        wrong_route[0].effect_condition = condition;
        definition.replace_features_for_test(wrong_route);
        assert!(definition.command_add_wire_markers().is_empty());
    }
}

#[test]
fn halo_cost_marker_stays_with_the_child_grant() {
    use crate::engine::skill::buff_act::wire::WirePhase;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let definition = BuffDefinition::get(2220012).unwrap();
    let cost = EffectType::Exskillpointchange as i32;
    assert!(definition.command_add_wire_markers().is_empty());
    assert_eq!(definition.fanout_wire_markers(WirePhase::Add), [cost]);
    assert_eq!(definition.marker_effect_num(cost, None), -4);
}

#[test]
fn layer_master_halo_refresh_repeats_its_wire_marker() {
    crate::test_support::init_config();

    assert_eq!(
        BuffDefinition::get(312411442)
            .unwrap()
            .wire_markers(crate::engine::skill::buff_act::wire::WirePhase::Refresh),
        vec![
            sonettobuf::effect_type_enum::EffectType::Layermasterhalo as i32,
            sonettobuf::effect_type_enum::EffectType::Attr as i32,
        ]
    );
}

#[test]
fn command_refresh_markers_keep_their_registered_owner() {
    crate::test_support::init_config();

    assert_eq!(
        BuffDefinition::get(103_374_114)
            .unwrap()
            .command_refresh_wire_markers(
                Some(crate::engine::event::kind::EventKind::BuffChanged,)
            ),
        Vec::<i32>::new()
    );
    assert_eq!(
        BuffDefinition::get(103_374_114)
            .unwrap()
            .command_refresh_wire_markers(None),
        vec![sonettobuf::effect_type_enum::EffectType::Attr as i32]
    );
    assert_eq!(
        BuffDefinition::get(31_130_122)
            .unwrap()
            .command_refresh_wire_markers(
                Some(crate::engine::event::kind::EventKind::BuffChanged,)
            ),
        vec![sonettobuf::effect_type_enum::EffectType::None as i32]
    );
    assert_eq!(
        BuffDefinition::get(109_380_007)
            .unwrap()
            .command_refresh_wire_markers(
                Some(crate::engine::event::kind::EventKind::BuffChanged,)
            ),
        vec![
            sonettobuf::effect_type_enum::EffectType::Attr as i32,
            sonettobuf::effect_type_enum::EffectType::Attr as i32,
            sonettobuf::effect_type_enum::EffectType::Realharmfix as i32,
        ]
    );
    assert_eq!(
        BuffDefinition::get(90_101)
            .unwrap()
            .command_refresh_wire_markers(
                Some(crate::engine::event::kind::EventKind::BuffChanged,)
            ),
        vec![
            sonettobuf::effect_type_enum::EffectType::Attr as i32,
            sonettobuf::effect_type_enum::EffectType::Realhurtfix as i32,
        ]
    );
    assert_eq!(
        BuffDefinition::get(109_400_202)
            .unwrap()
            .command_refresh_wire_markers(
                Some(crate::engine::event::kind::EventKind::BuffChanged,)
            ),
        vec![
            sonettobuf::effect_type_enum::EffectType::Attr as i32,
            sonettobuf::effect_type_enum::EffectType::None as i32,
        ]
    );
}

#[test]
fn layer_type_dot_buffs_omit_dot_refresh_markers() {
    crate::test_support::init_config();
    let dot = sonettobuf::effect_type_enum::EffectType::Dot as i32;

    let red_sparks = BuffDefinition::get(105_300_115).unwrap();
    assert_eq!(red_sparks.command_add_wire_markers(), vec![dot]);
    assert!(
        red_sparks
            .command_refresh_wire_markers(Some(crate::engine::event::kind::EventKind::BuffChanged))
            .is_empty()
    );
    assert!(red_sparks.command_refresh_wire_markers(None).is_empty());

    let dread = BuffDefinition::get(12_110_011).unwrap();
    assert!(
        dread
            .command_refresh_wire_markers(Some(crate::engine::event::kind::EventKind::BuffChanged))
            .contains(&dot)
    );
}

#[test]
fn initializes_common_params_for_stateful_buff_acts() {
    crate::test_support::init_config();

    assert_eq!(
        initial_act_common_params(config::get(), "772#1|806#5"),
        "806#0"
    );
    assert_eq!(
        initial_act_common_params(config::get(), "1004#205#500#500#228003"),
        "1004#0"
    );
    assert_eq!(
        initial_act_common_params(config::get(), "1003#1#228004#6"),
        "1003#0"
    );
    assert_eq!(
        initial_act_common_params(config::get(), "1002#31070151#1#202#1#10"),
        "1002#0"
    );
    assert_eq!(
        initial_act_common_params(config::get(), "10000"),
        "10000#1,0,0"
    );
}

#[test]
fn stacked_markers_use_the_layer_child_uid_lane() {
    crate::test_support::init_config();

    assert!(BuffDefinition::get(31250191).unwrap().uses_child_uid());
    assert!(BuffDefinition::get(31200142).unwrap().uses_child_uid());
    assert!(BuffDefinition::get(31260171).unwrap().uses_child_uid());
    assert!(BuffDefinition::get(31260161).unwrap().uses_child_uid());
}

#[test]
fn feature_kind_controls_post_apply_uid_reservation() {
    crate::test_support::init_config();

    let carrier = BuffDefinition::get(31430141).unwrap();
    assert!(carrier.uses_child_uid());
    assert!(!carrier.reserves_child_after_first_apply());

    let higge = BuffDefinition::get(31200142).unwrap();
    assert!(higge.uses_child_uid());
    assert!(!higge.reserves_child_after_first_apply());

    for buff_id in [435011, 435421] {
        let hidden_attr = BuffDefinition::get(buff_id).unwrap();
        assert!(
            hidden_attr
                .features()
                .iter()
                .any(|feature| feature.kind == Some(BuffActKind::Attr))
        );
        assert!(!hidden_attr.reserves_child_after_first_apply());
    }

    let hidden_attr = BuffDefinition::get(435421).unwrap();
    assert_eq!(hidden_attr.include_entries(), &[(10, 3)]);
    assert!(hidden_attr.uses_child_uid());

    let hidden_action_point = BuffDefinition::get(51400215).unwrap();
    assert_eq!(hidden_action_point.include_entries(), &[(10, 3)]);
    assert!(hidden_action_point.uses_child_uid());
    assert!(hidden_action_point.reserves_child_after_first_apply());

    let lucy_upgrade = BuffDefinition::get(30860113).unwrap();
    assert!(lucy_upgrade.uses_child_uid());
    assert!(!lucy_upgrade.reserves_child_after_first_apply());

    let chromatic_progression = BuffDefinition::get(31440112).unwrap();
    assert!(chromatic_progression.uses_child_uid());
    assert!(!chromatic_progression.reserves_child_after_first_apply());

    let shell_stack = BuffDefinition::get(31090111).unwrap();
    assert!(shell_stack.uses_child_uid());
    assert!(!shell_stack.reserves_child_after_first_apply());
    assert!(shell_stack.reserves_child_on_layer_refresh());

    let replacement_stack = BuffDefinition::get(2295013).unwrap();
    assert!(replacement_stack.uses_child_uid());
    assert!(!replacement_stack.reserves_child_after_first_apply());
    assert!(replacement_stack.reserves_child_on_layer_refresh());

    let halo = BuffDefinition::get(109320111).unwrap();
    assert!(halo.uses_child_uid());
    assert!(!halo.reserves_child_after_first_apply());
}

#[test]
fn maps_real_harm_fix_to_genesis_damage_bonus() {
    crate::test_support::init_config();

    assert_eq!(
        parse_attribute_deltas(config::get(), "522#70"),
        vec![(AttrId::GenesisDmgBonus, 70)]
    );
}

#[test]
fn initial_wire_state_comes_from_the_resolved_exact_feature() {
    crate::test_support::init_config();

    let crystal = BuffDefinition::get(31340008)
        .unwrap()
        .initial_wire_states(10, 20, 1, 1000);
    assert_eq!(crystal[0].act_id, 1049);
    assert_eq!(crystal[0].params, vec![2, 2, 0]);
    assert_eq!(crystal[0].team_type, 1);

    let kill = BuffDefinition::get(31280111).unwrap();
    for current_hp in [1_015_000, 1_431_503, 8_423_100] {
        assert!(kill.initial_wire_states(10, 21, 1, current_hp).is_empty());
        let act_info = kill.initial_planned_act_info(Some(1_892), 0, &[]).unwrap();
        assert_eq!(act_info[0].act_id, Some(1028));
        assert_eq!(act_info[0].str_param.as_deref(), Some("75680"));
    }

    assert_eq!(
        kill.initial_planned_act_info(Some(2_057), 120_000, &[])
            .unwrap()[0]
            .str_param
            .as_deref(),
        Some("24000")
    );
    assert_eq!(
        kill.initial_planned_act_info(Some(2_057), 253_348, &[])
            .unwrap()[0]
            .str_param
            .as_deref(),
        Some("50669")
    );

    let channel = BuffDefinition::get(31280115)
        .unwrap()
        .initial_wire_states(10, 22, 1, 1000);
    assert_eq!(channel[0].act_id, 1031);
    assert!(channel[0].params.is_empty());
    assert_eq!(channel[0].str_param.as_deref(), Some("0"));
    assert!(
        !BuffDefinition::get(31280115)
            .unwrap()
            .projects_initial_wire_state(1031)
    );
}

#[test]
fn foundation_shield_snapshots_source_attack_without_a_runtime_marker() {
    crate::test_support::init_config();

    let definition = BuffDefinition::get(31_400_002).unwrap();
    let act_info = definition
        .initial_planned_act_info(Some(2_121), 0, &[])
        .unwrap();

    assert_eq!(
        act_info,
        [sonettobuf::BuffActInfo {
            act_id: Some(1146),
            param: vec![2_121],
            str_param: Some(String::new()),
        }]
    );
    assert!(definition.initial_wire_states(10, 20, 1, 5_000).is_empty());
}

#[test]
fn foundation_shield_requires_carrier_description_evidence() {
    crate::test_support::init_config();

    assert!(BuffDefinition::get(31_400_002).unwrap().features()[1].arguments_supported);
    assert!(!BuffDefinition::get(114_380_002).unwrap().features()[1].arguments_supported);
}

#[test]
fn fixed_damage_requires_a_counted_owner_attack_carrier() {
    use crate::engine::skill::buff_act::wire::WirePhase;
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    for (id, supported) in [(7_253_201, true), (620_231, false), (342_440_210, false)] {
        let buff = BuffDefinition::get(id).unwrap();
        let feature = buff
            .features()
            .iter()
            .find(|feature| feature.kind == Some(BuffActKind::FixedDamage))
            .unwrap();
        assert_eq!(feature.arguments_supported, supported, "carrier {id}");
        assert_eq!(
            feature
                .wire_markers(WirePhase::Add)
                .contains(&(EffectType::Fixeddamage as i32)),
            supported,
            "carrier {id}"
        );
    }
}

#[test]
fn foundation_counter_snapshots_its_configured_source_attack_capacity() {
    crate::test_support::init_config();

    let definition = BuffDefinition::get(31_400_003).unwrap();
    let act_info = definition
        .initial_planned_act_info(Some(2_121), 0, &[])
        .unwrap();

    assert_eq!(
        act_info,
        [sonettobuf::BuffActInfo {
            act_id: Some(1147),
            param: vec![0, 10_605],
            str_param: Some(String::new()),
        }]
    );
    assert!(definition.initial_wire_states(10, 20, 1, 5_000).is_empty());
    assert!(
        !BuffDefinition::get(114_380_003)
            .unwrap()
            .features()
            .iter()
            .find(|feature| feature.values.first() == Some(&1147))
            .unwrap()
            .arguments_supported
    );
}

#[test]
fn buff_owned_charge_starts_at_zero_on_its_carrier() {
    crate::test_support::init_config();

    let charge = BuffDefinition::get(31460143).unwrap();
    let markers = charge.initial_wire_states(10, 1006, 1, 1000);

    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].target_uid, 10);
    assert_eq!(markers[0].buff_uid, 1006);
    assert_eq!(markers[0].act_id, 1139);
    assert_eq!(markers[0].params, vec![0]);
    assert_eq!(markers[0].str_param.as_deref(), Some(""));
    assert_eq!(markers[0].team_type, 0);
}

#[test]
fn conduit_selection_initial_state_advertises_configured_options() {
    crate::test_support::init_config();

    let markers = BuffDefinition::get(31490013)
        .unwrap()
        .initial_wire_states(10, 1146, 1, 1000);

    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].act_id, 10030);
    assert_eq!(
        markers[0].params,
        [
            0, 1, 31495201, 31495211, 31446012, 31446022, 31446013, 31446023
        ]
    );
}

#[test]
fn hedone_energy_initial_state_uses_its_carrier_limit() {
    crate::test_support::init_config();

    for (buff_id, maximum) in [(31560181, 7), (31560185, 10), (31560187, 12)] {
        let markers = BuffDefinition::get(buff_id)
            .unwrap()
            .initial_wire_states(-4, 1108, 1, 1000);

        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].act_id, 1159);
        assert_eq!(markers[0].params, [0, maximum, 0]);
        assert_eq!(markers[0].str_param.as_deref(), Some(""));
        assert_eq!(markers[0].team_type, 0);
    }
}

#[test]
fn butterfly_record_initial_state_advertises_configured_skill_kinds() {
    crate::test_support::init_config();

    let markers = BuffDefinition::get(235002)
        .unwrap()
        .initial_wire_states(-1, 1042, 1, 1000);

    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].act_id, 1104);
    assert_eq!(markers[0].params, vec![1, 2, 3, 4, 5, 6, 9, 13]);
    assert_eq!(markers[0].str_param.as_deref(), Some("3,0,0"));
    assert_eq!(markers[0].team_type, 1);
}

#[test]
fn stacked_include_value_is_the_layer_cap() {
    let definition = BuffDefinition {
        id: 1,
        type_id: 1,
        group: 0,
        is_no_show: false,
        status_id: 0,
        status: BuffStatus::Unknown,
        cannot_remove: false,
        duration: 0,
        count: 0,
        exclude_type_ids: Vec::new(),
        exclude_status_ids: Vec::new(),
        include_entries: parse_include_entries("10#3").unwrap(),
        include_types_valid: true,
        attribute_deltas: Vec::new(),
        features: Vec::new(),
        has_features: false,
        act_common_params: String::new(),
        take_stage: 0,
        take_act: String::new(),
    };

    assert_eq!(definition.stack_max_layer(), 3);
    assert_eq!(definition.cap_layer(5), 3);
}

#[test]
fn parses_attribute_features_once() {
    crate::test_support::init_config();

    assert_eq!(
        parse_attribute_deltas(config::get(), "100#102#10|926#1|100#205#15"),
        vec![(AttrId::Attack, 10), (AttrId::DmgBonus, 15)]
    );
}

#[test]
fn parses_distinct_owner_cast_and_attacked_skill_slot_rules() {
    use super::super::{BuffTakeAction, lifecycle::BuffTakeActionTrigger};

    assert_eq!(
        BuffTakeAction::parse("9#1，2，3"),
        Some(BuffTakeAction {
            trigger: BuffTakeActionTrigger::OwnerCastSkill,
            skill_slots: vec![1, 2, 3],
        })
    );
    assert_eq!(
        BuffTakeAction::parse("10#3"),
        Some(BuffTakeAction {
            trigger: BuffTakeActionTrigger::OwnerAttackedBySkill,
            skill_slots: vec![3],
        })
    );
    assert_eq!(BuffTakeAction::parse("12#3"), None);
}
