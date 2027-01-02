use super::*;

#[test]
fn unmapped_target_codes_are_detectable_before_capture_override() {
    assert!(is_mapped_target_code(
        crate::engine::skill::target::request::SOURCE_TARGET_CODE
    ));
    assert!(is_mapped_target_code(128));
    assert!(is_mapped_target_code(208));
    assert!(is_mapped_target_code(3102));
    assert!(!is_mapped_target_code(999));
}

#[test]
fn afflatus_target_codes_select_matching_allies() {
    let entity = |uid, position, career| FightEntityInfo {
        career: Some(career),
        ..entity_at(uid, position)
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 2), entity(11, 2, 2), entity(12, 3, 3)],
            ..Default::default()
        }),
        ..Default::default()
    });

    assert_eq!(
        resolve_code(3102, 10, &pool, &mut RoundDeterminism::default()),
        vec![10, 11]
    );
    assert_eq!(
        resolve_code(3103, 10, &pool, &mut RoundDeterminism::default()),
        vec![12]
    );
}

#[test]
fn overlapping_enemy_codes_keep_their_exact_rules() {
    assert_eq!(target_rule(204), Some(TargetRule::AttackTargets));
    assert_eq!(target_rule(205), Some(TargetRule::Runtime));
    assert_eq!(target_rule(210), Some(TargetRule::LowestHpPercentageEnemy));
    assert_eq!(target_rule(221), Some(TargetRule::PriorityBossEnemy));
    assert_eq!(target_rule(231), Some(TargetRule::BurnPriorityEnemy));
    assert_eq!(target_rule(233), Some(TargetRule::Runtime));
    assert_eq!(target_rule(232), Some(TargetRule::EnemyPosition(7)));
    assert_eq!(target_rule(234), Some(TargetRule::AssistBoss));
}

#[test]
fn target_309_is_the_selected_bound_ally() {
    assert_eq!(target_rule(309), Some(TargetRule::BoundAlly));
    assert_eq!(targets_enemy(309), Some(false));
}

#[test]
fn ally_position_codes_124_through_127_select_living_ally_ordinals_1_through_4() {
    assert_eq!(target_rule(124), Some(TargetRule::LivingAllyOrdinal(1)));
    assert_eq!(target_rule(125), Some(TargetRule::LivingAllyOrdinal(2)));
    assert_eq!(target_rule(126), Some(TargetRule::LivingAllyOrdinal(3)));
    assert_eq!(target_rule(127), Some(TargetRule::LivingAllyOrdinal(4)));
    assert_eq!(targets_enemy(126), Some(false));
    assert_eq!(target_rule(113), Some(TargetRule::AllyPosition(1)));
    assert_eq!(target_rule(116), Some(TargetRule::AllyPosition(4)));
}

#[test]
fn target_217_selects_the_leftmost_living_enemy() {
    assert_eq!(target_rule(217), Some(TargetRule::LeftmostEnemy));
    assert_eq!(targets_enemy(217), Some(true));

    let alive = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2), entity_at(12, 3)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(
        resolve_code(217, -1, &alive, &mut RoundDeterminism::default()),
        vec![10]
    );

    let first_defeated = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    current_hp: Some(0),
                    ..entity_at(10, 1)
                },
                entity_at(11, 2),
                entity_at(12, 3),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(
        resolve_code(217, -1, &first_defeated, &mut RoundDeterminism::default()),
        vec![11]
    );
}

#[test]
fn target_203_selects_the_event_source() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            assist_boss: Some(FightEntityInfo {
                entity_type: Some(5),
                ..entity_at(-1, 0)
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-10, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        resolve_code_with_context(
            203,
            -10,
            &pool,
            &mut RoundDeterminism::default(),
            TargetContext {
                runtime_target_uid: -10,
                event_source_uid: 10,
                ..Default::default()
            },
        ),
        vec![10]
    );
    assert_eq!(
        resolve_code_with_context(
            203,
            -10,
            &pool,
            &mut RoundDeterminism::default(),
            TargetContext {
                runtime_target_uid: -10,
                event_source_uid: -1,
                ..Default::default()
            },
        ),
        Vec::<i64>::new()
    );
}

