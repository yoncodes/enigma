use super::*;
use crate::engine::skill::target::request::ALL_ENEMIES_TARGET_CODE;

#[test]
fn self_skills_anchor_on_the_first_lineup_ally() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(11, 1), entity_at(10, 2), entity_at(12, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = crate::engine::skill::effect::SkillEffectCatalog::default();
    catalog.insert_logic_target(
        100,
        crate::engine::skill::target::request::SOURCE_TARGET_CODE,
    );
    catalog.insert_logic_target(200, 101);

    // The first unit in the lineup, not the caster.
    assert_eq!(
        TargetResolver::self_skill_anchor(&catalog, &pool, 12, 100),
        Some(11)
    );
    assert_eq!(
        TargetResolver::self_skill_anchor(&catalog, &pool, 11, 100),
        Some(11)
    );
    assert_eq!(
        TargetResolver::self_skill_anchor(&catalog, &pool, 12, 200),
        None
    );
}

#[test]
fn mass_targets_preserve_the_selected_skill_frame_target() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let attack = TargetContext {
        active_skill_is_attack: true,
        ..Default::default()
    };

    assert!(preserves_selected_frame_target(130, 10, -1, &pool, attack));
    assert!(preserves_selected_frame_target(101, 10, -1, &pool, attack));
    assert!(preserves_selected_frame_target(202, 10, -1, &pool, attack));
    assert!(preserves_selected_frame_target(1, 10, 11, &pool, attack));
    assert!(!preserves_selected_frame_target(1, 10, -1, &pool, attack));
    for selected in [-1, 11] {
        assert!(preserves_selected_frame_target(
            112,
            10,
            selected,
            &pool,
            TargetContext::default()
        ));
    }
    assert!(!preserves_selected_frame_target(
        112,
        10,
        99,
        &pool,
        TargetContext::default()
    ));
}

#[test]
fn resolves_relative_ally_and_enemy_groups_from_fight() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            sub_entitys: vec![entity_at(12, 3)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-10, 1), entity_at(-11, 2)],
            sub_entitys: vec![entity_at(-12, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 101,
                raw: Vec::new(),
            },
            1001,
            10,
            &pool,
            &mut determinism,
            None,
            Default::default()
        ),
        vec![10, 11]
    );
    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 102,
                raw: Vec::new(),
            },
            1001,
            10,
            &pool,
            &mut determinism,
            None,
            Default::default()
        ),
        vec![11]
    );
    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 102,
                raw: Vec::new(),
            },
            1001,
            10,
            &pool,
            &mut determinism,
            None,
            TargetContext {
                runtime_target_uid: 12,
                ..Default::default()
            }
        ),
        vec![11]
    );
    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
            1001,
            10,
            &pool,
            &mut determinism,
            None,
            Default::default()
        ),
        vec![-10, -11]
    );
    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 301,
                raw: Vec::new(),
            },
            1001,
            -10,
            &pool,
            &mut determinism,
            None,
            Default::default()
        ),
        vec![10, 11, -10, -11]
    );
}

#[test]
fn group_targets_keep_roster_order_for_attacks_and_reactions() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2), entity_at(12, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let allies = |skill_id| {
        TargetResolver::resolve(
            &TargetRequest {
                code: 101,
                raw: Vec::new(),
            },
            skill_id,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            Some(&managers),
            TargetContext {
                runtime_target_uid: 11,
                active_skill_is_attack: true,
                ..Default::default()
            },
        )
    };

    // 434111 grants a buff after its carrier is attacked; 31090114 is an attack.
    assert_eq!(allies(434111), vec![10, 11, 12]);
    assert_eq!(allies(31090114), vec![10, 11, 12]);
}

