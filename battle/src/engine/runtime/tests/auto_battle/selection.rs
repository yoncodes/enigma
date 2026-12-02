use super::*;

#[test]
fn auto_round_heals_an_ally_below_eighty_percent_before_attacking() {
    let hand = || {
        vec![
            hand_card(11, 30820111, false),
            hand_card(11, 30820121, false),
        ]
    };

    let hurt = support_runtime(500, hand());
    let reply = hurt.plan_auto_round(&AutoRoundRequest::default());
    assert_eq!(reply.opers.len(), 1);
    assert_eq!(
        (reply.opers[0].param1, reply.opers[0].to_id),
        (Some(2), Some(11))
    );

    let healthy = support_runtime(1_000, hand());
    let reply = healthy.plan_auto_round(&AutoRoundRequest::default());
    assert_eq!(reply.opers[0].param1, Some(1));
}

#[test]
fn auto_round_sees_a_planned_heal_before_choosing_the_next_card() {
    let mut healer = team_hero(11, 3082, 1_000, [30820111, 30820121]);
    healer.attr = Some(HeroAttribute {
        hp: Some(1_000),
        attack: Some(1_000),
        ..Default::default()
    });
    let mut runtime = team_runtime(
        vec![team_hero(10, 3023, 790, [30230111, 30230121]), healer],
        vec![
            hand_card(11, 30820121, false),
            hand_card(10, 30230111, false),
            hand_card(11, 30820121, false),
        ],
    );
    runtime.round_state.act_point = 2;

    let reply = runtime.plan_auto_round(&AutoRoundRequest::default());

    let played: Vec<_> = reply
        .opers
        .iter()
        .map(|oper| (oper.param1, oper.to_id))
        .collect();
    assert_eq!(played, vec![(Some(1), Some(10)), (Some(1), Some(-1))]);
}

#[test]
fn auto_round_prefers_an_explicit_counter_card_over_an_attack() {
    let runtime = team_runtime(
        vec![team_hero(10, 3123, 1_000, [312301142, 312301242])],
        vec![
            hand_card(10, 312301142, false),
            hand_card(10, 312301242, false),
        ],
    );

    let reply = runtime.plan_auto_round(&AutoRoundRequest::default());

    assert_eq!(reply.opers[0].param1, Some(2));
}

#[test]
fn auto_round_prefers_hp_redistribution_setup_over_an_attack() {
    let mut fatutu = team_hero(10, 3109, 1_000, [31090111, 31090121]);
    fatutu.buffs.push(sonettobuf::BuffInfo {
        uid: Some(20),
        buff_id: Some(31090111),
        layer: Some(8),
        ..Default::default()
    });
    let runtime = team_runtime(
        vec![fatutu, team_hero(11, 3124, 1_000, [312431212, 312451115])],
        vec![
            hand_card(10, 31090111, false),
            hand_card(10, 31090121, false),
        ],
    );

    let reply = runtime.plan_auto_round(&AutoRoundRequest::default());
    assert_eq!(reply.opers[0].param1, Some(2));
}