#[test]
fn adjacent_front_and_behind_targets_keep_their_direction() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2), entity_at(12, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        resolve_code(128, 11, &pool, &mut RoundDeterminism::default()),
        vec![10]
    );
    assert_eq!(
        resolve_code(129, 11, &pool, &mut RoundDeterminism::default()),
        vec![12]
    );
}

#[test]
fn target_131_selects_any_living_field_ally_including_living_source() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity_at(-3, 1), entity_at(-2, 2), entity_at(-1, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut other_determinism = RoundDeterminism::default();
    other_determinism.enqueue_skill_target_choices([SkillTargetChoice {
        skill_id: 1001,
        source_uid: -3,
        target_code: 131,
        targets: vec![-1],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    }]);
    assert_eq!(
        resolve_code(131, -3, &pool, &mut other_determinism),
        vec![-1]
    );

    let mut self_determinism = RoundDeterminism::default();
    self_determinism.enqueue_skill_target_choices([SkillTargetChoice {
        skill_id: 1001,
        source_uid: -3,
        target_code: 131,
        targets: vec![-3],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    }]);
    assert_eq!(
        resolve_code(131, -3, &pool, &mut self_determinism),
        vec![-3]
    );

    // When source_uid is dead (hp = 0) but retained in the attribution pool via
    // runtime_view_including (as during EntityDied), target 131 excludes dead source_uid.
    let mut managers = BattleManagers::seeded(&Fight {
        defender: Some(FightTeam {
            entitys: vec![
                entity_stats(-3, 1, 100, 100, 0),
                entity_stats(-1, 3, 100, 100, 0),
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let attribution_base = TargetPool::from_fight(&Fight {
        defender: Some(FightTeam {
            entitys: vec![
                entity_stats(-3, 1, 100, 100, 0),
                entity_stats(-1, 3, 100, 100, 0),
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    managers.hp.lose(-3, 100, 0, None);
    let dead_source_pool = attribution_base.runtime_view_including(&managers, Some(-3));
    let mut dead_seed = RoundDeterminism::default();
    dead_seed.enqueue_skill_target_choices([SkillTargetChoice {
        skill_id: 1001,
        source_uid: -3,
        target_code: 131,
        targets: vec![-3],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    }]);
    assert_eq!(
        resolve_code(131, -3, &dead_source_pool, &mut dead_seed),
        vec![-1]
    );

    // When all allies are dead, target 131 resolves to empty even with dead source_uid retained.
    managers.hp.lose(-1, 100, 0, None);
    let all_dead_pool = attribution_base.runtime_view_including(&managers, Some(-3));
    assert!(resolve_code(131, -3, &all_dead_pool, &mut RoundDeterminism::default()).is_empty());
}

#[test]
fn captured_ally_slot_targets_select_exact_positions() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity_at(10, 1),
                entity_at(11, 2),
                entity_at(12, 3),
                entity_at(13, 4),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    for (code, uid) in [(124, 10), (125, 11), (126, 12), (127, 13)] {
        assert_eq!(
            resolve_code(code, 0, &pool, &mut RoundDeterminism::default()),
            vec![uid]
        );
    }

    let depleted = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                entity_stats(-1, 1, 0, 100, 0),
                entity_at(-2, 2),
                entity_at(-3, 3),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let depleted_pool = TargetPool::from_fight(&depleted);
    assert_eq!(
        resolve_code(124, -1, &depleted_pool, &mut RoundDeterminism::default()),
        vec![-2]
    );
    assert_eq!(
        resolve_code(125, -1, &depleted_pool, &mut RoundDeterminism::default()),
        vec![-3]
    );
    assert_eq!(
        resolve_code(126, -1, &depleted_pool, &mut RoundDeterminism::default()),
        Vec::<i64>::new()
    );
    assert_eq!(
        resolve_code(115, -1, &depleted_pool, &mut RoundDeterminism::default()),
        vec![-3]
    );
}

#[test]
fn priority_boss_target_selects_the_first_configured_boss() {
    init_config();
    let enemy = |uid, model_id, position| FightEntityInfo {
        model_id: Some(model_id),
        ..entity_at(uid, position)
    };
    let fight = Fight {
        episode_id: Some(90001601),
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-2, 900016101, 1), enemy(-3, 900016102, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        resolve_code(221, 10, &pool, &mut RoundDeterminism::default()),
        vec![-2]
    );
}

#[test]
fn lowest_hp_percentage_enemy_uses_current_hp_ratio() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity_stats(-2, 1, 40, 100, 0),
                entity_stats(-3, 2, 60, 200, 0),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 210,
                raw: Vec::new(),
            },
            40,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            Default::default()
        ),
        vec![-3]
    );
}

#[test]
fn hp_percentage_targets_use_widened_ratio_arithmetic() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity_stats(-2, 1, 100_000_000, 100_000_000, 0),
                entity_stats(-3, 2, 90_000_000, 100_000_000, 0),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        resolve_code(210, 10, &pool, &mut RoundDeterminism::default()),
        vec![-3]
    );
    assert_eq!(
        resolve_code(208, 10, &pool, &mut RoundDeterminism::default()),
        vec![-2]
    );
}

#[test]
fn highest_hp_enemy_waits_for_reserve_entry() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_stats(-2, 1, 40, 100, 0)],
            sub_entitys: vec![entity_stats(-3, -1, 100, 100, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let select = |managers: &BattleManagers| {
        resolve_code(
            208,
            10,
            &pool.runtime_view(managers),
            &mut RoundDeterminism::default(),
        )
    };

    assert_eq!(select(&managers), vec![-2]);
    managers.hp.lose(-2, 40, 0, None);
    assert!(select(&managers).is_empty());
    assert_eq!(managers.entity.promote_reserves(&managers.hp).len(), 1);
    assert_eq!(select(&managers), vec![-3]);
}

#[test]
fn enemy_rules_skip_waiting_reserves() {
    init_config();
    let enemy = |uid, position, current_hp, attack| FightEntityInfo {
        attr: Some(HeroAttribute {
            hp: Some(100),
            attack: Some(attack),
            ..Default::default()
        }),
        ..entity_stats(uid, position, current_hp, 100, 0)
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-2, 1, 80, 100), enemy(-3, 2, 60, 200)],
            // Would win every ranking below if it were on the field.
            sub_entitys: vec![enemy(-4, -1, 10, 900)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let select = |code| resolve_code(code, 10, &pool, &mut RoundDeterminism::default());

    assert_eq!(select(302), vec![-2, -3]);
    assert_eq!(select(207), vec![-3]);
    assert_eq!(select(208), vec![-2]);
    assert_eq!(select(210), vec![-3]);
}

#[test]
fn target_207_selects_the_enemy_with_the_highest_attack() {
    init_config();
    let enemy = |uid, position, attack| FightEntityInfo {
        attr: Some(HeroAttribute {
            hp: Some(100),
            attack: Some(attack),
            ..Default::default()
        }),
        ..entity_at(uid, position)
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![enemy(10, 1, 300), enemy(11, 2, 700), enemy(12, 3, 500)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-2, 1, 300), enemy(-3, 2, 700), enemy(-4, 3, 500)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 207,
                raw: Vec::new(),
            },
            22_302_342,
            -3,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            Default::default()
        ),
        vec![11]
    );
}

#[test]
fn target_234_selects_the_sources_allied_assist_boss() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 234,
                raw: Vec::new(),
            },
            116331900,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            Default::default()
        ),
        vec![-1]
    );
}

