use super::*;

#[test]
fn periodic_wood_shell_checks_the_status_on_even_rounds() {
    let mut game = runtime(Fight {
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(10000),
                passive_skill: vec![71600078],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    // Advance a second copy from round one with no opening stacks.
    let mut without_shell = game.clone();
    game.start_round(None).unwrap();
    assert_eq!(game.managers.buff.buff_id_amount(-1, 7160019), 3);
    assert!(!game.managers.buff.has_buff_id(-1, 301));
    game.advance_round(BeginRoundRequest::default()).unwrap();
    assert!(!game.managers.buff.has_buff_id(-1, 7160019));
    assert!(game.managers.buff.has_buff_id(-1, 301));
    assert!(!game.managers.buff.has_buff_id(-1, 303));
    without_shell
        .advance_round(BeginRoundRequest::default())
        .unwrap();
    assert!(without_shell.managers.buff.has_buff_id(-1, 303));
    assert!(!without_shell.managers.buff.has_buff_id(-1, 301));
    game.advance_round(BeginRoundRequest::default()).unwrap();
    assert_eq!(game.managers.buff.buff_id_amount(-1, 7160019), 3);
}

#[test]
fn defender_round_start_interval_counts_starts_with_or_without_extra_rounds() {
    crate::test_support::init_config();
    for extra in [false, true] {
        let entity = |uid, team, hp| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team),
            current_hp: Some(hp),
            attr: Some(sonettobuf::HeroAttribute {
                hp: Some(hp),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut runtime = runtime(Fight {
            version: Some(7),
            cur_round: Some(1),
            attacker: Some(FightTeam {
                entitys: vec![entity(10, 1, 10_000)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    passive_skill: vec![103360263],
                    ..entity(-1, 2, 200_000_000)
                }],
                ..Default::default()
            }),
            ..Default::default()
        });
        let mut display = 1;
        for start in 1..=12_i32 {
            if extra && matches!(start, 4 | 10) {
                runtime.round_state.grant_extra_round(
                    crate::engine::mechanic::extra_round::ExtraRoundGrant::for_skill(
                        crate::engine::skill::action::SkillRequest {
                            source_uid: 10,
                            skill_id: 31460181,
                        },
                    ),
                );
            } else {
                display += 1;
            }
            let reply = runtime.advance_round(BeginRoundRequest::default()).unwrap();
            assert_eq!(reply.cur_round, Some(display));
            assert_eq!(
                runtime.managers.buff.buff_id_amount(-1, 109320116),
                (start - 10).max(0) * 2,
                "defender start {start}, extra rounds {extra}, display {display}"
            );
        }
    }
}

#[test]
fn defender_round_end_settlement_interval_counts_defender_rounds_across_extra_rounds() {
    crate::test_support::init_config();
    for extra in [false, true] {
        let entity = |uid, team, hp| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team),
            current_hp: Some(hp),
            attr: Some(sonettobuf::HeroAttribute {
                hp: Some(hp),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut runtime = runtime(Fight {
            version: Some(7),
            cur_round: Some(1),
            attacker: Some(FightTeam {
                entitys: vec![entity(10, 1, 10_000)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    passive_skill: vec![109320107],
                    ..entity(-1, 2, 200_000_000)
                }],
                ..Default::default()
            }),
            ..Default::default()
        });
        let mut display = 1;
        for round in 1..=6_i32 {
            if extra && round == 4 {
                runtime.round_state.grant_extra_round(
                    crate::engine::mechanic::extra_round::ExtraRoundGrant::for_skill(
                        crate::engine::skill::action::SkillRequest {
                            source_uid: 10,
                            skill_id: 31460181,
                        },
                    ),
                );
            } else {
                display += 1;
            }
            let reply = runtime.advance_round(BeginRoundRequest::default()).unwrap();
            assert_eq!(reply.cur_round, Some(display));
            if extra && round >= 4 {
                assert_eq!(
                    reply.cur_round,
                    Some(if round == 4 { 4 } else { round }),
                    "extra-round display clock at defender round {round}"
                );
            }
            let (expected_buff, unexpected_buff) = if round % 2 == 1 {
                (109320108, 109320106)
            } else {
                (109320106, 109320108)
            };
            assert!(
                runtime.managers.buff.has_buff_id(-1, expected_buff),
                "expected {expected_buff} at defender round {round}, extra={extra}"
            );
            assert!(
                !runtime.managers.buff.has_buff_id(-1, unexpected_buff),
                "unexpected {unexpected_buff} at defender round {round}, extra={extra}"
            );
        }
    }
}

#[test]
fn extra_round_mass_skill_does_not_inherit_previous_player_card_target() {
    crate::test_support::init_config();
    let entity = |uid, team, position, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(hp),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut attacker = entity(10, 1, 1, 10_000);
    attacker.skill_group1 = vec![31460211];
    let mut runtime = runtime(Fight {
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, 1, 500_000),
                entity(-2, 2, 2, 500_000),
                entity(-3, 2, 3, 500_000),
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.managers.card.resync_hand(vec![CardInfo {
        uid: Some(10),
        skill_id: Some(31460211),
        ..Default::default()
    }]);
    runtime.round_state.grant_extra_round(
        crate::engine::mechanic::extra_round::ExtraRoundGrant::for_skill(
            crate::engine::skill::action::SkillRequest {
                source_uid: 10,
                skill_id: 31460181,
            },
        ),
    );
    let reply = runtime
        .advance_round(BeginRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(2),
                param1: Some(1),
                to_id: Some(-3),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();

    let extra_step = reply
        .fight_step
        .iter()
        .find(|step| step.act_id == Some(31460181))
        .expect("extra-round mass skill should emit a fight step");
    assert_eq!(extra_step.to_id, Some(-1));
    let hit_order = extra_step
        .act_effect
        .iter()
        .filter(|effect| effect.hurt_info.is_some())
        .filter_map(|effect| effect.target_id)
        .collect::<Vec<_>>();
    assert_eq!(hit_order, vec![-1, -2, -3]);
}

#[test]
fn hero_round_interval_45100_counts_rounds_since_reserve_entry() {
    crate::test_support::init_config();
    let entity = |uid, team, position, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut opening_defeated = entity(-1, 2, 1, 10_000);
    opening_defeated.passive_skill = vec![116400140];
    let mut opening_alive = entity(-2, 2, 2, 10_000);
    opening_alive.passive_skill = vec![116400140];
    let mut reserve = entity(-4, 2, -1, 10_000);
    reserve.passive_skill = vec![116400140];
    let fight = Fight {
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 10_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![opening_defeated, opening_alive],
            sub_entitys: vec![reserve],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = runtime(fight);
    // Simulate reserve -4 entering during Round 4 after -1 is defeated via regular defender entry.
    runtime.managers.hp.lose(-1, 10_000, 0, None).unwrap();
    let promotions = runtime.managers.promote_reserves(&mut runtime.fight);
    assert_eq!(promotions.promotions().len(), 1);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&runtime.fight);
    let catalog = runtime.catalog.clone();
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let r4_context = crate::engine::skill::target::TargetContext {
        current_round: 4,
        ..Default::default()
    };
    crate::engine::runtime::schedule::run_defender_reserve_entries(
        crate::engine::runtime::drain::BattleAccess::new(
            &mut runtime.managers,
            &pool,
            &catalog,
            &mut determinism,
            r4_context,
        ),
        &promotions,
        &[-1],
    )
    .unwrap();
    assert_eq!(runtime.managers.entity.hero_round(-4, 4), 1);
    assert_eq!(runtime.managers.entity.hero_round(-4, 5), 2);
    assert_eq!(runtime.managers.entity.hero_round(-2, 5), 5);

    // At global Round 5 start, reserve -4 is on its 2nd field round (even -> Low Tide 119391032),
    // while alive opening defender -2 is on its 5th field round (odd -> High Tide 119391031).
    let live_pool = pool.runtime_view(&runtime.managers);
    let r5_context = crate::engine::skill::target::TargetContext {
        current_round: 5,
        ..Default::default()
    };
    let _ = crate::engine::runtime::schedule::run_round_start_split(
        &mut runtime.managers,
        &live_pool,
        &catalog,
        &mut determinism,
        r5_context,
        1,
    )
    .unwrap();
    assert!(runtime.managers.buff.has_buff_id(-4, 119391032));
    assert!(!runtime.managers.buff.has_buff_id(-4, 119391031));
    assert!(runtime.managers.buff.has_buff_id(-2, 119391031));
    assert!(!runtime.managers.buff.has_buff_id(-2, 119391032));
}

#[test]
fn advance_round_records_active_round_as_entry_round_for_reserve_promotion() {
    crate::test_support::init_config();
    let entity = |uid, team, position, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut opening_defeated = entity(-1, 2, 1, 10_000);
    opening_defeated.passive_skill = vec![116400140];
    let mut opening_alive = entity(-2, 2, 2, 10_000);
    opening_alive.passive_skill = vec![116400140];
    let mut reserve = entity(-5, 2, -1, 10_000);
    reserve.passive_skill = vec![116400140];
    let mut runtime = runtime(Fight {
        version: Some(7),
        cur_round: Some(4),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 10_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![opening_defeated, opening_alive],
            sub_entitys: vec![reserve],
            ..Default::default()
        }),
        ..Default::default()
    });
    // Defeat -1 before resolving Round 4 so -5 promotes during Round 4 and then enters
    // Round 5 start (nextRoundBeginStep) on its 2nd field round (Low Tide 119391032).
    runtime.managers.hp.lose(-1, 10_000, 0, None).unwrap();
    let reply = runtime.advance_round(BeginRoundRequest::default()).unwrap();
    assert_eq!(reply.cur_round, Some(5));
    assert_eq!(runtime.managers.entity.hero_round(-5, 4), 1);
    assert_eq!(runtime.managers.entity.hero_round(-5, 5), 2);
    assert!(runtime.managers.buff.has_buff_id(-5, 119391032));
    assert!(!runtime.managers.buff.has_buff_id(-5, 119391031));
    assert!(runtime.managers.buff.has_buff_id(-2, 119391031));
    assert!(!runtime.managers.buff.has_buff_id(-2, 119391032));
}

#[test]
fn extra_round_advances_hero_round_intervals_while_round_after_uses_display_round() {
    crate::test_support::init_config();
    let entity = |uid, team_type, position, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(hp),
        ex_point: Some(0),
        ex_point_max: Some(5),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut boss = entity(-1, 2, 1, 10_000);
    // 119391031: 45100#2#1 -> High Tide (119391031), 45100#2#2 -> Low Tide (119391032).
    // 116362110: 727100#4&727100#5! -> 116362004 (active only while display cur_round == 4).
    boss.passive_skill = vec![119391031, 116362110];
    let mut runtime = runtime(Fight {
        version: Some(7),
        cur_round: Some(4),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 10_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![boss],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.round_state.grant_extra_round(
        crate::engine::mechanic::extra_round::ExtraRoundGrant::for_skill(
            crate::engine::skill::action::SkillRequest {
                source_uid: 10,
                skill_id: 31460221,
            },
        ),
    );

    // R4 -> Extra Round: display cur_round stays 4 (so 727100 grants 116362004), while
    // elapsed_round advances to 5 (so 45100#2#1 grants High Tide 119391031, not Low Tide,
    // and 45101#2#2 skips on elapsed_round == 5).
    let extra = runtime.advance_round(BeginRoundRequest::default()).unwrap();
    assert_eq!(extra.cur_round, Some(4));
    assert_eq!(runtime.managers.entity.elapsed_round(), 5);
    assert!(runtime.managers.buff.has_buff_id(-1, 119391031));
    assert!(!runtime.managers.buff.has_buff_id(-1, 119391032));
    assert!(runtime.managers.buff.has_buff_id(-1, 116362004));

    let pool = crate::engine::skill::target::TargetPool::from_fight(&runtime.fight);
    let extra_ctx = crate::engine::skill::target::TargetContext {
        current_round: 4,
        ..Default::default()
    };
    let raw_args = vec!["2".to_owned(), "2".to_owned()];
    let round_start_even = crate::engine::skill::condition::ParsedCondition {
        opcode: 45101,
        type_name: "HeroRoundInterval".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(
            45101,
            "HeroRoundInterval",
            &raw_args,
        )
        .unwrap(),
        raw_args,
    };
    assert!(
        !crate::engine::skill::condition::evaluate::conditions_match(
            std::slice::from_ref(&round_start_even),
            0,
            &[0],
            Some(&runtime.managers),
            &pool,
            extra_ctx,
        )
    );

    // Extra Round -> Standard R5: display cur_round advances to 5, elapsed_round advances to 6
    // (so 45100#2#2 grants Low Tide 119391032 and 45101#2#2 fires on elapsed_round == 6).
    let next = runtime.advance_round(BeginRoundRequest::default()).unwrap();
    assert_eq!(next.cur_round, Some(5));
    assert_eq!(runtime.managers.entity.elapsed_round(), 6);
    assert!(runtime.managers.buff.has_buff_id(-1, 119391032));
    assert!(!runtime.managers.buff.has_buff_id(-1, 119391031));
    let r5_ctx = crate::engine::skill::target::TargetContext {
        current_round: 5,
        ..Default::default()
    };
    assert!(crate::engine::skill::condition::evaluate::conditions_match(
        std::slice::from_ref(&round_start_even),
        0,
        &[0],
        Some(&runtime.managers),
        &pool,
        r5_ctx,
    ));
}
