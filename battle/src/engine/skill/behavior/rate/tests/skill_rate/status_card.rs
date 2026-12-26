use super::*;

#[test]
fn status_skill_rate_counts_configured_statuses_up_to_its_limit() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![
                    BuffInfo {
                        uid: Some(1),
                        buff_id: Some(400401),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(2),
                        buff_id: Some(301),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(3),
                        buff_id: Some(4081),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let capped = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(10002, "SkillRateUp1"),
        vec![1_000, 1],
        vec!["1000".into(), "1".into(), "1,5".into()],
    );
    let uncapped = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(10002, "SkillRateUp1"),
        vec![200, 99],
        vec!["200".into(), "99".into(), "1,5".into()],
    );

    assert_eq!(status_skill_rate(&managers.buff, 10, &capped), 1_000);
    assert_eq!(status_skill_rate(&managers.buff, 10, &uncapped), 400);

    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    assert!(emit(
        &mut modifiers,
        10,
        10,
        Some(&managers),
        30230134,
        0,
        &capped,
    ));
    assert_eq!(modifiers.rates[0].target_uid, 0);
}

#[test]
fn target_status_skill_rate_is_scoped_to_the_attacked_entity() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(4150001),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(10003, "SkillRateUp2"),
        vec![400, 1],
        vec!["400".into(), "1".into(), "2,4,6".into()],
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext {
        runtime_target_uid: -1,
        ..Default::default()
    };

    assert!(matches!(
        crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 1163855041,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        ),
        Some(ops) if ops.is_empty()
    ));
    assert_eq!(modifiers.rates[0].fixed_value(), Some(400));
    assert_eq!(modifiers.rates[0].target_uid, -1);
}

#[test]
fn target_status_skill_rate_checks_every_hit_target() {
    crate::test_support::init_config();
    let debuffed = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        buffs: vec![BuffInfo {
            uid: Some(uid.abs()),
            buff_id: Some(4150001),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(400402),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                debuffed(-2),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(10003, "SkillRateUp2"),
        vec![650, 1],
        vec!["650".into(), "1".into(), "2,4,6".into()],
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext {
        runtime_target_uid: -1,
        ..Default::default()
    };

    crate::engine::skill::behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 30200115,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert_eq!(
        modifiers
            .rates
            .iter()
            .map(|rate| (rate.target_uid, rate.fixed_value()))
            .collect::<Vec<_>>(),
        vec![(-2, Some(650))]
    );
}

#[test]
fn self_buff_type_rate_scales_by_the_configured_buff_amount() {
    use crate::engine::{
        runtime::determinism::RoundDeterminism,
        manager::buff::{BuffCommand, BuffGrant},
        skill::{
            behavior::BehaviorOpContext,
            rule::{CommandOrigin, DefinitionKey, RuleDomain},
            target::{TargetContext, TargetPool},
        },
    };

    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(31490008),
                    layer: Some(3),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let behavior = ParsedBehavior::new(60182, "SkillRateUpBySelfBuffType", vec![31490008, 450]);
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext::default();

    assert!(supports_self_buff_type_rate(&behavior));
    assert!(matches!(
        crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 31490141,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        ),
        Some(ops) if ops.is_empty()
    ));
    assert_eq!(modifiers.rates.len(), 1);
    assert_eq!(modifiers.rates[0].target_uid, 0);
    assert_eq!(modifiers.rates[0].fixed_value(), None);

    // Pre-buff freeze (used by 60243 GaugeCurrent) must not snapshot 60182.
    modifiers.freeze_rate_amounts(&managers.gauge);
    assert_eq!(modifiers.rates[0].fixed_value(), None);
    assert_eq!(
        modifiers.rates[0].amount.resolve_for_damage(&managers),
        1_350
    );

    // Stacks added before damage must be observed when damage is planned.
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 31490008,
            amount: Some(2),
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    assert_eq!(
        modifiers.rates[0].amount.resolve_for_damage(&managers),
        2_250
    );
    assert!(!supports_self_buff_type_rate(&ParsedBehavior::new(
        60182,
        "SkillRateUpBySelfBuffType",
        vec![31490008],
    )));
}

#[test]
fn card_rank_skill_rate_judges_each_selected_incantation_and_caps_the_total() {
    crate::test_support::init_config();
    let mut cards = crate::engine::manager::card::CardManager::new(vec![
        sonettobuf::CardInfo {
            uid: Some(11),
            skill_id: Some(30950111),
            ..Default::default()
        },
        sonettobuf::CardInfo {
            uid: Some(10),
            skill_id: Some(30950112),
            ..Default::default()
        },
        sonettobuf::CardInfo {
            uid: Some(10),
            skill_id: Some(30950113),
            ..Default::default()
        },
    ]);
    cards.play_card(0, None, None, None, None).unwrap();
    cards.play_card(0, None, None, None, None).unwrap();
    cards.play_card(0, None, None, None, None).unwrap();
    cards.queue_use_card(crate::engine::manager::card::QueuedUseCard {
        card_index: 4,
        card: sonettobuf::CardInfo {
            uid: Some(11),
            skill_id: Some(31090111),
            ..Default::default()
        },
        team_type: 1,
        source_skill_id: 370001010,
        reserve_id: 0,
        action: None,
    });
    let behavior = |cap| {
        ParsedBehavior::from_spec(
            crate::engine::skill::behavior::classify::BehaviorSpec::new(
                60067,
                "SkillRateUpCardLevel",
            ),
            vec![cap],
            vec!["2,3".into(), "300,500".into(), cap.to_string()],
        )
    };

    let mut managers = BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    buffs: vec![BuffInfo {
                        uid: Some(111),
                        buff_id: Some(30950122),
                        from_uid: Some(10),
                        duration: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    managers.card = cards;
    assert_eq!(managers.card.total_resolving_rank(), 7);
    assert_eq!(card_rank_skill_rate(&managers, &behavior(2_500)), 1_400);
    assert_eq!(card_rank_skill_rate(&managers, &behavior(700)), 700);

    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    assert!(emit(
        &mut modifiers,
        10,
        10,
        Some(&managers),
        30950111,
        0,
        &behavior(2_500),
    ));
    assert_eq!(modifiers.rates[0].target_uid, 0);
    assert_eq!(modifiers.rates[0].fixed_value(), Some(1_400));
}
