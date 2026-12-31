use super::*;

#[test]
fn incoming_rank_set_negation_requires_exclusion_from_the_entire_list() {
    let db = crate::test_support::game_data();
    let pool = TargetPool::from_fight(&Fight::default());
    for raw in ["620202#2,3!", "620209#2,3！", "620210#2,3!"] {
        let conditions = crate::engine::skill::condition::parse::parse_conditions(db, raw);
        for rank in 0..=3 {
            assert_eq!(
                conditions_match(
                    &conditions,
                    10,
                    &[-1],
                    None,
                    &pool,
                    TargetContext {
                        active_skill_rank: rank,
                        ..Default::default()
                    }
                ),
                rank == 1,
                "{raw} at rank {rank}"
            );
        }
    }
}

#[test]
fn card_anchor_conditions_read_the_committed_hand_order() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = |skill_id, card_type| sonettobuf::CardInfo {
        uid: Some(10),
        skill_id: Some(skill_id),
        card_type: Some(card_type),
        ..Default::default()
    };
    let matches = |hand, card_indices: &[usize], active_card_index, opcode, arg| {
        let mut managers = BattleManagers::seeded(&fight);
        managers.card.reset(hand, Vec::new(), 3);
        for &card_index in card_indices {
            managers
                .card
                .play_card(card_index, None, None, None, None)
                .unwrap();
        }
        conditions_match(
            &[exact_condition(opcode, "UnnamedCardAnchor", &[arg])],
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext {
                active_card_index,
                ..Default::default()
            },
        )
    };
    let anchor = sonettobuf::card_info::CardType::Skill3 as i32;

    let anchor_first = || vec![card(2, anchor), card(1, 0)];
    let anchor_last = || vec![card(1, 0), card(2, anchor)];

    assert!(matches(anchor_first(), &[1], 1, 790203, "1"));
    assert!(!matches(anchor_first(), &[1], 1, 790210, "2"));
    assert!(matches(anchor_last(), &[0], 1, 790210, "2"));
    assert!(!matches(anchor_last(), &[0], 1, 790203, "1"));
    assert!(matches(anchor_first(), &[1, 0], 1, 790203, "1"));
    assert!(matches(anchor_last(), &[0, 0], 1, 790210, "2"));
    assert!(!matches(anchor_first(), &[0, 0], 2, 790203, "1"));
    assert!(!matches(anchor_last(), &[1, 0], 2, 790210, "2"));
}

#[test]
fn emitter_skill_condition_rejects_regular_actions() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let condition = exact_condition(903, "None", &[]);
    assert_eq!(
        satisfied_conditions(
            std::slice::from_ref(&condition),
            DefinitionKey::new(903, "None"),
        )[0]
        .kind,
        condition.kind
    );
    let matches = |active_skill_source_uid| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[10],
            None,
            &pool,
            TargetContext {
                active_skill_source_uid,
                ..Default::default()
            },
        )
    };

    assert!(!matches(10));
    assert!(matches(crate::engine::manager::emitter::UID));
}

#[test]
fn hand_skill_presence_reads_the_committed_spelldock() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let condition = exact_condition(710301, "PerHandCardHasSkillId", &["118353040"]);
    let matches = |managers: &BattleManagers| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(managers),
            &pool,
            TargetContext::default(),
        )
    };

    assert!(!matches(&managers));
    managers.card.add_to_hand(sonettobuf::CardInfo {
        uid: Some(10),
        skill_id: Some(118353040),
        ..Default::default()
    });
    assert!(matches(&managers));
}

#[test]
fn round_incantation_rank_count_reads_completed_allied_judged_ranks() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.card.reset(
        vec![
            sonettobuf::CardInfo {
                uid: Some(10),
                skill_id: Some(30950112),
                ..Default::default()
            },
            sonettobuf::CardInfo {
                uid: Some(11),
                skill_id: Some(30950111),
                ..Default::default()
            },
            sonettobuf::CardInfo {
                uid: Some(-1),
                skill_id: Some(30950113),
                ..Default::default()
            },
        ],
        Vec::new(),
        3,
    );
    while !managers.card.hand().is_empty() {
        managers.card.play_card(0, None, None, None, None).unwrap();
    }
    let condition = exact_condition(622304, "RoundUseSkillLevel", &["2", "2"]);
    let matches = |managers: &BattleManagers| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(managers),
            &pool,
            TargetContext::default(),
        )
    };

    let complete = |managers: &mut BattleManagers, index: usize, rank: i32| {
        let played = &managers.card.played()[index];
        managers
            .card
            .record_cast_rank(&crate::engine::skill::action::ActionEvent {
                source_uid: played.caster_uid,
                skill_id: played.skill_id,
                card_index: played.card_index,
                judged_rank: Some(rank),
                ..Default::default()
            });
    };
    complete(&mut managers, 0, 2);
    complete(&mut managers, 2, 3);
    assert!(!matches(&managers));
    complete(&mut managers, 1, 2);
    assert!(matches(&managers));
}