#[test]
fn auto_ally_aim_rolls_only_for_legal_allies() {
    use crate::engine::auto_battle::ally_aim::ObservedAllyAim;

    let mut fatutu = team_hero(10, 3109, 1_000, [31090111, 31090121]);
    fatutu.skill_group2.push(31090122);
    fatutu.buffs.push(sonettobuf::BuffInfo {
        uid: Some(20),
        buff_id: Some(31090111),
        layer: Some(8),
        ..Default::default()
    });
    let ally = |uid| team_hero(uid, 3124, 1_000, [312431212, 312451115]);
    let mut runtime = runtime(Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![fatutu, ally(11), ally(12)],
            sub_entitys: vec![ally(13)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-1, 10_000)],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.managers.hp.lose(12, 1_000, -1, None);
    let skills = [31090121, 31090122];
    runtime
        .managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: skills
                .into_iter()
                .map(|skill| hand_card(10, skill, false))
                .collect(),
            draw_pile: Vec::new(),
            deck_num: 0,
        }))
        .unwrap();
    runtime.extend_current_card_skill_roots();
    runtime.round_state.act_point = 2;

    let request = AutoRoundRequest::default();
    let mut rolled = std::collections::HashSet::new();
    for seed in 1..=12 {
        runtime.determinism = RoundDeterminism::with_seed(seed);
        let reply = runtime.auto_round_planner().plan(&request).unwrap();
        assert_eq!(reply.opers.len(), 2);
        rolled.extend(reply.opers.iter().map(|operation| operation.to_id));
    }
    assert_eq!(rolled, [Some(10), Some(11)].into());

    runtime.determinism = RoundDeterminism::with_seed(1);
    let next_roll = runtime.determinism.clone().card_random_index(97);
    let unseeded = runtime.try_plan_auto_round(&request).unwrap();
    assert_ne!(unseeded.opers[0].to_id, unseeded.opers[1].to_id);
    let other_ally = if unseeded.opers[0].to_id == Some(10) {
        11
    } else {
        10
    };
    let hand_index = unseeded.opers[0].param1.unwrap() as usize - 1;
    let seen = ObservedAllyAim {
        play_index: 0,
        hand_index,
        source_uid: 10,
        skill_id: skills[hand_index],
        aim_uid: other_ally,
    };
    let reply = runtime.plan_auto_with_ally_aims(&request, &[seen]).unwrap();
    assert_eq!(reply.opers[0].to_id, Some(other_ally));
    assert_eq!(reply.opers[1], unseeded.opers[1]);
    let request_with_ally = AutoRoundRequest {
        to_id: unseeded.opers[0].to_id,
        ..Default::default()
    };
    assert_eq!(
        runtime
            .plan_auto_with_ally_aims(&request_with_ally, &[seen])
            .unwrap()
            .opers[0]
            .to_id,
        request_with_ally.to_id
    );
    for aim_uid in [-1, 12, 13] {
        assert_eq!(
            runtime
                .plan_auto_with_ally_aims(&request, &[ObservedAllyAim { aim_uid, ..seen }])
                .unwrap(),
            unseeded
        );
    }
    assert_eq!(runtime.determinism.clone().card_random_index(97), next_roll);
    runtime
        .advance_round(BeginRoundRequest {
            opers: reply.opers,
            auto_oper: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert!(runtime.managers.buff.has_buff_id(10, 31090121));
    assert!(runtime.managers.buff.has_buff_id(11, 31090121));
}

#[test]
fn auto_replay_imports_only_an_eligible_card_after_the_observed_prefix() {
    use crate::engine::auto_battle::observed_card::{ObservedCardPick, ObservedQueuedCard};

    let mut runtime = team_runtime(
        vec![
            team_hero(10, 3120, 1_000, [31200111, 312001215]),
            team_hero(11, 3063, 1_000, [30630111, 30630121]),
            team_hero(12, 3114, 1_000, [31140111, 311401211]),
        ],
        vec![
            hand_card(10, 312001215, false),
            hand_card(11, 30630111, false),
            hand_card(12, 31140111, false),
        ],
    );
    runtime.round_state.act_point = 2;
    let request = AutoRoundRequest::default();
    let baseline = (1..=20)
        .find_map(|seed| {
            runtime.determinism = RoundDeterminism::with_seed(seed);
            let reply = runtime.try_plan_auto_round(&request).unwrap();
            (reply.opers[0].param3 == Some(31200231)).then_some(reply)
        })
        .expect("a seed must pick the counter option first");
    assert_eq!(baseline.opers[0].param1, Some(1));
    assert_eq!(baseline.opers[1].param1, Some(1));
    let mut choice = ObservedCardPick {
        prefix: vec![ObservedQueuedCard {
            operation: baseline.opers[0].clone(),
            source_uid: 10,
            skill_id: 31200231,
        }],
        hand_index: 1,
        source_uid: 12,
        skill_id: 31140111,
        target_uid: -1,
    };

    let reply = runtime
        .plan_auto_with_observations(&request, &[], Some(&choice))
        .unwrap();
    assert_eq!(reply.opers[0], baseline.opers[0]);
    assert_eq!(
        (reply.opers[1].param1, reply.opers[1].to_id),
        (Some(2), Some(-1))
    );
    choice.prefix[0].skill_id = 312001215;
    assert!(
        runtime
            .plan_auto_with_observations(&request, &[], Some(&choice))
            .is_err()
    );
    choice.prefix[0].skill_id = 31200231;
    choice.hand_index = 0;
    choice.source_uid = 11;
    assert!(
        runtime
            .plan_auto_with_observations(&request, &[], Some(&choice))
            .is_err()
    );
    assert_eq!(runtime.try_plan_auto_round(&request).unwrap(), baseline);
}

#[test]
fn auto_round_gives_every_hero_a_card_before_repeating_one() {
    let mut runtime = team_runtime(
        vec![
            team_hero(10, 3066, 1_000, [30660111, 30660121]),
            team_hero(11, 3074, 1_000, [30740111, 30740121]),
        ],
        vec![
            hand_card(10, 30660111, false),
            hand_card(10, 30660121, false),
            hand_card(11, 30740111, false),
        ],
    );
    runtime.round_state.act_point = 2;

    let reply = runtime.plan_auto_round(&AutoRoundRequest::default());

    let played: Vec<_> = reply.opers.iter().map(|oper| oper.param1).collect();
    assert_eq!(played, vec![Some(1), Some(2)]);
}

#[test]
fn auto_round_prepares_a_target_only_when_vulnerability_is_missing() {
    for (first_skill, marked, expected) in [
        (31470111, false, Some(1)),
        (31470111, true, Some(2)),
        (31470121, false, Some(2)),
    ] {
        let mut runtime = team_runtime(
            vec![
                team_hero(10, 3147, 1_000, [31470111, 31470121]),
                team_hero(11, 3063, 1_000, [30630111, 30630121]),
            ],
            vec![
                hand_card(10, first_skill, false),
                hand_card(10, 31470121, false),
                hand_card(11, 30630111, false),
            ],
        );
        runtime.round_state.act_point = 3;
        if marked {
            grant_buff(&mut runtime, 10, -1, 31470002);
            change_buff_duration(&mut runtime, -1, 31470002, -2);
        }
        let request = AutoRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(CardOpType::PlayCard.id()),
                param1: Some(1),
                to_id: Some(-1),
                ..Default::default()
            }],
            to_id: Some(-1),
        };

        let reply = runtime.plan_auto_round(&request);

        assert_eq!(reply.opers.len(), 2);
        assert_eq!(
            reply.opers[0].param1, expected,
            "first skill {first_skill}, marked {marked}"
        );
    }
}