#[test]
fn target_234_selects_the_player_assist_boss_for_an_enemy_source() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-2, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 234,
                raw: Vec::new(),
            },
            104335004,
            -2,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            Default::default()
        ),
        vec![-1]
    );
}

#[test]
fn status_targets_partition_allies_from_configured_buff_status() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity_at(10, 1),
                FightEntityInfo {
                    buffs: vec![buff(4010, 0)],
                    ..entity_at(11, 2)
                },
                entity_at(12, 3),
            ],
            sub_entitys: vec![
                FightEntityInfo {
                    buffs: vec![buff(4010, 0)],
                    ..entity_at(13, -1)
                },
                entity_at(14, -1),
            ],
            sp_entitys: vec![
                FightEntityInfo {
                    buffs: vec![buff(4010, 0)],
                    ..entity_at(15, 5)
                },
                entity_at(16, 6),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let resolve = |code, determinism: &mut RoundDeterminism| {
        TargetResolver::resolve(
            &TargetRequest {
                code,
                raw: vec![BuffStatus::Control as i32],
            },
            1001,
            10,
            &pool,
            determinism,
            None,
            Default::default(),
        )
    };

    assert_eq!(resolve(249, &mut determinism), vec![11]);
    assert_eq!(resolve(250, &mut determinism), vec![10, 12]);
}