#[test]
fn round_incantation_rank_count_includes_queued_and_direct_extra_casts() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let condition = exact_condition(622304, "RoundUseSkillLevel", &["2", "2"]);
    let matches = |managers: &BattleManagers| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[10],
            Some(managers),
            &pool,
            TargetContext::default(),
        )
    };

    // Queued ADDUSECARD (not in `played`) counts once completed.
    managers
        .card
        .record_cast_rank(&crate::engine::skill::action::ActionEvent {
            source_uid: 11,
            skill_id: 30970252,
            card_index: 5,
            judged_rank: Some(2),
            ..Default::default()
        });
    // Enemy cast does not count.
    managers
        .card
        .record_cast_rank(&crate::engine::skill::action::ActionEvent {
            source_uid: -1,
            skill_id: 30950113,
            card_index: 0,
            judged_rank: Some(3),
            ..Default::default()
        });
    assert!(!matches(&managers));

    // Unjudged rank-0 cast (no ultimate_rank) does not count.
    managers
        .card
        .record_cast_rank(&crate::engine::skill::action::ActionEvent {
            source_uid: 10,
            skill_id: 30950135,
            card_index: 1,
            judged_rank: Some(0),
            ultimate_rank: None,
            ..Default::default()
        });
    assert!(!matches(&managers));

    // Direct extra cast (`card_index == 0`) pushes the allied count to 2.
    managers
        .card
        .record_cast_rank(&crate::engine::skill::action::ActionEvent {
            source_uid: 11,
            skill_id: 30970262,
            card_index: 0,
            judged_rank: Some(2),
            ..Default::default()
        });
    assert!(matches(&managers));

    // Allied Ultimate cast with `ultimate_rank: Some(3)` counts toward rank-3 threshold.
    let rank_three = exact_condition(622304, "RoundUseSkillLevel", &["3", "1"]);
    let matches_rank_three = |managers: &BattleManagers| {
        conditions_match(
            std::slice::from_ref(&rank_three),
            10,
            &[10],
            Some(managers),
            &pool,
            TargetContext::default(),
        )
    };
    assert!(!matches_rank_three(&managers));
    managers
        .card
        .record_cast_rank(&crate::engine::skill::action::ActionEvent {
            source_uid: 10,
            skill_id: 30950135,
            card_index: 2,
            judged_rank: Some(0),
            ultimate_rank: Some(3),
            ..Default::default()
        });
    assert!(matches_rank_three(&managers));
}

#[test]
fn owner_incantation_rank_rejects_an_ally_action() {
    init_config();
    let condition = ParsedCondition {
        opcode: 659212,
        type_name: "UseSkill".into(),
        kind: ParsedConditionKind::UseSkillRank(vec![1, 2, 3]),
        raw_args: vec!["1,2,3".into()],
    };
    let matches = |active_skill_source_uid, active_skill_rank| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[10],
            None,
            &TargetPool::default(),
            TargetContext {
                active_skill_source_uid,
                active_skill_rank,
                ..Default::default()
            },
        )
    };

    assert!(!matches(11, 1));
    assert!(!matches(10, 0));
    assert!(matches(10, 1));
    assert!(matches(10, 2));
    assert!(matches(10, 3));
}

#[test]
fn owner_use_skill_wildcard_matches_all_non_extra_ranks_and_rejects_follow_ups() {
    init_config();
    let condition = ParsedCondition {
        opcode: 659212,
        type_name: "UseSkill".into(),
        kind: ParsedConditionKind::UseSkillRank(vec![0]),
        raw_args: vec!["0".into()],
    };
    let matches = |active_skill_source_uid, active_skill_rank, extra_skill_kind| {
        conditions_match(
            std::slice::from_ref(&condition),
            10,
            &[10],
            None,
            &TargetPool::default(),
            TargetContext {
                active_skill_source_uid,
                active_skill_rank,
                extra_skill_kind,
                ..Default::default()
            },
        )
    };

    assert!(matches(10, 0, 0));
    assert!(matches(10, 1, 0));
    assert!(matches(10, 2, 0));
    assert!(matches(10, 3, 0));
    assert!(!matches(10, 0, 2));
    assert!(!matches(11, 1, 0));
}

