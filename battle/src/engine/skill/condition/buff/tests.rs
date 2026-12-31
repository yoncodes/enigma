use super::*;
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn parses_static_buff_presence_lists() {
    assert_eq!(
        buff_present(19021, "HasBuffId", &["1,2".to_owned()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Present,
            buff_ids: vec![1, 2],
        })
    );
    assert_eq!(
        buff_absent(57304, "NoBuffId", &["1".to_owned()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::Absent,
            buff_ids: vec![1],
        })
    );
    assert_eq!(
        buff_present_and_consume(19208, "HasBuffId", &["8178".to_owned()]),
        Some(ParsedConditionKind::BuffId {
            mode: BuffConditionMode::PresentAndConsume,
            buff_ids: vec![8178],
        })
    );
}

#[test]
fn buff_conditions_keep_status_and_added_id_semantics() {
    assert_eq!(
        buff_added(10, "BuffIdAdd", &["31070111".into()]),
        Some(ParsedConditionKind::BuffAdded(vec![31070111]))
    );
    assert_eq!(
        first_status_present(18203, "HasBuff", &["14".into()]),
        Some(ParsedConditionKind::BuffStatusCount {
            status_ids: vec![14],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    assert_eq!(
        buff_removed(49, "BuffIdDel", &["31070111".into()]),
        Some(ParsedConditionKind::BuffRemoved(vec![31070111]))
    );
}

#[test]
fn skill_action_status_condition_keeps_every_configured_category() {
    assert_eq!(
        any_status_present(18202, "HasBuff", &["2".into(), "4".into(), "6".into()],),
        Some(ParsedConditionKind::BuffStatusCount {
            status_ids: vec![2, 4, 6],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
    assert_eq!(
        first_status_present(18203, "HasBuff", &["1".into(), "1".into(), "1006".into()],),
        Some(ParsedConditionKind::BuffStatusCount {
            status_ids: vec![1],
            compare: ConditionCompare::GreaterThanOrEqual,
            threshold: 1,
        })
    );
}

#[test]
fn buff_group_conditions_keep_their_exact_opcode_and_polarity() {
    assert_eq!(
        buff_group(77203, "HasBuffGroup", &["5".into()]),
        Some(ParsedConditionKind::BuffGroup(vec![5]))
    );
    assert_eq!(
        buff_group(77208, "HasBuffGroup", &["5".into()]),
        Some(ParsedConditionKind::BuffGroup(vec![5]))
    );
    assert_eq!(
        no_buff_group(78208, "NoBuffGroup", &["5".into()]),
        Some(ParsedConditionKind::NoBuffGroup(vec![5]))
    );
}

#[test]
fn from_and_to_buff_keeps_both_configured_identities() {
    assert_eq!(
        from_and_to_buff(
            1007204,
            "FromBuffAndToBuff",
            &["229101".into(), "229102".into()],
        ),
        Some(ParsedConditionKind::FromBuffAndToBuff {
            from_buff_id: 229101,
            to_buff_id: 229102,
        })
    );
}

#[test]
fn per_buff_type_layer_counts_complete_groups_up_to_the_repeat_cap() {
    crate::test_support::init_config();
    let mut managers = BattleManagers::default();
    managers.buff.seed(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    buff_id: Some(31210125),
                    layer: Some(22),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let count = |layers: &str, cap: &str| {
        let raw_args = vec![layers.into(), cap.into(), "31210125".into()];
        let kind = per_type_layer(518210, "PerHasBuffTypeLayer", &raw_args).unwrap();
        let condition = ParsedCondition {
            opcode: 518210,
            type_name: "PerHasBuffTypeLayer".into(),
            kind,
            raw_args,
        };
        per_type_layer_count(&[condition], &[10], &managers)
    };
    assert_eq!(count("4", "100"), 5);
    assert_eq!(count("4", "3"), 3);
    assert_eq!(count("23", "100"), 0);
}

#[test]
fn per_team_buff_type_layer_sums_across_all_condition_targets() {
    crate::test_support::init_config();
    let mut managers = BattleManagers::default();
    managers.buff.seed(&Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    buffs: vec![BuffInfo {
                        buff_id: Some(4150001),
                        layer: Some(5),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    buffs: vec![BuffInfo {
                        buff_id: Some(4150001),
                        layer: Some(7),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let raw_args = vec!["1".into(), "4150001".into()];
    let kind = per_team_type_layer(519208, "PerSelfTeamHasBuffTypeLayer", &raw_args).unwrap();
    let condition = ParsedCondition {
        opcode: 519208,
        type_name: "PerSelfTeamHasBuffTypeLayer".into(),
        kind,
        raw_args,
    };
    assert_eq!(per_type_layer_count(&[condition], &[-1, -2], &managers), 12);
}

#[test]
fn buff_type_compare_routes_on_ally_action_and_checks_stack_threshold() {
    use crate::engine::{
        event::kind::EventKind,
        skill::{
            condition::{
                evaluate::conditions_match,
                parse::parse_conditions,
                registry::{ConditionRole, find_key},
            },
            effect::SkillEffectCatalog,
            target::{TargetContext, TargetPool},
        },
    };

    crate::test_support::init_config();
    let db = config::configs::get();
    let def = find_key(696212, "BuffTypeCompare").unwrap();
    assert_eq!(
        def.role,
        ConditionRole::Trigger {
            event: EventKind::AllyAction,
            phase: None,
        }
    );
    assert!(
        positive_buff_type_compare_at_least(
            696212,
            "BuffTypeCompare",
            &["8057".into(), "2".into(), "2".into()],
        )
        .is_none()
    );
    assert!(
        positive_buff_type_compare_at_least(
            696212,
            "BuffTypeCompare",
            &["8057".into(), "1".into()],
        )
        .is_none()
    );

    let catalog = SkillEffectCatalog::from_roots(db, [30430144], []);
    let effect = catalog.get(30430144).unwrap();
    assert!(effect.slots[0].compiled_route.is_ok());

    let conditions = parse_conditions(
        db,
        "696212#8057#1#2&57212#4001,4002,4003,4004,4005,31000121",
    );
    let matches = |count: i32| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1000),
                    buffs: vec![BuffInfo {
                        buff_id: Some(722501),
                        count: Some(count),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        conditions_match(
            &conditions,
            10,
            &[10],
            Some(&managers),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        )
    };

    assert!(!matches(1));
    assert!(matches(2));
}

#[test]
fn per_has_bullet_counts_distinct_bullet_types_across_field_allies() {
    use crate::engine::{
        event::kind::EventKind,
        skill::{
            condition::{
                evaluate::{conditions_fire_count, conditions_match},
                parse::parse_conditions,
                registry::{ConditionRole, find_key},
            },
            effect::SkillEffectCatalog,
            target::{TargetContext, TargetPool},
        },
    };

    crate::test_support::init_config();
    let db = config::configs::get();
    let def = find_key(690203, "PerHasBullet").unwrap();
    assert_eq!(def.role, ConditionRole::Predicate);
    assert_eq!(def.dependencies, &[EventKind::BuffChanged]);
    assert!(
        per_ally_bullet(
            690203,
            "PerHasBullet",
            &["1".into(), "1".into(), "5".into()],
        )
        .is_none()
    );
    assert!(per_ally_bullet(690203, "PerHasBullet", &["0".into(), "1".into()]).is_none());

    let catalog = SkillEffectCatalog::from_roots(db, [304301311, 30430999], []);
    assert!(
        catalog.get(304301311).unwrap().slots[1]
            .compiled_route
            .is_ok()
    );
    assert!(
        catalog.get(30430999).unwrap().slots[0]
            .compiled_route
            .is_ok()
    );

    let bullet_buffs: Vec<i32> = db
        .skill_buff
        .iter()
        .filter(|row| {
            row.features
                .split('|')
                .any(|part| part == "827" || part.starts_with("827#"))
        })
        .fold(Vec::new(), |mut acc, row| {
            if !acc
                .iter()
                .any(|&id| db.skill_buff.get(id).unwrap().type_id == row.type_id)
            {
                acc.push(row.id);
            }
            acc
        });
    assert!(bullet_buffs.len() >= 3);

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1000),
                    buffs: vec![BuffInfo {
                        buff_id: Some(bullet_buffs[0]),
                        count: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(1000),
                    buffs: vec![
                        BuffInfo {
                            buff_id: Some(bullet_buffs[0]),
                            count: Some(1),
                            ..Default::default()
                        },
                        BuffInfo {
                            buff_id: Some(bullet_buffs[1]),
                            count: Some(1),
                            ..Default::default()
                        },
                        BuffInfo {
                            buff_id: Some(bullet_buffs[2]),
                            count: Some(1),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    let conditions = parse_conditions(db, "690203#0#1#5");
    assert!(conditions_match(
        &conditions,
        10,
        &[10],
        Some(&managers),
        &pool,
        TargetContext::default(),
    ));
    assert_eq!(
        conditions_fire_count(
            &conditions,
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        3
    );

    let capped = parse_conditions(db, "690203#0#1#2");
    assert_eq!(
        conditions_fire_count(
            &capped,
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ),
        2
    );
}