#[test]
fn targets_249_and_250_exclude_special_sp_supporter_allies() {
    init_config();
    let mut sp_supporter = entity_at(-6, 5);
    sp_supporter.team_type = Some(1);
    sp_supporter.skill_group1 = vec![22301911];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            sp_entitys: vec![sp_supporter],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let resolve = |code, raw, determinism: &mut RoundDeterminism| {
        TargetResolver::resolve(
            &TargetRequest { code, raw },
            1001,
            10,
            &pool,
            determinism,
            None,
            Default::default(),
        )
    };

    assert_eq!(resolve(101, vec![], &mut determinism), vec![10, 11, -6]);
    assert_eq!(
        resolve(250, vec![BuffStatus::Control as i32], &mut determinism),
        vec![10, 11]
    );
    assert!(resolve(249, vec![BuffStatus::Control as i32], &mut determinism).is_empty());
}

#[test]
fn target_132_selects_direct_and_mapped_battle_tags() {
    init_config();
    let entity = |uid, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        entity_type: Some(1),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 3127),
                entity(11, 3134),
                FightEntityInfo {
                    destiny_stone: Some(308101),
                    destiny_rank: Some(1),
                    ..entity(12, 3081)
                },
                entity(13, 3081),
                entity(14, 3146),
                entity(15, 3145),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    let resolve = |tag| {
        TargetResolver::resolve(
            &TargetRequest {
                code: 132,
                raw: vec![tag],
            },
            1,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            Default::default(),
        )
    };
    assert_eq!(resolve(114), vec![10, 11, 12, 14]);
    assert_eq!(resolve(131), vec![14, 15]);
    assert_eq!(resolve(102), vec![12, 14]);
    assert_eq!(resolve(117), vec![10, 13, 15]);
}

#[test]
fn target_2001_selects_enemies_carrying_monster_label_one() {
    init_config();
    let marked = enemy_with_buff(20, 2, 100, buff(11410111, 11410111));
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), marked],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        resolve_code(2001, -1, &pool, &mut RoundDeterminism::default()),
        vec![20]
    );
}

#[test]
fn ally_pickers_skip_waiting_reserves() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity_stats(10, 1, 60, 100, 3),
                entity_stats(20, 2, 80, 100, 2),
            ],
            sub_entitys: vec![entity_stats(30, -1, 10, 100, 0)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let select = |code| resolve_code(code, 20, &pool, &mut RoundDeterminism::default());

    assert_eq!(select(107), vec![10]);
    assert_eq!(select(111), vec![20]);
}

#[test]
fn lowest_moxie_ignores_a_defeated_source_kept_for_attribution() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity_stats(10, 1, 100, 100, 0),
                entity_stats(20, 2, 100, 100, 2),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let select = |managers: &BattleManagers| {
        let current = pool.runtime_view_including(managers, Some(10));
        resolve_code(111, 10, &current, &mut RoundDeterminism::default())
    };
    assert_eq!(select(&managers), vec![10]);
    managers.hp.lose(10, 100, 0, None);
    assert_eq!(select(&managers), vec![20]);
    managers.hp.lose(20, 100, 0, None);
    assert!(select(&managers).is_empty());
}