#[test]
fn active_ally_use_requires_the_configured_caster() {
    use crate::engine::{
        runtime::determinism::RoundDeterminism,
        skill::{
            action::SkillExecutionMode,
            target::{TargetRequest, TargetResolver},
        },
    };

    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: [10, 11]
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let condition = exact_condition(502212, "ActiveUseSkill", &["0"]);
    let matches = |code, actor| {
        let context = TargetContext {
            active_skill_source_uid: actor,
            active_skill_mode: SkillExecutionMode::Active,
            direct_skill_body: true,
            ..Default::default()
        };
        let request = TargetRequest {
            code,
            raw: Vec::new(),
        };
        let targets = TargetResolver::resolve(
            &request,
            308301412,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            context,
        );
        condition_matches(&condition, 10, &targets, None, &pool, context)
    };

    assert!(matches(101, 10));
    assert!(matches(101, 11));
    assert!(!matches(102, 10));
    assert!(matches(102, 11));
    assert!(matches(103, 10));
    assert!(!matches(103, 11));
}

#[test]
fn completed_active_use_skill_requires_an_active_execution_mode_and_real_source() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let matches = |condition: &ParsedCondition,
                   active_skill_source_uid,
                   extra_skill_kind,
                   active_skill_mode| {
        condition_matches(
            condition,
            10,
            &[10],
            None,
            &pool,
            TargetContext {
                active_skill_source_uid,
                active_skill_slot: 1,
                active_skill_is_attack: true,
                active_skill_mode,
                extra_skill_kind,
                direct_skill_body: true,
                ..Default::default()
            },
        )
    };
    let ally = exact_condition(502212, "ActiveUseSkill", &["0"]);

    assert!(matches(
        &ally,
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::Active,
    ));
    assert!(matches(
        &ally,
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::DirectBig,
    ));
    assert!(matches(
        &ally,
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::Device,
    ));
    assert!(!matches(
        &ally,
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::DeviceCard,
    ));
    assert!(!matches(
        &ally,
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::Nested,
    ));
    assert!(!matches(
        &ally,
        10,
        crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp.id(),
        crate::engine::skill::action::SkillExecutionMode::Active,
    ));
    for opcode in [502202, 502203, 502208, 502210] {
        let owner = exact_condition(opcode, "ActiveUseSkill", &["0"]);
        for mode in [
            crate::engine::skill::action::SkillExecutionMode::Active,
            crate::engine::skill::action::SkillExecutionMode::DirectBig,
            crate::engine::skill::action::SkillExecutionMode::Device,
            crate::engine::skill::action::SkillExecutionMode::DeviceCard,
        ] {
            assert!(matches(&owner, 10, 0, mode));
        }
        assert!(!matches(
            &owner,
            10,
            0,
            crate::engine::skill::action::SkillExecutionMode::Nested,
        ));
        assert!(!matches(
            &owner,
            10,
            crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp.id(),
            crate::engine::skill::action::SkillExecutionMode::Active,
        ));
    }
    crate::test_support::init_config();
    let tagged = crate::engine::skill::condition::parse_conditions(
        crate::test_support::game_data(),
        "1021203#113&502203#0",
    );
    assert!(matches(
        &tagged[1],
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::Active,
    ));
    assert!(!matches(
        &tagged[1],
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::DeviceCard,
    ));
    assert!(matches(
        &exact_condition(501212, "UseHurtSkill", &[]),
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::Device,
    ));
    assert!(matches(
        &exact_condition(792209, "UseDeviceSkill", &[]),
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::Device,
    ));
    assert!(!matches(
        &exact_condition(792209, "UseDeviceSkill", &[]),
        10,
        0,
        crate::engine::skill::action::SkillExecutionMode::Active,
    ));
    assert!(!matches(
        &ally,
        crate::engine::manager::emitter::UID,
        0,
        crate::engine::skill::action::SkillExecutionMode::Active,
    ));
    assert!(!matches(
        &exact_condition(501212, "UseHurtSkill", &[]),
        crate::engine::manager::emitter::UID,
        0,
        crate::engine::skill::action::SkillExecutionMode::Active,
    ));
}

