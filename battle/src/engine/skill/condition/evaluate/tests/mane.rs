use super::*;

fn target_pool() -> TargetPool {
    TargetPool::from_fight(&Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    })
}

#[test]
fn natural_buff_expiry_rejects_other_removals() {
    init_config();
    let condition = exact_condition(515005, "BuffIdExpireOnly", &["4004"]);
    let pool = target_pool();
    let matches = |duration_expired| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[-1],
            None,
            &pool,
            TargetContext {
                removed_buff_id: 4004,
                removed_buff_target_uid: -1,
                removed_buff_duration_expired: duration_expired,
                ..Default::default()
            },
        )
    };

    assert!(matches(true));
    assert!(!matches(false));
}

#[test]
fn buff_removed_matches_both_exact_buff_id_and_buff_type_id() {
    init_config();
    let condition = exact_condition(49, "BuffIdDel", &["2130004"]);
    let pool = target_pool();

    assert!(conditions_match(
        std::slice::from_ref(&condition),
        -1,
        &[-1],
        None,
        &pool,
        TargetContext {
            removed_buff_id: 2130033,
            removed_buff_type_id: 2130004,
            removed_buff_target_uid: -1,
            ..Default::default()
        },
    ));
    assert!(!conditions_match(
        std::slice::from_ref(&condition),
        -1,
        &[-1],
        None,
        &pool,
        TargetContext {
            removed_buff_id: 2130033,
            removed_buff_type_id: 9999999,
            removed_buff_target_uid: -1,
            ..Default::default()
        },
    ));
}

#[test]
fn buff_category_condition_matches_only_the_added_status() {
    init_config();
    let condition = exact_condition(88, "BuffTypeAdd", &["4"]);
    let pool = target_pool();
    let matches = |status_id| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[-1],
            None,
            &pool,
            TargetContext {
                added_buff_amount: 1,
                added_buff_target_uid: -1,
                added_buff_status_id: status_id,
                ..Default::default()
            },
        )
    };

    assert!(matches(4));
    assert!(!matches(6));
}

#[test]
fn received_target_count_kind_matches_only_the_passive_owner() {
    init_config();
    let condition = exact_condition(53209, "HurtNumType", &["2"]);
    let pool = target_pool();
    let matches = |hit_target_uid| {
        conditions_match(
            std::slice::from_ref(&condition),
            -1,
            &[-1],
            None,
            &pool,
            TargetContext {
                damage_target_count_kind: 2,
                hit_target_uid,
                ..Default::default()
            },
        )
    };

    assert!(matches(-1));
    assert!(!matches(-2));
}

#[test]
fn damage_target_count_kind_rejects_non_attacks() {
    init_config();
    let condition = exact_condition(53208, "HurtNumType", &["1"]);
    let pool = target_pool();
    let matches = |active_skill_is_attack| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[10],
            None,
            &pool,
            TargetContext {
                active_skill_is_attack,
                damage_target_count_kind: 1,
                ..Default::default()
            },
        )
    };

    assert!(matches(true));
    assert!(!matches(false));
}

#[test]
fn all_in_buff_type_requires_every_condition_target() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: [-1, -2]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(-uid),
                        buff_id: Some(117373041),
                        layer: Some(if uid == -1 { 2 } else { 1 }),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let condition = exact_condition(550102, "AllInBuffByTypeId", &["117373041", "1"]);

    assert!(conditions_match(
        std::slice::from_ref(&condition),
        -1,
        &[-1, -2],
        Some(&managers),
        &pool,
        TargetContext::default(),
    ));
    assert!(!conditions_match(
        &[condition],
        -1,
        &[-1, -2, -3],
        Some(&managers),
        &pool,
        TargetContext::default(),
    ));
}

#[test]
fn team_buff_type_layer_gate_sums_every_condition_target() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: [(-1, 2), (-2, 4)]
                .into_iter()
                .map(|(uid, layer)| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(-uid),
                        buff_id: Some(117373041),
                        layer: Some(layer),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let matches = |threshold| {
        conditions_match(
            &[exact_condition(
                513102,
                "SelfTeamHasBuffTypeLayerMoreThan",
                &[threshold, "117373041"],
            )],
            -1,
            &[-1, -2],
            Some(&managers),
            &pool,
            TargetContext::default(),
        )
    };

    assert!(matches("6"));
    assert!(!matches("7"));
}

#[test]
fn opposing_array_boss_round_start_hp_gate_checks_the_same_phase_and_strict_boundary() {
    use crate::engine::skill::{effect::SkillEffectCatalog, rule::SetupStage};
    let db = crate::test_support::game_data();
    let catalog = SkillEffectCatalog::from_roots(db, [1212003, 52810311], []);
    for skill in [1212003, 52810311] {
        let slot = &catalog.get(skill).unwrap().slots[1];
        assert_eq!(
            slot.compiled_setup_keys(SetupStage::RoundStartCondition, 101)
                .unwrap()
                .len(),
            1
        );
        assert!(
            slot.compiled_setup_keys(SetupStage::RoundStartLate, 0)
                .unwrap()
                .is_empty()
        );
        for (current, present, expected) in [
            (499, true, false),
            (500, true, false),
            (501, true, true),
            (950, false, false),
        ] {
            let fight = Fight {
                version: Some(7),
                defender: Some(FightTeam {
                    entitys: vec![FightEntityInfo {
                        uid: Some(-1),
                        team_type: Some(2),
                        current_hp: Some(current),
                        position: Some(1),
                        passive_skill: vec![skill],
                        attr: Some(sonettobuf::HeroAttribute {
                            hp: Some(1000),
                            ..Default::default()
                        }),
                        buffs: present
                            .then_some(BuffInfo {
                                uid: Some(101),
                                from_uid: Some(-1),
                                buff_id: Some(12120031),
                                duration: Some(-1),
                                ..Default::default()
                            })
                            .into_iter()
                            .collect(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            };
            let mut managers = BattleManagers::seeded(&fight);
            let pool = TargetPool::from_fight(&fight);
            assert_eq!(
                conditions_match(
                    &slot.conditions,
                    -1,
                    &[-1],
                    Some(&managers),
                    &pool,
                    TargetContext::default()
                ),
                expected,
                "skill {skill} hp {current}"
            );
            crate::engine::runtime::drain::run_setup_stage(
                &mut managers,
                &pool,
                &catalog,
                &mut crate::engine::runtime::determinism::RoundDeterminism::with_seed(421),
                TargetContext::default(),
                SetupStage::RoundStartCondition,
                101,
            )
            .unwrap();
            let loss = if skill == 1212003 { 30 } else { 3 };
            assert_eq!(
                managers.hp.current(-1),
                current - if expected { loss } else { 0 },
                "skill {skill} hp {current}"
            );
        }
    }
}