#[test]
fn enemy_side_attacks_put_the_selected_primary_before_the_roster_order() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-10, 1), entity_at(-11, 2), entity_at(-12, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
            1001,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            TargetContext {
                runtime_target_uid: -11,
                active_skill_is_attack: true,
                ..Default::default()
            }
        ),
        vec![-11, -10, -12]
    );

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
            1001,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            TargetContext {
                runtime_target_uid: -11,
                ..Default::default()
            }
        ),
        vec![-10, -11, -12]
    );

    assert_eq!(
        TargetResolver::resolve_primary_candidates(
            &TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
            1001,
            10,
            &pool,
            &RoundDeterminism::default(),
            None,
            TargetContext {
                active_skill_is_attack: true,
                ..Default::default()
            },
        ),
        vec![-10, -11, -12]
    );
}

#[test]
fn mass_attack_orders_aimable_field_enemies_in_v7() {
    init_config();
    for (version, aim, expected) in [
        (FightVersion::V7, -2, &[-2, -1, -4][..]),
        (FightVersion::V7, -1, &[-1, -4, -2][..]),
        (FightVersion::V7, -3, &[-1, -4, -2][..]),
        (FightVersion::V6, -2, &[-1, -4][..]),
    ] {
        let fight = Fight {
            version: Some(version.as_i32()),
            attacker: Some(FightTeam {
                entitys: vec![entity_at(10, 1)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity_at(-1, 1), entity_at(-4, 4)],
                sub_entitys: vec![entity_at(-3, 3)],
                sp_entitys: vec![entity_at(-2, 2)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);

        assert_eq!(
            TargetResolver::resolve_action_targets(
                &TargetRequest {
                    code: ALL_ENEMIES_TARGET_CODE,
                    raw: Vec::new(),
                },
                309801311,
                10,
                &pool,
                &mut RoundDeterminism::default(),
                Some(&managers),
                TargetContext {
                    runtime_target_uid: aim,
                    card_selected_target_uid: aim,
                    active_card_index: 1,
                    active_skill_is_attack: true,
                    ..Default::default()
                }
            ),
            expected,
        );
    }
}

#[test]
fn other_allies_preserves_the_committed_dead_event_target() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1), entity_at(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let base_pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.lose(-2, 100, 0, None);
    let pool = base_pool.runtime_view(&managers);

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 102,
                raw: Vec::new(),
            },
            1001,
            -1,
            &pool,
            &mut RoundDeterminism::default(),
            Some(&managers),
            TargetContext {
                runtime_target_uid: -2,
                ..Default::default()
            },
        ),
        vec![-2]
    );
}

#[test]
fn side_state_target_resolves_to_the_attacker_side() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1), entity_at(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let base_pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.lose(-2, 100, 0, None);
    let pool = base_pool.runtime_view(&managers);

    assert_eq!(
        TargetResolver::resolve(
            &TargetRequest {
                code: 8,
                raw: Vec::new(),
            },
            1001,
            -1,
            &pool,
            &mut RoundDeterminism::default(),
            None,
            TargetContext {
                runtime_target_uid: -2,
                ..Default::default()
            }
        ),
        vec![crate::engine::fight::rules::ATTACKER_SIDE_UID]
    );
}

