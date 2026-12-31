use super::*;

#[test]
fn mane_mass_attack_orders_direct_hit_before_after_hit_and_shared_damage_after() {
    crate::test_support::init_config();
    let fight = shared_damage_reaction_fight();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    assert_eq!(
        managers.entity.passive_source(13, 434111),
        crate::engine::entity::passive::PassiveSourceKind::Psychube
    );
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [109380001, 109380006, 312301533, 434111],
        [],
    );
    let attacked = crate::engine::skill::subscriber::for_compiled_event(
        &pool,
        &managers,
        &catalog,
        crate::engine::event::kind::EventKind::TargetAttacked,
    )
    .unwrap()
    .skills
    .into_iter()
    .find(|subscriber| subscriber.skill_id == 434111)
    .unwrap();
    assert_eq!(
        attacked.key.timing,
        crate::engine::event::subscription::ReactionTiming::AttackedSkills
    );
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 109380001,
    }
    .into();
    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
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

    let mut skills = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
        collect_reaction_order_skills(&step, &mut skills);
    }
    assert_eq!(skills, vec![312301533, 434111, 109380006, 434111]);
}

#[test]
fn single_target_shared_and_direct_hits_order_around_after_hit() {
    crate::test_support::init_config();
    let fight = shared_damage_reaction_fight();
    let pool = TargetPool::from_fight(&fight);
    let mut catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [109380006, 312301533, 434111], []);
    catalog.insert(ParsedSkillEffect {
        skill_id: 1,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(1, 1_000);
    catalog.insert_logic_target(1, 1);

    let run_single_hit = |target_uid| {
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: -1,
            skill_id: 1,
        }
        .into();
        invocation.target = SkillTarget::Explicit(target_uid);
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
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
        let mut skills = Vec::new();
        for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
            collect_reaction_order_skills(&step, &mut skills);
        }
        skills
    };

    assert_eq!(run_single_hit(11), vec![109380006, 434111]);
    assert_eq!(run_single_hit(13), vec![434111, 109380006]);
}

#[test]
fn current_hp_damage_reads_each_target_after_prior_shared_damage_settles() {
    crate::test_support::init_config();
    let ally = |position, uid, buff_uid| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(1),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            ..Default::default()
        }),
        buffs: vec![BuffInfo {
            uid: Some(buff_uid),
            buff_id: Some(31090121),
            from_uid: Some(13),
            layer: Some(3),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                ally(1, 10, 50),
                ally(2, 11, 51),
                ally(3, 12, 52),
                ally(4, 13, 53),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(10_000),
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
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(30014, "OriginDamage"),
                vec![1, AttrId::CurrentHp as i32, 400],
                Vec::new(),
            ),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    catalog.insert_logic_target(100, 202);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;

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

    for uid in [10, 11, 12, 13] {
        assert_eq!(managers.hp.current(uid), 6_561);
    }
}

#[test]
fn shell_owner_death_pipeline_expires_deployed_shells_without_returning_stock() {
    crate::test_support::init_config();
    let mut fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                passive_skill: vec![31090141],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(10_000),
                buffs: vec![BuffInfo {
                    uid: Some(52),
                    buff_id: Some(31090112),
                    layer: Some(3),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    fight.attacker.as_mut().unwrap().entitys[0].current_hp = Some(0);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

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

    assert_eq!(managers.buff.buff_id_amount(-1, 31090112), 0);
    assert_eq!(managers.buff.buff_id_amount(10, 31090111), 0);
}

#[test]
fn cold_current_reacts_once_per_recipient_of_a_mass_attack() {
    crate::test_support::init_config();
    let passive = 523000342;
    let lilya_passive = 303004010;
    let single = 30040111;
    let mass = 303004014;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                current_hp: Some(10_000),
                passive_skill: vec![lilya_passive],
                attr: Some(HeroAttribute {
                    attack: Some(100),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: (1..=3)
                .map(|position| FightEntityInfo {
                    uid: Some(-i64::from(position)),
                    position: Some(position),
                    current_hp: Some(10_000),
                    passive_skill: vec![passive],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [single, mass, passive, lilya_passive],
        [],
    );
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_hidden_crits(mass, 10, [true, true]);

    for (skill_id, expected) in [(single, [0, 0, 0]), (mass, [1, 1, 0])] {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();

        assert_eq!([-1, -2, -3].map(|uid| managers.ex_point.get(uid)), expected);
        assert_eq!(managers.buff.has_buff_id(10, 4041), skill_id == mass);
        if skill_id == mass {
            let fervor = result.events.iter().position(|event| {
                matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 303004011)
            });
            let moxie = result.events.iter().position(|event| {
                matches!(event, BattleEvent::ExPointChanged(change) if change.target_uid == -1)
            });
            assert!(fervor.unwrap() < moxie.unwrap());
        }
    }
}

#[test]
fn target_attacked_passive_and_be_attacked_buff_act_share_one_hit_payload() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                passive_skill: vec![530000151],
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(530000111),
                        layer: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(30620111),
                        layer: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let event = BattleEvent::Hit(crate::engine::event::payload::HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(100, "SkillDamage"),
        },
        source_uid: 10,
        target_uid: -1,
        skill_id: 100,
        amount: 50,
        resolved_damage: 50,
        shield_absorbed: 0,
        is_crit: false,
        career_restraint: false,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        typed_attack: None,
        share_count: 0,
        received_share_count: 0,
        action_receipts: Vec::new(),
        defeat: None,
        assassinate: false,
        ignore_riposte: false,
    });

    let result = run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        event,
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(-1, 530000111));
    assert!(managers.buff.snapshot(-1, 21).is_none());
    assert_eq!(managers.ex_point.get(10), 1);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert!(steps.iter().any(|step| step.act_id == Some(530000151)));
    assert!(steps.iter().any(|step| step.act_id == Some(30620111)));
}

#[test]
fn entity_defeat_passive_executes_each_configured_sibling_slot() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                passive_skill: vec![30865186],
                attr: Some(HeroAttribute {
                    attack: Some(1_000),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30860113),
                    layer: Some(2),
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
                    current_hp: Some(0),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        defense: Some(500),
                        mdefense: Some(500),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        defense: Some(500),
                        mdefense: Some(500),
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
    let event = BattleEvent::EntityDied(crate::engine::event::payload::EntityDiedEvent {
        source_uid: 10,
        target_uid: -1,
    });

    let dispatched = dispatcher::dispatch_event(
        &pool.runtime_view(&managers),
        &managers,
        &catalog,
        &mut RoundDeterminism::default(),
        &event,
    )
    .unwrap();
    let mut slots = dispatched
        .passes()
        .flat_map(|pass| &pass.skills)
        .filter(|(subscriber, _)| subscriber.skill_id == 30865186)
        .filter_map(|(subscriber, _)| subscriber.slot_index)
        .collect::<Vec<_>>();
    slots.sort_unstable();
    assert_eq!(slots, vec![4, 5]);

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        event,
    )
    .unwrap();

    assert_eq!(managers.buff.snapshot(10, 20).unwrap().layer, Some(4));
}
