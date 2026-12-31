use super::*;

#[test]
fn hit_damage_reactions_follow_semantic_settlement_phases() {
    crate::test_support::init_config();
    let entity = |uid, attack, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            attack: Some(attack),
            hp: Some(100_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let dot = |uid, buff_id| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(11),
        duration: Some(3),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    skill_group1: vec![312301142],
                    buffs: vec![BuffInfo {
                        uid: Some(36),
                        buff_id: Some(109380007),
                        from_uid: Some(-1),
                        layer: Some(5),
                        ..Default::default()
                    }],
                    ..entity(10, 1_000, 100_000)
                },
                entity(11, 1_000, 100_000),
                entity(12, 1_000, 100_000),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                passive_skill: vec![109320108, 109380003, 109380004, 434111],
                buffs: vec![
                    dot(30, 312451021),
                    dot(31, 312451011),
                    dot(32, 312451011),
                    dot(33, 312451031),
                    dot(34, 312451011),
                    BuffInfo {
                        uid: Some(35),
                        buff_id: Some(31090112),
                        from_uid: Some(12),
                        layer: Some(15),
                        ..Default::default()
                    },
                ],
                ..entity(-1, 1_000, 97_900)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [312301142, 109320108, 109380003, 109380004, 434111],
        [],
    );
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 312301142,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    invocation.mode = SkillExecutionMode::Active;

    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    assert_eq!(
        result
            .events
            .iter()
            .filter(|event| matches!(
                event,
                crate::engine::event::payload::BattleEvent::BuffAdded(buff)
                    if buff.buff_id == 109320114
            ))
            .count(),
        1
    );

    fn collect(step: &sonettobuf::FightStep, found: &mut Vec<i32>) {
        if let Some(
            act_id @ (312451021 | 312451011 | 312451031 | 109320108 | 109380003 | 109380004
            | 434111),
        ) = step.act_id
        {
            found.push(act_id);
        }
        for effect in &step.act_effect {
            if effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31090112) {
                found.push(31090112);
            }
            if let Some(child) = &effect.fight_step {
                collect(child, found);
            }
        }
    }
    let mut found = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
        collect(&step, &mut found);
    }

    assert_eq!(
        found,
        vec![
            109380003, 312451021, 312451011, 312451011, 312451031, 312451011, 109380003, 109380004,
            434111, 109320108, 31090112,
        ]
    );
}

fn combustion_steps(
    defender_hp: i32,
    attacker_passives: Vec<i32>,
    ally_passives: Vec<i32>,
) -> Vec<sonettobuf::FightStep> {
    crate::test_support::init_config();
    let result = attack_with_passives_on(
        defender_hp,
        attacker_passives,
        ally_passives,
        SkillEffectCatalog::from_roots(config::configs::get(), [108280046], [])
            .get(108280046)
            .cloned()
            .into_iter()
            .collect(),
        None,
    );
    let attack = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(31090111))
        .expect("the attack projects a step");
    attack
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.clone())
        .filter(|step| step.act_id == Some(108280046))
        .collect()
}

#[test]
fn combustion_adds_genesis_damage_after_its_owner_attacks() {
    let steps = combustion_steps(100_000, vec![108280046], Vec::new());

    let [step] = steps.as_slice() else {
        panic!("one Combustion cast follows the attack: {steps:?}");
    };
    assert_eq!(step.from_id, Some(10));
    let damage = step
        .act_effect
        .iter()
        .find(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Origindamage as i32)
        })
        .expect("Combustion deals Genesis damage");
    assert_eq!(damage.target_id, Some(-1));
    assert_eq!(damage.effect_num, Some(1_000));
}

#[test]
fn combustion_ignores_attacks_by_other_allies() {
    assert!(combustion_steps(100_000, Vec::new(), vec![108280046]).is_empty());
}

#[test]
fn combustion_skips_a_target_the_attack_killed() {
    assert!(combustion_steps(1, vec![108280046], Vec::new()).is_empty());
}

#[test]
fn extra_attack_grants_disguise_dissolved_after_damage() {
    crate::test_support::init_config();
    let entity = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let run = |extra_kind| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![entity(
                    10,
                    vec![BuffInfo {
                        uid: Some(30),
                        buff_id: Some(31350141),
                        from_uid: Some(11),
                        duration: Some(2),
                        ..Default::default()
                    }],
                )],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, Vec::new())],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog =
            SkillEffectCatalog::from_roots(config::configs::get(), [31090111], [31350141]);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 31090111,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        match extra_kind {
            Some(kind) => invocation.extra_skill_kind = Some(kind),
            None => invocation.mode = SkillExecutionMode::Active,
        }
        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();
        let layer = managers.buff.buff_id_amount(-1, 31350151);
        let has_step = crate::engine::packet::timeline::project_test(&result.frames)
            .unwrap()
            .into_iter()
            .find(|step| step.act_id == Some(31090111))
            .is_some_and(|step| {
                step.act_effect.iter().any(|effect| {
                    effect
                        .fight_step
                        .as_ref()
                        .is_some_and(|child| child.act_id == Some(31350191))
                })
            });
        (layer, has_step)
    };

    assert_eq!(
        run(Some(
            crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction
        )),
        (4, true)
    );
    assert_eq!(run(None), (2, false));
}

