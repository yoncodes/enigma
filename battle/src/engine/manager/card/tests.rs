use super::*;
use rand::{SeedableRng, rngs::StdRng};
use sonettobuf::{Fight, FightEntityInfo, FightTeam};

mod ai_cleanup;

#[test]
fn opening_deal_uses_the_layout_for_round_start_temporary_grants() {
    use crate::engine::{
        fight::versions::FightVersion,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    let initial = CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        ..Default::default()
    };
    let grant = CardAddTemporary {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(10001, "AdrenalineAddCard"),
        },
        target_uid: 10,
        skill_id: 101,
        hero_id: Some(1),
        reserve_id: 0,
        team_type: 1,
        kind: TemporaryCardKind::RoundStartSkill3,
    };
    for (layout, separately_granted) in [(FightVersion::V6, false), (FightVersion::V7, true)] {
        let mut manager = CardManager::new(vec![initial.clone()]);
        manager.begin_opening_deal(layout);
        let generated = manager
            .execute_command(CardCommand::AddTemporary(grant))
            .unwrap();
        let configured = manager
            .execute_command(CardCommand::AddTemporary(CardAddTemporary {
                skill_id: 102,
                kind: TemporaryCardKind::ConfiguredSkill3,
                ..grant
            }))
            .unwrap();

        assert_eq!(generated.kind, CardChangeKind::ConfiguredSkill3Added);
        let generated = generated.added.unwrap();
        let configured = configured.added.unwrap();
        let hand = [initial.clone(), generated, configured.clone()];
        assert_eq!(manager.hand(), &hand);
        if separately_granted {
            assert_eq!(
                manager.opening_deal().unwrap(),
                &[initial.clone(), configured]
            );
        } else {
            assert_eq!(manager.opening_deal().unwrap(), &hand);
        }
    }
}

#[test]
fn enemy_ai_selects_ultimates_from_current_resource_state() {
    let fight = |ex_point, ex_skill| Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(100),
                current_hp: Some(100),
                ex_point: Some(ex_point),
                ex_skill,
                skill_group1: vec![100],
                skill_group2: vec![200],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let resources = |fight: &Fight| {
        let mut ex_point = crate::engine::manager::ex_point::ExPointManager::default();
        ex_point.seed(fight);
        let mut eureka = crate::engine::manager::eureka::EurekaManager::default();
        eureka.seed(fight);
        (ex_point, eureka)
    };

    let ready = fight(5, Some(900));
    let (ready_ex_point, ready_eureka) = resources(&ready);
    let mut ready_rng = StdRng::seed_from_u64(1);
    assert_eq!(
        ai::generate_ai_deck(&ready, &ready_ex_point, &ready_eureka, 0, &mut ready_rng)[0].skill_id,
        Some(900)
    );
    let mut extra_action_rng = StdRng::seed_from_u64(1);
    let extra_cards = ai::generate_ai_deck(
        &ready,
        &ready_ex_point,
        &ready_eureka,
        1,
        &mut extra_action_rng,
    );
    assert_eq!(extra_cards.len(), 2);
    assert_eq!(extra_cards[0].skill_id, Some(900));
    assert!(matches!(extra_cards[1].skill_id, Some(100 | 200)));
    let mut reduced_action_rng = StdRng::seed_from_u64(1);
    assert!(
        ai::generate_ai_deck(
            &ready,
            &ready_ex_point,
            &ready_eureka,
            -1,
            &mut reduced_action_rng,
        )
        .is_empty()
    );
    let mut no_skill = ready.clone();
    let enemy = &mut no_skill.defender.as_mut().unwrap().entitys[0];
    enemy.skill_group1.clear();
    enemy.skill_group2.clear();
    enemy.ex_skill = None;
    let (no_skill_ex_point, no_skill_eureka) = resources(&no_skill);
    let mut no_skill_rng = StdRng::seed_from_u64(1);
    assert!(
        ai::generate_ai_deck(
            &no_skill,
            &no_skill_ex_point,
            &no_skill_eureka,
            1,
            &mut no_skill_rng,
        )
        .is_empty()
    );

    let mut mixed = ready.clone();
    mixed
        .defender
        .as_mut()
        .unwrap()
        .entitys
        .push(FightEntityInfo {
            uid: Some(-2),
            model_id: Some(200),
            current_hp: Some(100),
            ..Default::default()
        });
    let (mixed_ex_point, mixed_eureka) = resources(&mixed);
    let mut mixed_rng = StdRng::seed_from_u64(1);
    assert_eq!(
        ai::generated_ai_action_count(&mixed, &mixed_ex_point, &mixed_eureka, 1),
        3
    );
    let mixed_cards =
        ai::generate_ai_deck(&mixed, &mixed_ex_point, &mixed_eureka, 1, &mut mixed_rng);
    assert_eq!(mixed_cards.len(), 3);
    assert_eq!(mixed_cards[0].skill_id, Some(900));
    let mut mixed_normals = mixed_cards[1..]
        .iter()
        .filter_map(|card| card.skill_id)
        .collect::<Vec<_>>();
    mixed_normals.sort_unstable();
    assert_eq!(mixed_normals, vec![100, 200]);

    let fallback = fight(5, None);
    let (fallback_ex_point, fallback_eureka) = resources(&fallback);
    let mut fallback_rng = StdRng::seed_from_u64(1);
    assert!(matches!(
        ai::generate_ai_deck(
            &fallback,
            &fallback_ex_point,
            &fallback_eureka,
            0,
            &mut fallback_rng
        )[0]
        .skill_id,
        Some(100 | 200)
    ));

    let stale_fight = fight(5, Some(900));
    let (spent_ex_point, spent_eureka) = resources(&fight(0, Some(900)));
    let mut spent_rng = StdRng::seed_from_u64(1);
    assert!(matches!(
        ai::generate_ai_deck(
            &stale_fight,
            &spent_ex_point,
            &spent_eureka,
            0,
            &mut spent_rng
        )[0]
        .skill_id,
        Some(100 | 200)
    ));
}

