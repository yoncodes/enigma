use super::*;
use crate::engine::round::outcome::BattleOutcome;

#[test]
fn terminal_winner_settles_round_end_moxie_before_the_carrier_expires() {
    init_config();
    let owner = |uid: i64, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ex_point: Some(1),
        ex_point_max: Some(5),
        buffs: vec![BuffInfo {
            uid: Some(uid.abs() + 100),
            buff_id: Some(31390152),
            from_uid: Some(uid),
            duration: Some(1),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![owner(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.commit_terminal(BattleOutcome::Victory);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    run_finished_attacker_settlement(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 2);
    assert_eq!(managers.ex_point.get(-1), 1);
    assert_eq!(managers.buff.buff_id_amount(10, 31390152), 0);
}

#[test]
fn terminal_winner_releases_configured_round_end_heals() {
    init_config();
    let healer = |uid: i64, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(1),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(5_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        passive_skill: vec![30870161],
        buffs: vec![BuffInfo {
            uid: Some(uid.abs() + 100),
            buff_id: Some(30870131),
            from_uid: Some(uid),
            duration: Some(2),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![healer(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![healer(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.commit_terminal(BattleOutcome::Victory);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let result = run_finished_attacker_settlement(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
    )
    .unwrap();

    let heals = result.events.iter().filter_map(|event| match event {
        BattleEvent::HpHealed {
            source_uid,
            target_uid,
            amount,
            ..
        } => Some((*source_uid, *target_uid, *amount)),
        _ => None,
    });
    assert!(heals.eq([(10, 10, 500), (10, 10, 600)]));
    assert_eq!(managers.hp.current(10), 2_100);
    assert_eq!(managers.hp.current(-1), 1_000);
    assert_eq!(managers.terminal_outcome(), Some(BattleOutcome::Victory));
}

#[test]
fn terminal_v7_winner_completes_the_allied_round_skill() {
    init_config();
    let unit = |uid: i64, team_type, has_carrier: bool| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ex_point: Some(4),
        passive_skill: vec![31570141],
        buffs: has_carrier
            .then_some(BuffInfo {
                uid: Some(uid.abs() + 100),
                buff_id: Some(31570007),
                from_uid: Some(uid),
                duration: Some(3),
                ..Default::default()
            })
            .into_iter()
            .collect(),
        ..Default::default()
    };
    for (version, reward) in [(7, 1), (6, 0)] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![unit(10, 1, true), unit(11, 1, false)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![unit(-1, 2, true)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        assert!(managers.commit_terminal(BattleOutcome::Victory));
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let result = run_finished_attacker_settlement(
            &mut managers,
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(
            result
                .events
                .iter()
                .filter(|event| event.kind() == EventKind::SmallRoundEnd)
                .count(),
            1
        );
        assert_eq!(managers.ex_point.get(10), 4 + reward);
        assert_eq!(managers.buff.buff_id_amount(10, 31570003), 2 * reward);
        for uid in [11, -1] {
            assert_eq!(managers.ex_point.get(uid), 4);
            assert_eq!(managers.buff.buff_id_amount(uid, 31570003), 0);
        }
        assert_eq!(managers.terminal_outcome(), Some(BattleOutcome::Victory));
    }
}

#[test]
fn terminal_winner_settles_round_end_dot_before_duration_tick() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(200),
                    buff_id: Some(500107),
                    from_uid: Some(-1),
                    duration: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(0),
                attr: Some(HeroAttribute {
                    hp: Some(20_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    assert!(managers.commit_terminal(BattleOutcome::Victory));
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let result = run_finished_attacker_settlement(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
    )
    .unwrap();

    assert!(result.events.iter().any(|event| {
        matches!(
            event,
            BattleEvent::HpLost {
                source_uid: -1,
                target_uid: 10,
                amount: 1_500,
                ..
            }
        )
    }));
    assert_eq!(managers.hp.current(10), 8_500);
    assert_eq!(
        managers
            .buff
            .snapshot(10, 200)
            .and_then(|buff| buff.duration),
        Some(1)
    );
}

#[test]
fn finished_attacker_settlement_runs_assist_boss_round_end_skills() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                team_type: Some(1),
                position: Some(-1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                passive_skill: vec![12310014],
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(4),
                    num: Some(40),
                    max: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(0),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    assert!(managers.commit_terminal(BattleOutcome::Victory));
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let result = run_finished_attacker_settlement(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(managers.eureka.get(-1, 4).current, 60);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert!(
        steps
            .iter()
            .any(|step| crate::test_support::find_step(step, 12310014).is_some())
    );
}