#[test]
fn active_use_skill_slot_zero_requires_a_slotted_skill() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    for opcode in [502202, 502210] {
        let condition = exact_condition(opcode, "ActiveUseSkill", &["0"]);
        for slot in [1, 2, 3] {
            assert!(
                condition_matches(
                    &condition,
                    10,
                    &[10],
                    None,
                    &pool,
                    TargetContext {
                        active_skill_source_uid: 10,
                        active_skill_slot: slot,
                        active_skill_is_attack: true,
                        active_skill_mode: crate::engine::skill::action::SkillExecutionMode::Active,
                        direct_skill_body: true,
                        ..Default::default()
                    },
                ),
                "opcode {opcode} should match active skill slot {slot}"
            );
        }
        assert!(
            !condition_matches(
                &condition,
                10,
                &[10],
                None,
                &pool,
                TargetContext {
                    active_skill_source_uid: 10,
                    active_skill_slot: -1,
                    active_skill_is_attack: true,
                    active_skill_mode: crate::engine::skill::action::SkillExecutionMode::Active,
                    direct_skill_body: true,
                    ..Default::default()
                },
            ),
            "opcode {opcode} must reject unslotted (-1) active casts"
        );
    }
}

#[test]
fn hurt_skill_reads_the_resolved_hit_before_its_triggering_skill() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let condition = exact_condition(501203, "UseHurtSkill", &[]);
    let emitter = crate::engine::manager::emitter::UID;
    assert!(pool.entity(emitter).is_some());
    for (hit_source_uid, hit_skill_is_attack, expected) in [
        (10, Some(true), true),
        (10, Some(false), false),
        (10, None, false),
        (emitter, Some(true), false),
    ] {
        assert_eq!(
            condition_matches(
                &condition,
                10,
                &[10],
                None,
                &pool,
                TargetContext {
                    active_skill_is_attack: false,
                    active_skill_source_uid: 10,
                    hit_source_uid,
                    hit_skill_is_attack,
                    ..Default::default()
                },
            ),
            expected
        );
    }
}

#[test]
fn hero_round_interval_alternates_from_its_configured_start_round() {
    init_config();
    let matches = |opcode, kind, current_round| {
        let condition = ParsedCondition {
            opcode,
            type_name: "HeroRoundInterval".into(),
            kind,
            raw_args: Vec::new(),
        };
        condition_matches(
            &condition,
            -1,
            &[-1],
            None,
            &TargetPool::default(),
            TargetContext {
                current_round,
                ..Default::default()
            },
        )
    };

    let current = |start_round, period| ParsedConditionKind::RoundInterval {
        start_round,
        period,
    };
    assert!(matches(45104, current(1, 2), 1));
    assert!(!matches(45104, current(1, 2), 2));
    assert!(matches(45104, current(1, 2), 3));
    assert!(!matches(45104, current(2, 2), 1));
    assert!(matches(45104, current(2, 2), 2));
    assert!(!matches(45104, current(2, 2), 3));
    assert!(matches(45101, current(11, 1), 11));
    assert!(matches(45101, current(11, 1), 12));
    assert!(matches(45101, current(2, 2), 2));
    assert!(!matches(45101, current(2, 2), 3));
    assert!(matches(45101, current(2, 2), 4));
    assert!(!matches(45101, current(2, 2), 5));
}

#[test]
fn received_specific_skill_requires_hit_target_match_and_accepts_assist_boss_rank_three() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-2),
                team_type: Some(1),
                current_hp: Some(1_000),
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1_000),
                skill_group1: vec![6300111, 6300112, 6300113],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let rank_two = exact_condition(66209, "UseSpecificSkill", &["5", "2"]);
    let rank_three = exact_condition(66209, "UseSpecificSkill", &["5", "3"]);

    // Defender's own rank-2 attack hitting an attacker must NOT satisfy defender's 66209.
    assert!(!conditions_match(
        std::slice::from_ref(&rank_two),
        -1,
        &[-1],
        None,
        &pool,
        TargetContext {
            active_skill_id: 6300112,
            active_skill_source_uid: -1,
            active_skill_rank: 2,
            hit_source_uid: -1,
            hit_target_uid: 10,
            ..Default::default()
        },
    ));

    // Assist boss (-2) rank-3 skill (370001002) hitting defender (-1) satisfies 66209#5#3.
    assert!(conditions_match(
        std::slice::from_ref(&rank_three),
        -1,
        &[-1],
        None,
        &pool,
        TargetContext {
            active_skill_id: 370001002,
            active_skill_source_uid: -2,
            active_skill_rank: 3,
            hit_source_uid: -2,
            hit_target_uid: -1,
            ..Default::default()
        },
    ));
}