#[test]
fn allied_side_target_resolves_to_the_casters_combat_side() {
    use crate::engine::fight::rules::{ATTACKER_SIDE_UID, DEFENDER_SIDE_UID};

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity_at(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let resolve = |code, source_uid| {
        resolve_code_with_context(
            code,
            source_uid,
            &pool,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        )
    };

    for (source, holder) in [
        (10, ATTACKER_SIDE_UID),
        (11, ATTACKER_SIDE_UID),
        (-1, DEFENDER_SIDE_UID),
        (ATTACKER_SIDE_UID, ATTACKER_SIDE_UID),
        (DEFENDER_SIDE_UID, DEFENDER_SIDE_UID),
    ] {
        assert_eq!(resolve(4, source), vec![holder]);
    }
    assert_eq!(resolve(101, 10), vec![10, 11]);
    assert!(resolve(4, 99).is_empty());
}

#[test]
fn main_body_target_is_the_label_one_ally_not_the_action_target() {
    init_config();
    let part = |uid, position, model_id| FightEntityInfo {
        model_id: Some(model_id),
        ..entity_at(uid, position)
    };
    let fight = |battle_id, wave, defenders| Fight {
        battle_id: Some(battle_id),
        cur_wave: Some(wave),
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: defenders,
            ..Default::default()
        }),
        ..Default::default()
    };
    let context = TargetContext {
        runtime_target_uid: 10,
        ..Default::default()
    };
    let resolve = |pool: &TargetPool, source_uid| {
        resolve_code_with_context(
            1001,
            source_uid,
            pool,
            &mut RoundDeterminism::default(),
            context,
        )
    };

    let lord_of_dream = TargetPool::from_fight(&fight(
        2411,
        2,
        vec![
            part(-2, 1, 241102),
            part(-4, 2, 241104),
            part(-3, 3, 241103),
            part(-5, 4, 241105),
        ],
    ));
    for source_uid in [-4, -5, -2] {
        assert_eq!(resolve(&lord_of_dream, source_uid), vec![-2]);
    }
    assert_eq!(resolve(&lord_of_dream, 10), Vec::<i64>::new());

    let no_boss_id = TargetPool::from_fight(&fight(
        1514,
        1,
        vec![part(-1, 1, 151401), part(-2, 2, 151402)],
    ));
    assert_eq!(resolve(&no_boss_id, -2), vec![-1]);
}

#[test]
fn label_two_target_is_the_label_two_ally_not_the_action_target() {
    init_config();
    let part = |uid, position, model_id| FightEntityInfo {
        model_id: Some(model_id),
        ..entity_at(uid, position)
    };
    let fight = Fight {
        battle_id: Some(1514),
        cur_wave: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![part(-1, 1, 151401), part(-2, 2, 151402)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let context = TargetContext {
        runtime_target_uid: 10,
        ..Default::default()
    };

    for source_uid in [-1, -2] {
        assert_eq!(
            resolve_code_with_context(
                1002,
                source_uid,
                &pool,
                &mut RoundDeterminism::default(),
                context,
            ),
            vec![-2]
        );
    }
}

#[test]
fn target_130_excludes_special_and_reserve_allies() {
    let mut sp_supporter = entity_at(-6, 5);
    sp_supporter.team_type = Some(1);
    sp_supporter.skill_group1 = vec![900030301];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1), entity_at(11, 2)],
            sub_entitys: vec![entity_at(12, 3)],
            sp_entitys: vec![sp_supporter],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();

    assert_eq!(
        resolve_code_with_context(130, 10, &pool, &mut determinism, TargetContext::default()),
        vec![10, 11]
    );
    assert_eq!(
        resolve_code_with_context(101, 10, &pool, &mut determinism, TargetContext::default()),
        vec![10, 11, -6]
    );
    assert_eq!(
        resolve_code_with_context(104, 10, &pool, &mut determinism, TargetContext::default()),
        vec![10, 11, 12, -6]
    );
}

#[test]
fn configured_target_picks_injured_supporter_from_the_actual_group() {
    use crate::engine::fight::{
        defender::Defender,
        rules::{ATTACKER_SIDE_UID, DEFENDER_SIDE_UID},
    };
    init_config();
    let battle = 8024201;
    let setup = Defender::get(battle, 0).unwrap();
    let fight = Fight {
        battle_id: Some(battle),
        attacker: Some(FightTeam {
            entitys: vec![entity_at(10, 1)],
            sp_entitys: setup.attacker_sp_entitys,
            ..Default::default()
        }),
        defender: Some(setup.team),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    let target = fight.attacker.as_ref().unwrap().sp_entitys[0].uid.unwrap();
    assert_eq!(
        resolve_code(
            1046,
            DEFENDER_SIDE_UID,
            &pool,
            &mut RoundDeterminism::with_seed(421)
        ),
        [target]
    );
    assert!(
        resolve_code(
            1046,
            ATTACKER_SIDE_UID,
            &pool,
            &mut RoundDeterminism::with_seed(421)
        )
        .is_empty()
    );
}
