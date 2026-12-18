use super::*;

#[test]
fn allied_death_condition_fires_for_the_surviving_owner() {
    crate::test_support::init_config();

    let entity = |uid, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(100),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, vec![103374115]), entity(-2, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    managers.hp.lose(-2, 100, 10, None);

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
            source_uid: 10,
            target_uid: -2,
        }),
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(-1, 103374115), 1);
}

#[test]
fn exact_dead_condition_fires_for_the_defeated_owner() {
    crate::test_support::init_config();

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![211203],
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    managers.hp.lose(10, 100, -1, None);

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
            source_uid: -1,
            target_uid: 10,
        }),
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(10, 2112031), 1);
}

#[test]
fn self_death_condition_only_fires_for_the_defeated_owner() {
    crate::test_support::init_config();

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(100),
                    buff_id: Some(116330001),
                    layer: Some(3),
                    from_uid: Some(-1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(100),
                    passive_skill: vec![116330100],
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(100),
                    passive_skill: vec![116330100],
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    managers.hp.lose(-1, 100, 10, None);

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
            source_uid: 10,
            target_uid: -1,
        }),
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(10, 116330001), 1);
}

#[test]
fn enemy_death_condition_fires_for_the_observing_side() {
    crate::test_support::init_config();

    let entity = |uid, team_type, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, vec![30581]), entity(11, 1, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, Vec::new()), entity(-2, 2, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    managers.hp.lose(-1, 100, 10, None);

    let result = run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
            source_uid: 10,
            target_uid: -1,
        }),
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(10, 30581), 1);
    assert_eq!(managers.buff.buff_id_amount(11, 30581), 1);

    fn collect_frames(
        frame: &crate::engine::runtime::record::SemanticFrame,
        owners: &mut Vec<(i64, Option<i64>)>,
    ) {
        if let crate::engine::runtime::record::FrameOwner::Skill {
            source_uid,
            skill_id: 30581,
            target_uid,
            ..
        } = frame.owner
        {
            owners.push((source_uid, target_uid));
        }
        for item in &frame.items {
            if let crate::engine::runtime::record::FrameItem::Child(child) = item {
                collect_frames(child, owners);
            }
        }
    }

    let mut owners = Vec::new();
    for frame in &result.frames {
        collect_frames(frame, &mut owners);
    }
    assert_eq!(
        owners,
        vec![(crate::engine::fight::rules::ATTACKER_SIDE_UID, Some(-1))]
    );
}

#[test]
fn ally_death_reaction_targets_only_the_defeated_ally() {
    crate::test_support::init_config();

    let entity = |uid, position, hp, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(hp),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                entity(-2, 1, 1_000, Vec::new()),
                entity(-3, 2, 1_000, Vec::new()),
                entity(-5, 3, 4_000, vec![2734]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    managers.hp.lose(-3, 1_000, 10, None);

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
            source_uid: 10,
            target_uid: -3,
        }),
    )
    .unwrap();

    assert_eq!(managers.hp.current(-3), 150);
    assert_eq!(managers.buff.buff_id_amount(-3, 27341), 1);
    assert_eq!(managers.buff.buff_id_amount(-3, 27342), 1);
    for (uid, hp) in [(-2, 1_000), (-5, 4_000)] {
        assert_eq!(managers.hp.current(uid), hp);
        assert_eq!(managers.buff.buff_id_amount(uid, 27341), 0);
        assert_eq!(managers.buff.buff_id_amount(uid, 27342), 0);
    }
}

#[test]
fn own_death_grants_sturdiness_to_surviving_main_allies() {
    crate::test_support::init_config();

    let entity = |uid, position, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(100),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-3, 1, vec![1163855036]), entity(-4, 2, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    managers.hp.lose(-3, 100, 10, None);

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
            source_uid: 10,
            target_uid: -3,
        }),
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(-3, 302), 0);
    assert_eq!(managers.buff.buff_id_amount(-4, 302), 2);
}