#[test]
fn every_alive_enemy_contributes_an_action_before_ap_reductions() {
    let part = |uid, position, skills: Vec<i32>| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(100),
        skill_group1: skills,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                part(-2, 1, Vec::new()),
                part(-4, 2, vec![40840711]),
                part(-3, 3, vec![40840811]),
                part(-5, 4, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut ex_point = crate::engine::manager::ex_point::ExPointManager::default();
    ex_point.seed(&fight);
    let mut eureka = crate::engine::manager::eureka::EurekaManager::default();
    eureka.seed(&fight);
    let deck = |extra| {
        ai::generate_ai_deck(
            &fight,
            &ex_point,
            &eureka,
            extra,
            &mut StdRng::seed_from_u64(1),
        )
        .iter()
        .map(|card| (card.uid.unwrap(), card.skill_id.unwrap()))
        .collect::<Vec<_>>()
    };

    assert_eq!(
        ai::generated_ai_action_count(&fight, &ex_point, &eureka, -2),
        2
    );
    assert_eq!(deck(-2), vec![(-4, 40840711), (-3, 40840811)]);
    assert_eq!(
        ai::generated_ai_action_count(&fight, &ex_point, &eureka, -3),
        1
    );
    assert_eq!(deck(-3), vec![(-4, 40840711)]);
}

#[test]
fn enemy_ai_selects_boss_ultimate_from_full_named_power() {
    let fight = |power| Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ex_point: Some(0),
                ex_skill: Some(900),
                skill_group1: vec![100],
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(
                        crate::engine::manager::eureka::PowerType::ZongMaoBossEnergy.id(),
                    ),
                    num: Some(power),
                    max: Some(3),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    for (power, expected) in [(2, 100), (3, 900)] {
        let fight = fight(power);
        let mut ex_point = crate::engine::manager::ex_point::ExPointManager::default();
        ex_point.seed(&fight);
        let mut eureka = crate::engine::manager::eureka::EurekaManager::default();
        eureka.seed(&fight);
        let mut rng = StdRng::seed_from_u64(1);
        assert_eq!(
            ai::generate_ai_deck(&fight, &ex_point, &eureka, 0, &mut rng)[0].skill_id,
            Some(expected)
        );
    }
}

#[test]
fn generated_ai_targets_follow_configured_skill_side() {
    use crate::engine::{
        manager::hp::{HpCommand, HpKill},
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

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
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let mut catalog = crate::engine::skill::effect::SkillEffectCatalog::default();
    for skill_id in [301, 401] {
        catalog.insert(crate::engine::skill::effect::slot::ParsedSkillEffect {
            skill_id,
            slots: Vec::new(),
        });
    }
    catalog.insert_logic_target(301, 101);
    catalog.insert_logic_target(401, 201);
    let mut cards = vec![
        CardInfo {
            uid: Some(-1),
            skill_id: Some(301),
            target_uid: Some(11),
            ..Default::default()
        },
        CardInfo {
            uid: Some(-2),
            skill_id: Some(401),
            target_uid: Some(10),
            ..Default::default()
        },
    ];

    ai::resolve_configured_targets(
        &fight,
        &managers,
        &catalog,
        &crate::engine::runtime::determinism::RoundDeterminism::default(),
        &mut cards,
    )
    .unwrap();

    assert_eq!(cards[0].target_uid, Some(-1));
    assert_eq!(cards[1].target_uid, Some(10));

    let error = ai::resolve_configured_targets(
        &fight,
        &managers,
        &catalog,
        &crate::engine::runtime::determinism::RoundDeterminism::default(),
        &mut [CardInfo {
            uid: Some(-1),
            skill_id: Some(501),
            target_uid: Some(10),
            ..Default::default()
        }],
    )
    .unwrap_err();
    assert!(error.contains("missing from the effect catalog"));

    catalog.insert(crate::engine::skill::effect::slot::ParsedSkillEffect {
        skill_id: 501,
        slots: Vec::new(),
    });
    let error = ai::resolve_configured_targets(
        &fight,
        &managers,
        &catalog,
        &crate::engine::runtime::determinism::RoundDeterminism::default(),
        &mut [CardInfo {
            uid: Some(-1),
            skill_id: Some(501),
            target_uid: Some(10),
            ..Default::default()
        }],
    )
    .unwrap_err();
    assert!(error.contains("has no configured target"));

    managers
        .execute_hp(HpCommand::Kill(HpKill {
            origin: CommandOrigin {
                domain: RuleDomain::Lifecycle,
                key: DefinitionKey::new(0, "TestOwnerDeath"),
            },
            source_uid: -1,
            target_uid: -1,
            config_effect: 1,
        }))
        .unwrap();
    catalog.insert_logic_target(301, 103);
    let mut cards = [CardInfo {
        uid: Some(-1),
        skill_id: Some(301),
        target_uid: Some(10),
        ..Default::default()
    }];

    ai::resolve_configured_targets(
        &fight,
        &managers,
        &catalog,
        &crate::engine::runtime::determinism::RoundDeterminism::default(),
        &mut cards,
    )
    .unwrap();

    assert_eq!(cards[0].target_uid, Some(-1));
}

#[test]
fn enemy_ai_uses_both_skill_groups_and_pairs_distinct_skills_for_extra_actions() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(100),
                current_hp: Some(100),
                skill_group1: vec![100],
                skill_group2: vec![200],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut ex_point = crate::engine::manager::ex_point::ExPointManager::default();
    ex_point.seed(&fight);
    let eureka = crate::engine::manager::eureka::EurekaManager::default();

    let single_picks = (0..32)
        .map(|seed| {
            let mut rng = StdRng::seed_from_u64(seed);
            ai::generate_ai_deck(&fight, &ex_point, &eureka, 0, &mut rng)[0]
                .skill_id
                .unwrap()
        })
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(
        single_picks,
        [100, 200]
            .into_iter()
            .collect::<std::collections::HashSet<_>>()
    );

    for seed in 0..16 {
        let mut rng = StdRng::seed_from_u64(seed);
        let cards = ai::generate_ai_deck(&fight, &ex_point, &eureka, 1, &mut rng);
        assert_eq!(cards.len(), 2);
        let mut skills = cards
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>();
        skills.sort_unstable();
        assert_eq!(skills, vec![100, 200]);
    }
}

#[test]
fn enemy_ai_orders_ultimates_before_normal_actions_and_never_duplicates_ultimates() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    position: Some(1),
                    current_hp: Some(100),
                    ex_point: Some(0),
                    ex_skill: Some(901),
                    skill_group1: vec![101],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    position: Some(2),
                    current_hp: Some(100),
                    ex_point: Some(5),
                    ex_skill: Some(902),
                    skill_group1: vec![201],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut ex_point = crate::engine::manager::ex_point::ExPointManager::default();
    ex_point.seed(&fight);
    let eureka = crate::engine::manager::eureka::EurekaManager::default();
    let mut rng = StdRng::seed_from_u64(7);
    let cards = ai::generate_ai_deck(&fight, &ex_point, &eureka, 0, &mut rng);
    assert_eq!(
        cards
            .iter()
            .map(|card| (card.uid.unwrap(), card.skill_id.unwrap()))
            .collect::<Vec<_>>(),
        vec![(-2, 902), (-1, 101)]
    );

    let ult_only = Fight {
        attacker: fight.attacker,
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ex_point: Some(5),
                ex_skill: Some(900),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut ult_only_ex = crate::engine::manager::ex_point::ExPointManager::default();
    ult_only_ex.seed(&ult_only);
    assert_eq!(
        ai::generated_ai_action_count(&ult_only, &ult_only_ex, &eureka, 2),
        1
    );
    let mut ult_rng = StdRng::seed_from_u64(7);
    let ult_cards = ai::generate_ai_deck(&ult_only, &ult_only_ex, &eureka, 2, &mut ult_rng);
    assert_eq!(ult_cards.len(), 1);
    assert_eq!(ult_cards[0].skill_id, Some(900));
}

#[test]
fn enemy_ai_target_resolution_samples_unordered_allies_and_preserves_priority_rules() {
    let player = |uid, position, attack| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(1),
        current_hp: Some(100),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let enemy = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(2),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![player(10, 1, 200), player(11, 2, 900)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-1, 1), enemy(-2, 2), enemy(-3, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let mut catalog = crate::engine::skill::effect::SkillEffectCatalog::default();
    for skill_id in [301, 401] {
        catalog.insert(crate::engine::skill::effect::slot::ParsedSkillEffect {
            skill_id,
            slots: Vec::new(),
        });
    }
    catalog.insert_logic_target(301, 101);
    catalog.insert_logic_target(401, 207);

    let mut ally_targets = std::collections::HashSet::new();
    for seed in 0..32 {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut cards = vec![
            CardInfo {
                uid: Some(-1),
                skill_id: Some(301),
                target_uid: Some(10),
                ..Default::default()
            },
            CardInfo {
                uid: Some(-2),
                skill_id: Some(401),
                target_uid: Some(10),
                ..Default::default()
            },
        ];
        ai::resolve_configured_targets_with_rng(
            &fight,
            &managers,
            &catalog,
            &crate::engine::runtime::determinism::RoundDeterminism::default(),
            &mut cards,
            &mut rng,
        )
        .unwrap();
        ally_targets.insert(cards[0].target_uid.unwrap());
        assert_eq!(cards[1].target_uid, Some(11));
    }
    assert_eq!(
        ally_targets,
        [-1, -2, -3]
            .into_iter()
            .collect::<std::collections::HashSet<_>>()
    );
}

#[test]
fn moves_cards_before_playing() {
    let mut cards = CardManager::new(vec![card(10, 100), card(11, 200), card(12, 300)]);

    cards.move_card(0, 2);
    let expected_anchor = cards.hand_anchor(0, 11);
    let plan = cards.play_card(0, Some(-1), None, None, None);

    assert_eq!(
        plan,
        Some(PlayedCard {
            target_uid: Some(-1),
            card_index: 1,
            history_index: 0,
            hand_index: Some(0),
            hand_anchor: expected_anchor,
            skill_id: 200,
            judged_rank: None,
            ultimate_rank: None,
            uses_action_point: false,
            rank_change_pending: false,
            rewritten: false,
            card: card(11, 200),
            caster_uid: 11,
            recorded_skill: None,
        })
    );
    assert_eq!(
        cards.hand().iter().map(|card| card.uid).collect::<Vec<_>>(),
        vec![Some(12), Some(10)]
    );
    assert_eq!(cards.played()[0].skill_id, 200);
    assert_eq!(
        cards
            .committed_hand()
            .iter()
            .map(|card| card.uid)
            .collect::<Vec<_>>(),
        vec![Some(11), Some(12), Some(10)]
    );
    assert_eq!(cards.played_skill_counts(11), vec![(200, 1)]);
}

#[test]
fn fight_step_card_index_is_play_order_not_hand_slot() {
    let mut cards = CardManager::new(vec![card(10, 100), card(11, 200), card(12, 300)]);

    let first = cards.play_card(0, None, None, None, None).unwrap();
    let second = cards.play_card(1, None, None, None, None).unwrap();

    assert_eq!((first.card_index, second.card_index), (1, 2));
    assert_eq!((first.hand_index, second.hand_index), (Some(0), Some(2)));
}

#[test]
fn assist_action_takes_the_next_action_index() {
    let mut cards = CardManager::new(vec![card(10, 100), card(11, 200)]);
    let assist = cards.queue_assist_action(CardInfo {
        uid: Some(-1),
        skill_id: Some(370001001),
        ..Default::default()
    });
    let first = cards.play_card(0, None, None, None, None).unwrap();
    let second = cards.play_card(0, None, None, None, None).unwrap();

    assert_eq!(assist.card_index, 1);
    assert_eq!((first.card_index, second.card_index), (2, 3));
}

#[test]
fn last_action_index_counts_assist_actions() {
    let mut cards = CardManager::new(vec![card(10, 100), card(11, 200)]);
    assert_eq!(cards.last_action_index(), 0);
    cards.play_card(0, None, None, None, None).unwrap();
    cards.play_card(0, None, None, None, None).unwrap();
    let assist = cards.queue_assist_action(CardInfo {
        uid: Some(-1),
        skill_id: Some(370001001),
        ..Default::default()
    });

    assert_eq!(cards.last_action_index(), 3);
    assert_eq!(assist.card_index, 3);
}

#[test]
fn is_assist_action_matches_the_queued_assist_index_and_source() {
    let mut cards = CardManager::new(vec![card(10, 100)]);
    cards.play_card(0, None, None, None, None).unwrap();
    let assist = cards.queue_assist_action(CardInfo {
        uid: Some(-2),
        skill_id: Some(1251001),
        ..Default::default()
    });

    assert!(cards.is_assist_action(-2, assist.card_index));
    assert!(!cards.is_assist_action(-2, assist.card_index + 1));
    assert!(!cards.is_assist_action(10, assist.card_index));
    assert!(!cards.is_assist_action(-2, 1));
    assert!(!cards.is_assist_action(-2, 0));
}

#[test]
fn queued_rank_up_uses_the_cards_owner_skill_group() {
    let mut cards = CardManager::new(vec![card(10, 100), card(10, 100)]);
    cards.rank_up.insert((10, 100), 101);
    cards.rank_up.insert((10, 101), 102);
    cards.play_card(0, None, None, None, None).unwrap();
    let played = cards.play_card(0, None, None, None, None).unwrap();

    assert_eq!(cards.rank_up_played(played.card_index, 2, true), Some(102));
    assert_eq!(cards.played()[1].skill_id, 102);
    assert_eq!(cards.played()[1].card.skill_id, Some(100));
    assert_eq!(cards.played_skill_counts(10), [(100, 2)]);

    let changes = cards.resolve_played_ranks();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].card.skill_id, Some(102));
    assert!(changes[0].rewritten);
    assert_eq!(cards.played_skill_counts(10), [(100, 1), (102, 1)]);
}

