use super::*;
use rand::{SeedableRng, rngs::StdRng};
use sonettobuf::{Fight, FightEntityInfo, FightTeam};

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
        source_skill_id: None,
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