#[test]
fn target_6_selects_the_emitter_only_after_it_is_created() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-2, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let resolve = |managers: &BattleManagers| {
        TargetResolver::resolve(
            &TargetRequest {
                code: 6,
                raw: Vec::new(),
            },
            105300203,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            Some(managers),
            Default::default(),
        )
    };

    assert!(resolve(&managers).is_empty());

    managers.execute_emitter(crate::engine::manager::emitter::EmitterCommand {
        origin: crate::engine::skill::rule::CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::BuffAct,
            key: crate::engine::skill::rule::DefinitionKey::new(875, "EmitterTag"),
        },
        operation: crate::engine::manager::emitter::EmitterOperation::Enable(
            crate::engine::mechanic::impromptu::ImpromptuDefinition::new(11, 22, 150),
        ),
    });

    assert_eq!(
        resolve(&managers),
        vec![crate::engine::manager::emitter::UID]
    );
}

#[test]
fn target_code_1042_selects_allies_with_monster_label_42() {
    init_config();
    assert!(is_mapped_target_code(1042));
    let defender = |uid, model_id, position| FightEntityInfo {
        model_id: Some(model_id),
        entity_type: Some(2),
        ..entity_at(uid, position)
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                defender(-2, 900043102, 1),
                defender(-3, 900043102, 2),
                defender(-5, 900043101, 4),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        resolve_code(1042, -5, &pool, &mut RoundDeterminism::default()),
        vec![-2, -3]
    );
}

#[test]
fn configured_monster_labels_select_only_live_field_allies_in_roster_order() {
    init_config();
    let monster = |uid, position, model_id| FightEntityInfo {
        model_id: Some(model_id),
        entity_type: Some(2),
        ..entity_at(uid, position)
    };
    for (label, model) in [
        (42, 900043102),
        (6, 50230708),
        (11, 106310123),
        (12, 10161024),
        (13, 10161022),
        (14, 10161023),
        (15, 106312005),
        (16, 81341203),
        (17, 62113203),
        (18, 801420301),
        (19, 801420403),
        (20, 801720301),
        (21, 900044102),
        (22, 10241021),
        (23, 801630302),
        (24, 801730301),
        (25, 801530301),
        (26, 801530302),
        (27, 801730401),
        (28, 801730501),
        (29, 62016502),
        (30, 822101201),
        (31, 62012502),
        (34, 913010701),
        (35, 913010702),
        (36, 913010703),
        (37, 913010704),
        (38, 913030501),
        (39, 823400901),
        (41, 10222131),
        (43, 802140404),
        (44, 802140101),
        (45, 1083041511),
        (51, 41916503),
        (52, 251311052),
        (53, 106323233),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![monster(10, 1, model)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    monster(-2, 1, model),
                    monster(-3, 2, 100104),
                    monster(-4, 3, model),
                ],
                sub_entitys: vec![monster(-5, -1, model)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let code = 1000 + label;
        let select = |managers: &BattleManagers| {
            let current = pool.runtime_view_including(managers, Some(-3));
            resolve_code(code, -3, &current, &mut RoundDeterminism::with_seed(421))
        };
        assert_eq!(select(&managers), [-2, -4], "{code}");
        assert_eq!(targets_enemy(code), Some(false));
        managers.hp.lose(-2, 100, 0, None);
        assert_eq!(select(&managers), [-4]);
        managers.hp.lose(-4, 100, 0, None);
        assert!(select(&managers).is_empty());
    }
}

#[test]
fn marked_enemies_use_the_configured_buff_label() {
    init_config();
    let marked = |uid, position, id| enemy_with_buff(uid, position, 100, buff(id, 0));
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![marked(10, 1, 308401131)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                marked(-2, 1, 30840111),
                marked(-3, 2, 308401131),
                marked(-4, 3, 6295018),
            ],
            sub_entitys: vec![marked(-5, -1, 6295018)],
            ..Default::default()
        }),
        ..Default::default()
    });
    for (code, uid) in [(4101, -2), (4102, -3), (4103, -4)] {
        assert_eq!(
            resolve_code(code, 10, &pool, &mut RoundDeterminism::with_seed(421)),
            [uid]
        );
        assert_eq!(targets_enemy(code), Some(true));
    }
}