#[test]
fn queue_preparation_changes_only_the_configured_following_cards() {
    use crate::engine::skill::{
        behavior::registry,
        effect::SkillEffectCatalog,
        rule::output::{BattleCommand, RuleOp},
    };
    crate::test_support::init_config();
    let emanation = 31340169;
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [emanation], []);
    let behavior = &catalog.get(emanation).unwrap().slots[0].behavior;
    let collect = registry::find(behavior)
        .unwrap()
        .collect_queue_preparation
        .unwrap();
    let ops = collect(1, behavior).unwrap();
    let [RuleOp::Command(BattleCommand::Card(command))] = ops.as_slice() else {
        panic!("expected one queued rank command");
    };

    let mut cards = CardManager::new(vec![
        card(10, emanation),
        card(11, 31200121),
        card(12, 300),
        card(13, 400),
        card(14, 500),
    ]);
    cards.rank_up.extend([
        ((11, 31200121), 31200122),
        ((12, 300), 301),
        ((13, 400), 401),
        ((14, 500), 501),
    ]);
    for chosen_skill_id in [None, Some(31200161), None, None, None] {
        cards
            .execute_command(CardCommand::Play(CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: 0,
                target_uid: None,
                chosen_skill_id,
                choice: None,
                recorded_skill: None,
            }))
            .unwrap();
    }

    let changes = cards.execute_command(command.clone()).unwrap();
    assert!(matches!(
        changes.rank_results.as_slice(),
        [CardRankResult::Failed(failure), CardRankResult::Changed(first), CardRankResult::Changed(second)]
            if failure.card_index == 2 && failure.requested_delta == 1
                && first.card_index == 3 && second.card_index == 4
    ));
    assert_eq!(
        cards
            .played()
            .iter()
            .map(|played| played.skill_id)
            .collect::<Vec<_>>(),
        [emanation, 31200161, 301, 401, 500]
    );
    assert_eq!(cards.played_skill_counts(11), [(31200161, 1)]);
    assert_eq!(cards.played_skill_counts(12), [(301, 1)]);
}