#[test]
fn auto_round_puts_an_urgent_heal_before_other_heroes_first_cards() {
    for (ally_hp, expected) in [(500, (Some(1), Some(10))), (700, (Some(2), Some(-1)))] {
        let mut runtime = team_runtime(
            vec![
                team_hero(10, 3066, ally_hp, [30660111, 30660121]),
                team_hero(11, 3082, 1_000, [30820111, 30820121]),
            ],
            vec![
                hand_card(11, 30820111, false),
                hand_card(11, 30820121, false),
                hand_card(10, 30660111, false),
            ],
        );
        runtime.round_state.act_point = 2;
        let request = AutoRoundRequest {
            opers: vec![BeginRoundOper {
                oper_type: Some(CardOpType::PlayCard.id()),
                param1: Some(1),
                to_id: Some(-1),
                ..Default::default()
            }],
            to_id: Some(-1),
        };

        let reply = runtime.plan_auto_round(&request);

        assert_eq!(reply.opers.len(), 1, "ally hp {ally_hp}");
        assert_eq!(
            (reply.opers[0].param1, reply.opers[0].to_id),
            expected,
            "ally hp {ally_hp}"
        );
    }
}

#[test]
fn auto_round_skips_buffs_every_target_already_holds() {
    let team = || {
        vec![
            team_hero(10, 3091, 1_000, [30910111, 30910121]),
            team_hero(11, 3072, 500, [30720111, 30720121]),
        ]
    };
    let grant = |runtime: &mut BattleRuntime, target_uid, buff_ids: &[i32]| {
        for &buff_id in buff_ids {
            grant_buff(runtime, 10, target_uid, buff_id);
        }
    };

    let mut runtime = team_runtime(
        vec![
            team_hero(10, 3106, 1_000, [31060111, 31060121]),
            team_hero(11, 3072, 500, [30720111, 30720121]),
        ],
        vec![hand_card(10, 31060121, false)],
    );
    grant(&mut runtime, 11, &[31060002]);
    let reply = runtime.plan_auto_round(&AutoRoundRequest::default());
    assert_eq!(reply.opers[0].to_id, Some(10));

    let lorelei = [30910111, 30910121];
    let mut runtime = team_runtime(
        team(),
        vec![
            hand_card(10, 30910121, false),
            hand_card(11, 30720121, false),
        ],
    );
    grant(&mut runtime, 10, &lorelei);
    grant(&mut runtime, 11, &lorelei);
    let reply = runtime.plan_auto_round(&AutoRoundRequest::default());
    assert_eq!(reply.opers[0].param1, Some(2));
}

#[test]
fn auto_round_never_puts_debuff_cards_last() {
    let mut runtime = team_runtime(
        vec![
            team_hero(10, 3098, 1_000, [30980111, 30980121]),
            team_hero(11, 3091, 1_000, [30910111, 30910121]),
        ],
        vec![
            hand_card(10, 30980121, false),
            hand_card(11, 30910121, false),
        ],
    );
    grant_buff(&mut runtime, 10, -1, 30980121);

    let reply = runtime.plan_auto_round(&AutoRoundRequest::default());

    assert_eq!(reply.opers[0].param1, Some(1));
}

#[test]
fn auto_round_ignores_conditional_buffs_when_judging_redundancy() {
    let mut runtime = team_runtime(
        vec![
            team_hero(10, 3087, 1_000, [30870111, 30870121]),
            team_hero(11, 3091, 1_000, [30910111, 30910121]),
        ],
        vec![
            hand_card(10, 30870111, false),
            hand_card(11, 30910121, false),
        ],
    );
    for target_uid in [10, 11] {
        for buff_id in [30870111, 30870121] {
            grant_buff(&mut runtime, 10, target_uid, buff_id);
        }
    }

    let reply = runtime.plan_auto_round(&AutoRoundRequest::default());

    assert_eq!(reply.opers[0].param1, Some(1));
}
