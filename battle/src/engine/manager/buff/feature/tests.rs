use super::*;

#[test]
fn exhausted_effect_count_buff_keeps_packet_state_but_stops_contributing() {
    crate::test_support::init_config();
    let buff = |count| BuffInfo {
        uid: Some(3),
        buff_id: Some(301),
        from_uid: Some(2),
        count: Some(count),
        ..Default::default()
    };

    let definition = BuffDefinition::get(301).unwrap();
    assert!(active_feature(config::try_get(), 1, 1, true, &buff(0), Some(&definition)).is_empty());
    assert_eq!(
        active_feature(config::try_get(), 1, 1, true, &buff(1), Some(&definition))[0].amount,
        1
    );
}

#[test]
fn feature_lists_keep_each_configured_integer() {
    let feature = resolve_features("879#1#300#1,2").remove(0);

    assert_eq!(feature.values, vec![879, 1, 300, 1, 2]);
}

#[test]
fn unsupported_feature_arguments_do_not_become_active() {
    crate::test_support::init_config();
    let mut definition = BuffDefinition::get(31_000_161).unwrap();
    definition.replace_features_for_test(resolve_features("832#-7"));
    let buff = BuffInfo {
        buff_id: Some(31_000_161),
        count: Some(1),
        layer: Some(1),
        ..Default::default()
    };

    assert!(active_feature(config::try_get(), 1, 1, true, &buff, Some(&definition)).is_empty());
}

#[test]
fn sub_buff_exposes_child_features_and_passive_links() {
    crate::test_support::init_config();
    let definition = BuffDefinition::get(31260151).unwrap();
    let buff = BuffInfo {
        uid: Some(7),
        buff_id: Some(31260151),
        from_uid: Some(10),
        layer: Some(1),
        count: Some(1),
        ..Default::default()
    };

    let features = active_feature(config::try_get(), 10, 1, true, &buff, Some(&definition));
    let mut filtered = Vec::new();
    extend_active_features(
        config::try_get(),
        (10, 1, true),
        &buff,
        Some(&definition),
        &|_, feature| feature.values.first() == Some(&932),
        &mut filtered,
    );
    assert_eq!(
        filtered,
        features
            .iter()
            .filter(|feature| feature.act_id() == Some(932))
            .cloned()
            .collect::<Vec<_>>()
    );

    assert!(
        features
            .iter()
            .any(|feature| { feature.buff_id == 31260201 && feature.act_id() == Some(932) })
    );
    assert!(
        features
            .iter()
            .any(|feature| { feature.buff_id == 31260201 && feature.act_id() == Some(865) })
    );
    assert_eq!(
        passive_skill_links(config::try_get(), 10, definition.features(), 1),
        vec![BuffPassiveSkillLink {
            owner_uid: 10,
            runtime_target_uid: 10,
            skill_id: 31260181,
        }]
    );
}

#[test]
fn add_passive_skills_collects_comma_separated_passive_skill_lists() {
    crate::test_support::init_config();

    let definition = BuffDefinition::get(119401201).unwrap();
    assert_eq!(
        passive_skill_links(config::try_get(), 10, definition.features(), 1),
        vec![
            BuffPassiveSkillLink {
                owner_uid: 10,
                runtime_target_uid: 10,
                skill_id: 119401202,
            },
            BuffPassiveSkillLink {
                owner_uid: 10,
                runtime_target_uid: 10,
                skill_id: 119401204,
            },
            BuffPassiveSkillLink {
                owner_uid: 10,
                runtime_target_uid: 10,
                skill_id: 119401206,
            },
        ]
    );
    let parsed = crate::engine::skill::buff_act::registry::resolve_feature(
        config::try_get(),
        "865#119401202,119401204,119401206",
    )
    .unwrap();
    assert!(parsed.arguments_supported);
    assert_eq!(
        parsed.references(config::try_get()).skills,
        vec![119401202, 119401204, 119401206]
    );

    for raw in ["865#119401202,0", "865#119401202,-1", "865#119401202,bad"] {
        let invalid =
            crate::engine::skill::buff_act::registry::resolve_feature(config::try_get(), raw)
                .unwrap();
        assert!(!invalid.arguments_supported, "{raw}");
        assert!(
            invalid.references(config::try_get()).skills.is_empty(),
            "{raw}"
        );
        let wire = invalid.wire();
        let resolved = ResolvedBuffFeature {
            raw: invalid.raw,
            values: invalid.values,
            act_type: invalid.act_type,
            effect_time: invalid.effect_time,
            effect_condition: invalid.effect_condition,
            kind: invalid.kind,
            arguments_supported: invalid.arguments_supported,
            stat_read_timing: crate::engine::skill::buff_act::registry::StatReadTiming::None,
            initial_state: None,
            card_block: None,
            blocks_passive_rules: false,
            blocks_ex_skill_gain: false,
            reapply_uid_reservations: 0,
            timed_apply_uid_reservations: 0,
            grant_params: None,
            wire,
        };
        assert!(
            passive_skill_links(config::try_get(), 10, &[resolved], 1).is_empty(),
            "{raw}"
        );
    }
}