#[test]
fn selecting_an_alternate_skill_does_not_create_a_rank_change() {
    let mut cards = CardManager::new(vec![card(10, 100)]);

    let played = cards.play_card(0, None, Some(900), None, None).unwrap();

    assert_eq!(played.skill_id, 900);
    assert_eq!(played.card.skill_id, Some(100));
    assert!(cards.resolve_played_ranks().is_empty());
}

#[test]
fn chosen_skill_overrides_choice_card_skill() {
    let mut cards = CardManager::new(vec![card(10, 100)]);

    let plan = cards.play_card(0, None, Some(999), None, None);

    assert_eq!(plan.unwrap().skill_id, 999);
}

#[test]
fn card_energy_only_changes_basic_incantations() {
    let mut basic = card(10, 100);
    basic.card_effect = Some(1);
    let mut ultimate = card(10, 200);
    ultimate.card_effect = Some(0);
    let mut temp = basic.clone();
    temp.temp_card = Some(true);
    let mut cards = CardManager::new(vec![basic, ultimate, temp]);

    cards.add_basic_card_energy(-1, 1);

    assert_eq!(
        cards
            .hand()
            .iter()
            .map(|card| card.energy)
            .collect::<Vec<_>>(),
        vec![Some(-1), None, None]
    );
}