#[test]
fn disabled_passives_do_not_react_to_their_owner_death() {
    crate::test_support::init_config();

    let regret_after_arm_death = |arm_buffs: Vec<BuffInfo>| {
        let part = |uid, position, model_id, passive_skill, buffs| FightEntityInfo {
            uid: Some(uid),
            model_id: Some(model_id),
            team_type: Some(2),
            position: Some(position),
            current_hp: Some(1_000),
            passive_skill,
            buffs,
            attr: Some(HeroAttribute {
                hp: Some(1_000),
                ..Default::default()
            }),
            ..Default::default()
        };
        let fight = Fight {
            battle_id: Some(2411),
            cur_wave: Some(2),
            defender: Some(FightTeam {
                entitys: vec![
                    part(
                        -2,
                        1,
                        241102,
                        Vec::new(),
                        vec![BuffInfo {
                            uid: Some(100),
                            buff_id: Some(103201),
                            layer: Some(1),
                            from_uid: Some(-5),
                            ..Default::default()
                        }],
                    ),
                    part(-3, 3, 241103, vec![2737], arm_buffs),
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        managers.hp.lose(-3, 1_000, 10, None);

        run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
                source_uid: 10,
                target_uid: -3,
            }),
        )
        .unwrap();
        managers.buff.buff_id_amount(-2, 103201)
    };

    assert_eq!(regret_after_arm_death(Vec::new()), 0);
    assert_eq!(
        regret_after_arm_death(vec![BuffInfo {
            uid: Some(101),
            buff_id: Some(27341),
            duration: Some(3),
            from_uid: Some(-5),
            ..Default::default()
        }]),
        1
    );
}

#[test]
fn enemy_dead_reaction_runs_after_condition_target_death_reactions_and_targets_owner() {
    crate::test_support::init_config();

    let entity = |uid, team_type, position, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(100),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, vec![31280141])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, 1, vec![103374115]),
                entity(-2, 2, 2, vec![103374213]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    managers.hp.lose(-2, 100, 10, None);

    let result = run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
            source_uid: 10,
            target_uid: -2,
        }),
    )
    .unwrap();

    fn collect_skills(
        frame: &crate::engine::runtime::record::SemanticFrame,
        skills: &mut Vec<(i64, i32, Option<i64>)>,
    ) {
        if !frame.items.is_empty()
            && let crate::engine::runtime::record::FrameOwner::Skill {
                source_uid,
                skill_id,
                target_uid,
                ..
            } = frame.owner
        {
            skills.push((source_uid, skill_id, target_uid));
        }
        for item in &frame.items {
            if let crate::engine::runtime::record::FrameItem::Child(child) = item {
                collect_skills(child, skills);
            }
        }
    }

    let mut skills = Vec::new();
    for frame in &result.frames {
        collect_skills(frame, &mut skills);
    }
    assert_eq!(
        skills,
        vec![
            (-1, 103374115, Some(-1)),
            (-2, 103374213, Some(-2)),
            (10, 31280141, Some(10)),
        ]
    );
    assert_eq!(managers.buff.buff_id_amount(-1, 103374115), 1);
    assert_eq!(managers.buff.buff_id_amount(10, 103374114), 1);
    assert_eq!(managers.buff.buff_id_amount(10, 31280113), 20);
}

#[test]
fn teammate_dead_reaction_targets_owner() {
    crate::test_support::init_config();

    let entity = |uid, team_type, position, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(100),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, vec![2551]), entity(-2, 2, 2, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    managers.hp.lose(-2, 100, 10, None);

    let result = run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
            source_uid: 10,
            target_uid: -2,
        }),
    )
    .unwrap();

    fn collect_skills(
        frame: &crate::engine::runtime::record::SemanticFrame,
        skills: &mut Vec<(i64, i32, Option<i64>)>,
    ) {
        if !frame.items.is_empty()
            && let crate::engine::runtime::record::FrameOwner::Skill {
                source_uid,
                skill_id,
                target_uid,
                ..
            } = frame.owner
        {
            skills.push((source_uid, skill_id, target_uid));
        }
        for item in &frame.items {
            if let crate::engine::runtime::record::FrameItem::Child(child) = item {
                collect_skills(child, skills);
            }
        }
    }

    let mut skills = Vec::new();
    for frame in &result.frames {
        collect_skills(frame, &mut skills);
    }
    assert_eq!(skills, vec![(-1, 2551, Some(-1))]);
    assert_eq!(managers.buff.buff_id_amount(-1, 25512), 1);
}