#[test]
fn truth_tempered_extra_attack_skips_targets_killed_by_the_attack() {
    crate::test_support::init_config();
    let entity = |uid, hp, buffs| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let truth_tempered = || BuffInfo {
        uid: Some(30),
        buff_id: Some(31350141),
        from_uid: Some(11),
        duration: Some(2),
        ..Default::default()
    };
    let run_cast = |defenders: Vec<FightEntityInfo>, skill_id, explicit_target: Option<i64>| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![entity(10, 100_000, vec![truth_tempered()])],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: defenders,
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog =
            SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], [31350141]);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        if let Some(target_uid) = explicit_target {
            invocation.target = SkillTarget::Explicit(target_uid);
        }
        invocation.extra_skill_kind =
            Some(crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction);
        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();
        let has_step = crate::engine::packet::timeline::project_test(&result.frames)
            .unwrap()
            .into_iter()
            .find(|step| step.act_id == Some(skill_id))
            .is_some_and(|step| {
                step.act_effect.iter().any(|effect| {
                    effect
                        .fight_step
                        .as_ref()
                        .is_some_and(|child| child.act_id == Some(31350191))
                })
            });
        (managers, has_step)
    };

    let (single_managers, single_step) =
        run_cast(vec![entity(-1, 1, Vec::new())], 31090111, Some(-1));
    assert!(!single_step);
    assert_eq!(single_managers.buff.buff_id_amount(-1, 31350151), 2);

    let (mass_managers, mass_step) = run_cast(
        vec![entity(-1, 100_000, Vec::new()), entity(-2, 1, Vec::new())],
        31350152,
        None,
    );
    assert!(mass_step);
    assert_eq!(mass_managers.buff.buff_id_amount(-1, 31350151), 4);
    assert_eq!(mass_managers.buff.buff_id_amount(-2, 31350151), 2);
}

#[test]
fn direct_use_skill_two_inherits_configured_extra_action_for_626208() {
    crate::test_support::init_config();
    let entity = |uid, hp, buffs| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let truth_tempered = BuffInfo {
        uid: Some(30),
        buff_id: Some(31350141),
        from_uid: Some(11),
        duration: Some(2),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100_000, vec![truth_tempered])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 100_000, Vec::new()), entity(-2, 1, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30865143], [31350141]);
    let invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30865143,
    }
    .into();
    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();
    let has_step = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(30865143))
        .is_some_and(|step| {
            step.act_effect.iter().any(|effect| {
                effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|child| child.act_id == Some(31350191))
            })
        });
    assert!(has_step);
    assert_eq!(managers.buff.buff_id_amount(-1, 31350151), 4);
    assert_eq!(managers.buff.buff_id_amount(-2, 31350151), 2);
}

#[test]
fn fallback_single_target_skill_triggers_single_target_psychube() {
    crate::test_support::init_config();
    let entity = |uid, passive_skill| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, vec![435711])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31320151, 435711], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31320151,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    invocation.mode = SkillExecutionMode::Direct;

    run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(10, 435711), 1);
}

#[test]
fn ally_attacked_reaction_runs_after_hit_skills() {
    crate::test_support::init_config();
    let entity = |uid, passive_skill| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, Vec::new()), entity(11, vec![31430152])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                skill_group1: vec![103374111],
                power_infos: vec![PowerInfo {
                    power_id: Some(9),
                    num: Some(0),
                    max: Some(4),
                }],
                ..entity(-1, vec![109320107])
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [103374111, 109320107, 31430152],
        [],
    );
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 103374111,
    }
    .into();
    invocation.card_index = 1;
    invocation.target = SkillTarget::Explicit(10);
    invocation.mode = SkillExecutionMode::Active;

    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    let attack = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(103374111))
        .expect("attack step missing");
    let children: Vec<_> = attack
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref().and_then(|step| step.act_id))
        .collect();
    let after_hit_pos = children
        .iter()
        .position(|&act_id| act_id == 109320107)
        .expect("109320107 AfterHit skill missing");
    let observer_pos = children
        .iter()
        .position(|&act_id| act_id == 31430152)
        .expect("31430152 22213 observer missing");
    assert!(
        after_hit_pos < observer_pos,
        "AfterHit skill 109320107 must project before 22213 observer 31430152: {children:?}"
    );
}