#[test]
fn clearing_card_energy_updates_the_owned_hand() {
    let mut first = card(10, 100);
    first.energy = Some(3);
    let mut second = card(11, 200);
    second.energy = Some(1);
    let mut cards = CardManager::new(vec![first, second]);

    cards.clear_energy();

    assert!(cards.hand().iter().all(|card| card.energy == Some(0)));
}

#[test]
fn universal_card_cannot_merge_a_lorenz_rewritten_card() {
    let universal = card(0, UniversalCardSkill::RankOne.id());
    let mut rewritten = card(10, 100);
    rewritten.enchants.push(sonettobuf::CardEnchant {
        enchant_id: Some(EnchantedType::Lorenz.id()),
        ..Default::default()
    });
    let mut cards = CardManager::new(vec![universal, rewritten]);
    cards.rank_up.insert((10, 100), 101);

    assert_eq!(cards.use_universal(0, 1), None);
    assert_eq!(cards.hand().len(), 2);
}

#[test]
fn captured_choice_prefers_the_client_slot_between_duplicate_sources() {
    let source = card(10, 100);
    let mut cards = CardManager::new(vec![source.clone(), card(11, 200), source.clone()]);

    let plan = cards.play_card(
        0,
        Some(-1),
        None,
        Some(CardPlayChoice {
            source,
            played: card(12, 999),
        }),
        None,
    );

    assert_eq!(plan.unwrap().skill_id, 999);
    assert_eq!(cards.hand(), &[card(11, 200), card(10, 100)]);
}

#[test]
fn captured_choice_does_not_replace_manager_owned_card_identity() {
    let mut cards = CardManager::new(vec![card(10, 100)]);
    let captured = card(10, 200);

    let played = cards
        .play_card(
            0,
            Some(-1),
            None,
            Some(CardPlayChoice {
                source: captured.clone(),
                played: captured.clone(),
            }),
            None,
        )
        .unwrap();

    assert_eq!(played.card, card(10, 100));
    assert_eq!(played.caster_uid, 10);
    assert_eq!(played.skill_id, 200);
    assert!(cards.hand().is_empty());
}

#[test]
fn rewritten_choice_keeps_consumed_card_and_resolved_caster_distinct() {
    let source = card(10, 100);
    let mut cards = CardManager::new(vec![source.clone()]);

    let played = cards
        .play_card(
            0,
            Some(-1),
            None,
            Some(CardPlayChoice {
                source: card(20, 200),
                played: card(20, 200),
            }),
            None,
        )
        .unwrap();

    assert_eq!(played.card, source);
    assert_eq!(played.caster_uid, 20);
    assert_eq!(played.skill_id, 200);
    assert!(cards.hand().is_empty());
    assert_eq!(cards.played_skill_counts(10), Vec::new());
    assert_eq!(cards.played_skill_counts(20), vec![(200, 1)]);
}

#[test]
fn wire_temp_card_uid_does_not_erase_its_manager_owned_caster() {
    let source = precast_card(10, 900);
    let wire = temp_card(900);
    assert_eq!(source.card_effect, None);
    assert_eq!(wire.card_effect, None);
    let mut cards = CardManager::new(vec![source.clone()]);

    let played = cards
        .play_card(
            0,
            Some(-1),
            None,
            Some(CardPlayChoice {
                source: wire.clone(),
                played: wire,
            }),
            None,
        )
        .unwrap();

    assert_eq!(played.card, source);
    assert_eq!(played.skill_id, 900);
}

#[test]
fn recorded_skill_survives_action_queue_card_removal() {
    let recorded = crate::engine::skill::action::SkillRequest {
        source_uid: 11,
        skill_id: 200,
    };
    let mut cards = CardManager::new(vec![card(10, 900), card(11, 200)]);

    let ultimate = cards
        .play_card(0, None, None, None, Some(recorded))
        .unwrap();
    cards.play_card(0, None, None, None, None).unwrap();

    assert_eq!(ultimate.recorded_skill, Some(recorded));
    assert!(cards.hand().is_empty());

    let mut cards = CardManager::new(vec![card(10, 900)]);
    let spoofed = cards
        .play_card(
            0,
            None,
            None,
            None,
            Some(crate::engine::skill::action::SkillRequest {
                source_uid: 11,
                skill_id: 200,
            }),
        )
        .unwrap();
    assert_eq!(spoofed.recorded_skill, None);
}