#[test]
fn ranked_enemies_use_current_hp_ratio_moxie_and_field_membership() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity_stats(-1, 1, 60, 100, 4),
                entity_stats(-2, 2, 90, 200, 2),
                entity_stats(-3, 3, 30, 50, 3),
            ],
            sub_entitys: vec![entity_stats(-4, -1, 100, 100, 5)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let select = |code, managers: &BattleManagers| {
        let current = pool.runtime_view_including(managers, None);
        resolve_code(code, 10, &current, &mut RoundDeterminism::with_seed(421))
    };
    assert_eq!(select(213, &managers), [-1, -3]);
    assert_eq!(select(211, &managers), [-1]);
    assert_eq!(select(212, &managers), [-2]);
    managers.hp.lose(-1, 30, 0, None);
    assert_eq!(select(213, &managers), [-3, -2]);
    managers.hp.lose(-3, 30, 0, None);
    managers.hp.lose(-1, 30, 0, None);
    for code in [211, 212, 213] {
        assert_eq!(select(code, &managers), [-2]);
        assert_eq!(targets_enemy(code), Some(true));
    }
    managers.hp.lose(-2, 90, 0, None);
    for code in [211, 212, 213] {
        assert!(select(code, &managers).is_empty());
    }
}

#[test]
fn configured_urgency_uses_the_highest_matching_enemy_stack_count() {
    init_config();
    let marked = |uid, position, layers| {
        enemy_with_buff(
            uid,
            position,
            100,
            BuffInfo {
                layer: Some(layers),
                ..buff(116360001, 116360001)
            },
        )
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![marked(10, 1, 8)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![marked(-1, 1, 1), marked(-2, 2, 3)],
            sub_entitys: vec![marked(-3, -1, 6)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let request = TargetRequest {
        code: 311,
        raw: vec![116360001],
    };
    assert!(is_supported_target(&request));
    assert!(!is_supported_target(&TargetRequest {
        code: 311,
        raw: vec![]
    }));
    for skill_id in [116360141, 116360142] {
        assert_eq!(
            TargetResolver::resolve(
                &request,
                skill_id,
                10,
                &pool,
                &mut RoundDeterminism::with_seed(421),
                None,
                Default::default()
            ),
            [-2]
        );
    }
}

#[test]
fn ranked_enemies_ignore_deaths_since_the_pool_snapshot() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity_stats(-1, 1, 100, 100, 5),
                entity_stats(-2, 2, 100, 100, 1),
                entity_stats(-3, 3, 100, 100, 3),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let pick = |code, managers: &BattleManagers| {
        TargetResolver::resolve(
            &TargetRequest {
                code,
                raw: if code == 311 { vec![116360001] } else { vec![] },
            },
            116360141,
            10,
            &pool,
            &mut RoundDeterminism::with_seed(421),
            Some(managers),
            Default::default(),
        )
    };
    assert_eq!(pick(211, &managers), [-1]);
    assert_eq!(pick(212, &managers), [-2]);
    // Both one-target attacks rank every living enemy, even in a zero-stack tie.
    assert_eq!(pick(311, &managers), [-1]);
    managers.hp.lose(-1, 100, 0, None);
    managers.hp.lose(-2, 100, 0, None);
    for code in [211, 212, 311] {
        assert_eq!(pick(code, &managers), [-3]);
    }
    managers.hp.lose(-3, 100, 0, None);
    for code in [211, 212, 311] {
        assert!(pick(code, &managers).is_empty());
    }
}