#[test]
fn pickles_ultimate_career_check_buff_emits_in_after_damage_before_after_hit() {
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let run_case = |front_career: i32| {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        model_id: Some(3114),
                        team_type: Some(1),
                        position: Some(1),
                        career: Some(front_career),
                        current_hp: Some(10_000),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            attack: Some(1_000),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        model_id: Some(3063),
                        team_type: Some(1),
                        position: Some(2),
                        career: Some(5),
                        current_hp: Some(10_000),
                        ex_point: Some(0),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            attack: Some(2_000),
                            ..Default::default()
                        }),
                        buffs: vec![BuffInfo {
                            buff_id: Some(30631),
                            uid: Some(100),
                            from_uid: Some(11),
                            count: Some(2),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    career: Some(4),
                    current_hp: Some(100_000),
                    attr: Some(HeroAttribute {
                        hp: Some(100_000),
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
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30630183], []);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 11,
            skill_id: 30630183,
        }
        .into();
        invocation.card_index = 1;
        invocation.target = SkillTarget::Explicit(-1);
        invocation.mode = SkillExecutionMode::Active;

        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();

        crate::engine::packet::timeline::project_test(&result.frames).unwrap()
    };

    let find_positions = |steps: &[sonettobuf::FightStep], expected_buff_id: i32| {
        let attack = steps
            .iter()
            .find(|step| step.act_id == Some(30630183))
            .expect("30630183 step missing");
        let mut moxie_gain = None;
        let mut career_buff = None;
        let mut clarified_topic_step = None;
        for (index, effect) in attack.act_effect.iter().enumerate() {
            if effect.effect_type == Some(EffectType::Expointchange as i32)
                && effect.config_effect == Some(20002)
            {
                moxie_gain = Some(index);
            }
            if effect.effect_type == Some(EffectType::Buffadd as i32)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(expected_buff_id)
            {
                career_buff = Some(index);
            }
            if effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(30631))
            {
                clarified_topic_step = Some(index);
            }
        }
        (moxie_gain, career_buff, clarified_topic_step)
    };

    let same_career_steps = run_case(5);
    let (Some(moxie), Some(same_buff), Some(clarified)) =
        find_positions(&same_career_steps, 30630117)
    else {
        panic!("expected 20002 moxie gain, 30630117 buff add, and 30631 after-hit step");
    };
    assert!(moxie < same_buff && same_buff < clarified);

    let other_career_steps = run_case(3);
    let (Some(moxie), Some(other_buff), Some(clarified)) =
        find_positions(&other_career_steps, 30630116)
    else {
        panic!("expected 20002 moxie gain, 30630116 buff add, and 30631 after-hit step");
    };
    assert!(moxie < other_buff && other_buff < clarified);
}

#[test]
fn multi_target_active_hit_settles_deaths_before_toughness_break_reactions() {
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3114),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(5_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(1_000_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![118350001],
                    toughness_value: Some(100),
                    toughness_point: Some(1),
                    buffs: vec![BuffInfo {
                        buff_id: Some(118350001),
                        uid: Some(200),
                        from_uid: Some(-1),
                        ..Default::default()
                    }],
                    power_infos: vec![PowerInfo {
                        power_id: Some(9),
                        num: Some(0),
                        max: Some(9),
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    passive_skill: vec![109390014],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [311401351, 118350001, 109390014],
        [],
    );
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 311401351,
    }
    .into();
    invocation.card_index = 1;
    invocation.target = SkillTarget::Explicit(-1);
    invocation.mode = SkillExecutionMode::Active;

    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let attack = steps
        .iter()
        .find(|step| step.act_id == Some(311401351))
        .expect("311401351 attack step missing");

    let mut death_reaction_pos = None;
    let mut dead_pos = None;
    let mut toughness_skill_pos = None;
    let mut toughness_buff_act_pos = None;
    for (index, effect) in attack.act_effect.iter().enumerate() {
        if effect.effect_type == Some(EffectType::Dead as i32) && effect.target_id == Some(-4) {
            dead_pos = Some(index);
        }
        if let Some(step) = &effect.fight_step {
            if step.act_id == Some(109390014) && death_reaction_pos.is_none() {
                death_reaction_pos = Some(index);
            }
            if step.act_id == Some(118350001) {
                let is_buff_act = step
                    .act_effect
                    .iter()
                    .any(|inner| inner.effect_type == Some(EffectType::Buffactinfoupdate as i32));
                if is_buff_act && toughness_buff_act_pos.is_none() {
                    toughness_buff_act_pos = Some(index);
                } else if !is_buff_act && toughness_skill_pos.is_none() {
                    toughness_skill_pos = Some(index);
                }
            }
        }
    }

    let death_reaction = death_reaction_pos.expect("109390014 death reaction missing");
    let dead = dead_pos.expect("DEAD @-4 missing");
    let toughness_skill = toughness_skill_pos.expect("118350001 ToughnessBroken skill missing");
    let toughness_buff_act =
        toughness_buff_act_pos.expect("118350001 ToughnessRecover buff act missing");
    assert!(
        death_reaction < dead && dead < toughness_skill && dead < toughness_buff_act,
        "deaths must settle before toughness breaks: death_reaction={death_reaction}, dead={dead}, toughness_skill={toughness_skill}, toughness_buff_act={toughness_buff_act}"
    );
}