#[test]
fn team_card_is_playable_without_counting_as_a_hand_card() {
    let team_card = card(10, 900);
    let mut cards = CardManager::new(vec![card(10, 100)]);
    cards.set_team_cards(vec![team_card.clone()]);

    let played = cards.play_card(
        1,
        Some(-1),
        None,
        Some(CardPlayChoice {
            source: team_card.clone(),
            played: team_card,
        }),
        None,
    );

    assert_eq!(played.unwrap().skill_id, 900);
    assert_eq!(cards.hand(), &[card(10, 100)]);
    assert!(cards.team_cards().is_empty());
}

#[test]
fn draw_add_temp_compose_and_dissolve_update_hand_state() {
    let mut cards =
        CardManager::with_draw_pile(vec![card(10, 100)], vec![card(11, 200), card(12, 300)]);

    assert_eq!(cards.draw(1)[0].uid, Some(11));
    assert_eq!(cards.hand().len(), 2);
    assert_eq!(cards.draw_pile().len(), 1);

    let temp = cards.add_temp_card(999);
    assert_eq!(temp.temp_card, Some(true));
    assert_eq!(cards.generated().len(), 1);

    let composed = cards.compose(&[0, 1], card(13, 400)).unwrap();
    assert_eq!(composed.skill_id, Some(400));
    assert_eq!(cards.hand().len(), 2);

    let removed = cards.dissolve(0, Some(card(14, 500))).unwrap();
    assert_eq!(removed.skill_id, Some(999));
    assert_eq!(cards.hand().last().unwrap().skill_id, Some(500));
}

#[test]
fn change_to_temp_replaces_card_in_place() {
    let mut cards = CardManager::new(vec![card(10, 100)]);

    let changed = cards.change_to_temp_card(0, 777).unwrap();

    assert_eq!(changed.skill_id, Some(777));
    assert_eq!(cards.hand()[0].uid, Some(0));
    assert_eq!(cards.hand()[0].temp_card, Some(true));
}

#[test]
fn refill_composes_adjacent_cards_and_reports_the_moxie_owner() {
    let mut cards = CardManager::new(vec![card(10, 100)]);
    cards.rank_up.insert((10, 100), 101);

    let mut draws = vec![card(10, 100), card(11, 200)].into_iter();
    let refill = cards.refill_to(3, || draws.next());

    assert_eq!(refill.drawn.len(), 2);
    assert_eq!(refill.composed_owners, vec![10]);
    assert_eq!(cards.hand()[0].skill_id, Some(101));
    assert_eq!(cards.hand()[0].temp_card, Some(false));
    assert_eq!(cards.hand()[0].energy, Some(0));
    assert_eq!(cards.hand()[1], card(11, 200));
}

#[test]
fn removing_an_owner_composes_the_new_ai_queue_neighbors() {
    let mut manager = CardManager::default();
    manager.rank_up.insert((10, 100), 101);
    manager.set_ai_queue(vec![card(10, 100), card(11, 200), card(10, 100)]);

    let composed = manager.remove_ai_owner_cards(11, &[]);

    assert_eq!(composed, Some(vec![10]));
    assert_eq!(manager.remove_ai_owner_cards(11, &[]), None);
    assert_eq!(manager.ai_hand()[0].skill_id, Some(101));
    assert_eq!(manager.ai_hand()[0].temp_card, Some(false));
    assert_eq!(manager.ai_hand()[0].energy, Some(0));
    assert_eq!(
        manager
            .ai_queue()
            .iter()
            .map(|card| (card.uid, card.skill_id))
            .collect::<Vec<_>>(),
        vec![
            (Some(10), Some(100)),
            (Some(11), Some(200)),
            (Some(10), Some(100))
        ],
        "committed ai_queue must remain intact after REMOVEENTITYCARDS cleanup"
    );
}

#[test]
fn removing_a_player_owner_clears_player_cards_without_touching_ai() {
    crate::test_support::init_config();
    let precast = selected_precast_card(10, 3092, 301);
    let authored = CardInfo {
        temp_card: Some(false),
        ..precast.clone()
    };
    let mut manager = CardManager::default();
    manager.reset(
        vec![card(10, 100), card(11, 200)],
        vec![
            card(10, 300),
            authored.clone(),
            card(12, 400),
            card(12, 401),
            card(10, 31446062),
        ],
        4,
    );
    assert!(manager.deal_opening_cards(&[card(10, 300), card(12, 400)], 2));
    manager
        .execute_command(CardCommand::AddSelectedPrecast(CardAddPrecast {
            origin: CARD_PLAY_ORIGIN,
            card: precast,
        }))
        .unwrap();
    manager.begin_round();
    assert_eq!(manager.expire_temporary().len(), 1);
    assert_eq!(
        manager
            .draw_pile()
            .iter()
            .filter(|card| card.skill_id == Some(301))
            .collect::<Vec<_>>(),
        vec![&authored, &authored]
    );
    assert_eq!(manager.deck_num(), 2);
    manager.set_team_cards(vec![card(10, 500), card(13, 600)]);
    manager.set_ai_queue(vec![card(-1, 700)]);
    manager.add_temp_card_for(10, 800, None, 0, 1);

    assert_eq!(manager.remove_owner_cards(10, 1, &[]), Some(Vec::new()));
    assert!(manager.hand().iter().all(|card| card.uid != Some(10)));
    assert!(manager.draw_pile().iter().all(|card| card.uid != Some(10)));
    assert!(manager.generated().iter().all(|card| card.uid != Some(10)));
    assert!(manager.team_cards().iter().all(|card| card.uid != Some(10)));
    assert_eq!(manager.ai_queue(), &[card(-1, 700)]);
    assert_eq!(manager.remove_owner_cards(10, 1, &[]), None);
    assert_eq!(manager.deck_num(), 1);
    assert!(manager.deal_opening_cards(&[card(12, 401)], 1));
    assert_eq!(manager.recycle_draw_pile(), Some(2));
}

#[test]
fn reset_preserves_the_attached_catalog() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let mut manager = CardManager::default();
    manager.set_catalog(catalog);

    manager.reset(vec![card(10, 100)], vec![card(11, 200)], 2);

    assert_eq!(manager.deck.attached_catalog(), Some(catalog));
}

#[test]
fn redeal_eligibility_fails_closed_without_complete_catalog_identity() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let normal = card(10, 100);
    let missing_skill = CardInfo {
        uid: Some(10),
        ..Default::default()
    };

    assert!(!is_redealable(&normal, None));
    assert!(!is_redealable(&missing_skill, Some(catalog)));
    assert!(is_redealable(&normal, Some(catalog)));
}

#[test]
fn observed_redeal_result_resolves_legal_base_rank_draws() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let mut manager = CardManager::with_draw_pile(
        vec![card(10, 31340112), card(20, 31270121)],
        vec![card(20, 31270121), card(10, 31340111)],
    );
    manager.set_catalog(catalog);
    manager.rank_up.insert((20, 31270121), 31270122);
    manager.rank_up.insert((10, 31340111), 31340112);

    let draws = manager
        .observed_redeal_draws(&[card(20, 31270122), card(10, 31340111)], &[])
        .unwrap();

    assert_eq!(draws, vec![card(20, 31270121), card(10, 31340111)]);
}

#[test]
fn observed_redeal_validates_a_legal_draw_before_basic_coverage() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let first = card(10, 31340111);
    let missing = card(10, 31340121);
    let mut manager = CardManager::with_draw_pile(vec![first.clone(); 2], vec![first.clone()]);
    manager.set_catalog(catalog);
    let basics = [first.clone(), missing.clone()];

    let observed = [first.clone(), missing.clone()];
    assert!(manager.observed_redeal_draws(&observed, &[]).is_err());
    let draws = manager.observed_redeal_draws(&observed, &basics).unwrap();
    assert_eq!(draws, vec![first.clone(); 2]);
    let oversize_hand = vec![first.clone(); 40];
    let mut oversize = CardManager::with_draw_pile(oversize_hand.clone(), basics.to_vec());
    oversize.set_catalog(catalog);
    assert!(
        oversize
            .observed_redeal_draws(&oversize_hand, &basics)
            .is_err()
    );
    assert!(
        manager
            .observed_redeal_draws(&[missing.clone(), missing], &basics)
            .is_err()
    );
}

#[test]
fn observed_redeal_uses_the_live_rank_projection_for_upgraded_draws() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let base = card(10, 31340111);
    let rank_two = card(10, 31340112);
    let rank_three = card(10, 31340113);
    let other = card(10, 31340121);
    let mut manager = CardManager::with_draw_pile(
        vec![rank_three.clone(), base.clone()],
        vec![rank_two.clone(), base.clone()],
    );
    manager.set_catalog(catalog);
    manager.rank_up.insert((10, 31340111), 31340112);
    manager.rank_up.insert((10, 31340112), 31340113);

    let basics = [base.clone(), other.clone()];
    let mut draws = manager
        .observed_redeal_draws(&[rank_three, other], &basics)
        .unwrap();
    draw::cover_basics(&basics, &mut draws);
    assert_eq!(draws.as_slice(), basics.as_slice());
    let rank_three = card(10, 31340113);
    let other = card(10, 31340121);
    let mut coverage = CardManager::with_draw_pile(
        vec![rank_three.clone(), base.clone(), base.clone()],
        vec![base.clone(), rank_two.clone()],
    );
    coverage.set_catalog(catalog);
    coverage.rank_up.clone_from(&manager.rank_up);
    let basics = [base.clone(), other.clone()];
    let draws = coverage
        .observed_redeal_draws(&[rank_three, other, base.clone()], &basics)
        .unwrap();
    assert_eq!(
        draws,
        vec![rank_two.clone(), rank_two.clone(), base.clone()]
    );

    for before in [base, card(10, 31340113)] {
        let mut ranked = CardManager::with_draw_pile(vec![before], vec![rank_two.clone()]);
        ranked.set_catalog(catalog);
        ranked.rank_up.insert((10, 31340112), 31340113);
        let mut live = ranked.clone();
        live.redeal_keep_ranks(vec![rank_two.clone()]);
        let draws = ranked.observed_redeal_draws(live.hand(), &[]).unwrap();
        assert_eq!(draws, vec![rank_two.clone()]);
    }
}

#[test]
fn redeal_pool_includes_discarded_v7_deck_cards_and_excludes_removed_owners() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let first = card(10, 31340111);
    let second = card(10, 31340121);
    let third = card(20, 31270111);
    let fourth = card(20, 31270121);
    let mut manager = CardManager::with_draw_pile(
        Vec::new(),
        vec![first.clone(), second.clone(), third.clone(), fourth.clone()],
    );
    manager.set_catalog(catalog);

    // Move three cards into hand + discard_pile via normal draws, leaving only one card in draw_pile.
    assert_eq!(manager.draw(3).len(), 3);
    assert_eq!(manager.hand().len(), 3);
    assert_eq!(manager.draw_pile().len(), 1);
    assert_eq!(manager.redeal_pool().len(), 4);

    // Even when basics is larger than slots (slots < basics.len()), discarded active-deck cards remain legal.
    let basics = [first.clone(), second.clone(), third.clone(), fourth.clone()];
    let observed = [third.clone(), second.clone(), first.clone()];
    assert_eq!(
        manager.observed_redeal_draws(&observed, &basics).unwrap(),
        observed.to_vec()
    );

    // Removing an owner excludes its cards from both draw_pile and discard_pile.
    manager.remove_owner_cards(20, 1, &[]);
    assert!(manager.redeal_pool().iter().all(|c| c.uid != Some(20)));
    assert!(
        manager
            .observed_redeal_draws(&[third, second], &basics)
            .is_err()
    );
}

#[test]
fn refill_keeps_drawing_after_compositions_until_the_hand_is_full() {
    let mut cards = CardManager::new(vec![card(1, 10), card(2, 20), card(3, 30), card(4, 40)]);
    cards.rank_up.insert((2, 20), 21);
    cards.rank_up.insert((3, 31), 32);
    let mut draws = vec![
        card(2, 20),
        card(2, 20),
        card(1, 11),
        card(3, 31),
        card(3, 31),
        card(4, 41),
    ]
    .into_iter();

    let refill = cards.refill_to(8, || draws.next());

    assert_eq!(refill.drawn.len(), 6);
    assert_eq!(refill.composed_owners, vec![2, 3]);
    assert_eq!(cards.hand().len(), 8);
    assert!(cards.hand().iter().any(|card| card.skill_id == Some(21)));
    assert!(cards.hand().iter().any(|card| card.skill_id == Some(32)));
}

#[test]
fn enemy_ai_uses_entity_ex_point_max_over_big_skill_point() {
    crate::test_support::init_config();
    let fight = |moxie| Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(109390002),
                current_hp: Some(100),
                ex_point: Some(moxie),
                ex_point_max: Some(2),
                ex_skill: Some(109390012),
                skill_group1: vec![109390011],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    for (moxie, expected) in [(1, 109390011), (2, 109390012)] {
        let fight = fight(moxie);
        let mut ex_point = crate::engine::manager::ex_point::ExPointManager::default();
        ex_point.seed(&fight);
        let eureka = crate::engine::manager::eureka::EurekaManager::default();
        let mut rng = StdRng::seed_from_u64(1);
        assert_eq!(
            ai::generate_ai_deck(&fight, &ex_point, &eureka, 0, &mut rng)[0].skill_id,
            Some(expected)
        );
    }
}

#[test]
fn enemy_ai_applies_ex_skill_point_change_and_ignores_expoint_max_add() {
    let fight = |moxie, expoint_max_add, ex_skill_point_change| Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ex_point: Some(moxie),
                ex_point_max: Some(5),
                expoint_max_add: Some(expoint_max_add),
                ex_skill_point_change: Some(ex_skill_point_change),
                ex_skill: Some(900),
                skill_group1: vec![100],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let select = |moxie, max_add, cost_change| {
        let fight = fight(moxie, max_add, cost_change);
        let mut ex_point = crate::engine::manager::ex_point::ExPointManager::default();
        ex_point.seed(&fight);
        let eureka = crate::engine::manager::eureka::EurekaManager::default();
        let mut rng = StdRng::seed_from_u64(1);
        ai::generate_ai_deck(&fight, &ex_point, &eureka, 0, &mut rng)[0].skill_id
    };

    assert_eq!(select(1, 0, -4), Some(900));
    assert_eq!(select(2, -3, 0), Some(100));
}

#[test]
fn enemy_ai_skips_ultimate_when_entity_ex_point_max_is_zero_without_boss_power() {
    crate::test_support::init_config();
    let fight = |moxie| Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(109390001),
                current_hp: Some(100),
                ex_point: Some(moxie),
                ex_point_max: Some(0),
                ex_skill: Some(109390003),
                skill_group1: vec![109390001],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    for moxie in [0, 5] {
        let fight = fight(moxie);
        let mut ex_point = crate::engine::manager::ex_point::ExPointManager::default();
        ex_point.seed(&fight);
        let eureka = crate::engine::manager::eureka::EurekaManager::default();
        let mut rng = StdRng::seed_from_u64(1);
        assert_eq!(
            ai::generate_ai_deck(&fight, &ex_point, &eureka, 0, &mut rng)[0].skill_id,
            Some(109390001)
        );
    }
}

fn card(uid: i64, skill_id: i32) -> CardInfo {
    CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    }
}

#[test]
fn redeal_keep_ranks_preserves_slot_energy() {
    use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};

    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let slot_one = CardInfo {
        energy: Some(5),
        ..card(10, 31170111)
    };
    let slot_two = CardInfo {
        energy: Some(2),
        card_effect: Some(2),
        ..card(20, 30530168)
    };
    let mut manager = CardManager::new(vec![slot_one, slot_two]);
    manager.set_catalog(catalog);
    manager.rank_up.insert((20, 306601111), 306601121);

    let redealt = manager
        .execute_command(CardCommand::ApplyRedealKeepRanks(CardRedealKeepRanks {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60012, "RedealCardKeepStar2"),
            },
            replacements: vec![
                CardInfo {
                    energy: None,
                    ..card(10, 30530167)
                },
                CardInfo {
                    energy: Some(0),
                    ..card(20, 306601111)
                },
            ],
        }))
        .unwrap();

    assert_eq!(redealt.kind, CardChangeKind::RedealtKeepRanks);
    assert_eq!(redealt.after[0].skill_id, Some(30530167));
    assert_eq!(redealt.after[0].energy, Some(5));
    assert_eq!(redealt.after[1].skill_id, Some(306601121));
    assert_eq!(redealt.after[1].energy, Some(2));
}
