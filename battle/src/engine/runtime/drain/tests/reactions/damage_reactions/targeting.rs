use super::*;
use crate::engine::fight::versions::FightVersion;

#[test]
fn reactive_skill_frame_targets_the_other_team_of_a_hit() {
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
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let event = BattleEvent::Hit(crate::engine::event::payload::HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(100, "SkillDamage"),
        },
        source_uid: 10,
        target_uid: -2,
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

    assert_eq!(reaction_counterparty(&pool, &event, -2), Some(10));
    assert_eq!(reaction_counterparty(&pool, &event, -3), Some(10));
    assert_eq!(reaction_counterparty(&pool, &event, 10), Some(-2));
    assert_eq!(
        reaction_skill_target(
            &pool,
            &event,
            -3,
            crate::engine::skill::condition::registry::ReactionFrameTarget::Counterparty,
            None,
        ),
        Some(10)
    );
    assert_eq!(
        reaction_skill_target(
            &pool,
            &event,
            -3,
            crate::engine::skill::condition::registry::ReactionFrameTarget::CausingFrame,
            Some(-2),
        ),
        Some(-2)
    );
    assert_eq!(
        reaction_skill_target(
            &pool,
            &event,
            -3,
            crate::engine::skill::condition::registry::ReactionFrameTarget::CausingFrame,
            None,
        ),
        Some(-2)
    );
}

#[test]
fn side_state_reactions_anchor_their_frame_to_the_applier() {
    let pool = TargetPool::from_fight(&Fight::default());
    let event = BattleEvent::BuffRemoved(crate::engine::event::payload::BuffChangeEvent {
        source_uid: -1,
        target_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
        buff_uid: 20,
        buff_id: 109320001,
        before_amount: 1,
        after_amount: 0,
        added_totals: None,
        act_id: 0,
        act_value: 0,
        replaced_fixed_max_hp: None,
        replaced_buff_id: None,
        depleted_by: None,
        expiry: crate::engine::event::payload::BuffExpiry::Forced,
    });

    assert_eq!(reaction_counterparty(&pool, &event, -1), Some(-1));
}

#[test]
fn side_originated_reactions_anchor_their_frame_to_the_recipient() {
    let pool = TargetPool::from_fight(&Fight::default());
    let event = BattleEvent::BuffAdded(crate::engine::event::payload::BuffChangeEvent {
        source_uid: crate::engine::fight::rules::DEFENDER_SIDE_UID,
        target_uid: 10,
        buff_uid: 1339,
        buff_id: 6305029,
        before_amount: 0,
        after_amount: 1,
        added_totals: None,
        act_id: 0,
        act_value: 0,
        replaced_fixed_max_hp: None,
        replaced_buff_id: None,
        depleted_by: None,
        expiry: crate::engine::event::payload::BuffExpiry::None,
    });

    assert_eq!(reaction_counterparty(&pool, &event, 10), Some(10));
}

#[test]
fn attack_consumption_keeps_first_hit_entity_order() {
    let hit = |source_uid, target_uid| {
        BattleEvent::Hit(crate::engine::event::payload::HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(100, "SkillDamage"),
            },
            source_uid,
            target_uid,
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
        })
    };
    let events = [hit(10, -2), hit(10, -1), hit(11, -2)];

    assert_eq!(
        ordered_hit_entities(&events, |hit| hit.source_uid),
        [10, 11]
    );
    assert_eq!(
        ordered_hit_entities(&events, |hit| hit.target_uid),
        [-2, -1]
    );
}

#[test]
fn rousing_morale_consumes_before_status_count_reaction() {
    crate::test_support::init_config();
    let mut buffs = [
        31450171, 31450141, 31450143, 30250001, 31440116, 31450111, 31450132,
    ]
    .into_iter()
    .enumerate()
    .map(|(index, buff_id)| BuffInfo {
        uid: Some(index as i64 + 1),
        buff_id: Some(buff_id),
        from_uid: Some(10),
        ..Default::default()
    })
    .collect::<Vec<_>>();
    buffs.push(BuffInfo {
        uid: Some(30),
        buff_id: Some(301),
        count: Some(1),
        layer: Some(1),
        from_uid: Some(10),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                career: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    attack: Some(100),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs,
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                career: Some(1),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                passive_skill: vec![103374114],
                power_infos: vec![PowerInfo {
                    power_id: Some(10),
                    num: Some(10),
                    max: Some(100),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    assert_eq!(
        managers.buff.visible_stacked_status_type_count(10, &[1, 5]),
        6
    );
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31090111, 103374114], []);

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
        SkillInvocation {
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id: 31090111,
            }
            .into()
        },
    )
    .unwrap();

    assert_eq!(
        managers.buff.visible_stacked_status_type_count(10, &[1, 5]),
        5
    );
    assert!(managers.buff.snapshot(10, 30).is_none());
    // Obscurity drops by 2 (BeAttacked) instead of 2 + 3 (HasTypeBuffMoreThan 6#1,5).
    assert_eq!(managers.eureka.get(-1, 10).current, 8);
}

#[test]
fn target_bullet_proc_spends_a_charge_after_granting_the_debuff() {
    crate::test_support::init_config();
    let source = FightEntityInfo {
        uid: Some(10),
        team_type: Some(1),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            attack: Some(100),
            hp: Some(10_000),
            ..Default::default()
        }),
        skill_group1: vec![30920131],
        buffs: [(30, 30920156, 2), (31, 31020117, 0)]
            .into_iter()
            .map(|(uid, buff_id, count)| BuffInfo {
                uid: Some(uid),
                buff_id: Some(buff_id),
                count: (count > 0).then_some(count),
                from_uid: Some(10),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2]
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    for spends_charge in [true, false] {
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
            SkillInvocation {
                mode: SkillExecutionMode::Active,
                target: SkillTarget::Explicit(-1),
                ..SkillRequest {
                    source_uid: 10,
                    skill_id: 30920131,
                }
                .into()
            },
        )
        .unwrap();

        let steps =
            crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
                .unwrap();
        let attack = steps
            .iter()
            .find_map(|step| crate::test_support::find_step(step, 30920131))
            .unwrap();
        let frames = &attack.act_effect;
        let grant = frames
            .iter()
            .position(|effect| {
                effect.fight_step.as_ref().is_some_and(|step| {
                    step.act_effect
                        .iter()
                        .any(|effect| effect.buff_act_id == Some(503))
                })
            })
            .unwrap();
        let spend = frames.iter().position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_effect.iter().any(|effect| {
                    effect
                        .buff
                        .as_ref()
                        .is_some_and(|buff| buff.uid == Some(30) && buff.count == Some(1))
                })
            })
        });
        if spends_charge {
            assert!(spend.is_some_and(|spend| spend > grant));
        } else {
            assert_eq!(spend, None);
        }
        assert_eq!(
            managers.buff.snapshot(10, 30).and_then(|buff| buff.count),
            Some(1)
        );
        assert!(managers.buff.has_active_buff_id_or_type(-1, 30920158));
        assert!(!managers.buff.has_active_buff_id_or_type(-2, 30920158));
        assert!(result.events.iter().any(|event| matches!(event,
            BattleEvent::Hit(hit) if hit.skill_id == 30920131 && hit.target_uid == -2
        )));
    }
}

#[test]
fn big_skill_attack_charge_consumes_inline_before_reactions() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    attack: Some(1_000),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                skill_group1: vec![311401351],
                buffs: vec![
                    BuffInfo {
                        uid: Some(50),
                        buff_id: Some(31210133),
                        count: Some(1),
                        layer: Some(4),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(51),
                        buff_id: Some(301),
                        count: Some(1),
                        layer: Some(1),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(100_000),
                    attr: Some(HeroAttribute {
                        hp: Some(100_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![109390004],
                    buffs: vec![BuffInfo {
                        uid: Some(60),
                        buff_id: Some(109390001),
                        layer: Some(3),
                        from_uid: Some(-1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(1),
                    attr: Some(HeroAttribute {
                        hp: Some(1),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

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
        SkillInvocation {
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id: 311401351,
            }
            .into()
        },
    )
    .unwrap();

    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    let attack = steps
        .iter()
        .find_map(|step| crate::test_support::find_step(step, 311401351))
        .unwrap();
    let effects = &attack.act_effect;
    let last_damage = effects
        .iter()
        .rposition(|effect| effect.hurt_info.is_some())
        .expect("Ultimate damage effect");
    let big_skill_del = effects
        .iter()
        .position(|effect| {
            effect.fight_step.is_none()
                && effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                && effect
                    .buff
                    .as_ref()
                    .is_some_and(|buff| buff.buff_id == Some(31210133) && buff.uid == Some(50))
        })
        .expect("bare inline BUFFDEL for 31210133");
    let dead_pos = effects
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Dead as i32)
                && effect.target_id == Some(-2)
        })
        .expect("DEAD for defeated target -2");
    let be_attacked_step = effects
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(109390004))
        })
        .expect("BeAttacked child step 109390004");
    let rousing_del_step = effects
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_id == Some(301)
                    && step.act_effect.iter().any(|inner| {
                        inner.effect_type
                            == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                            && inner.buff.as_ref().is_some_and(|buff| buff.uid == Some(51))
                    })
            })
        })
        .expect("deferred 301 child step after hit reactions");

    assert!(big_skill_del > last_damage);
    assert!(rousing_del_step > big_skill_del);
    assert!(rousing_del_step < dead_pos);
    assert!(rousing_del_step < be_attacked_step);
    assert!(managers.buff.snapshot(10, 50).is_none());
    assert!(managers.buff.snapshot(10, 51).is_none());
}

#[test]
fn hit_passives_interleave_attacked_and_threshold_skills_per_target() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    attack: Some(2_000),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                skill_group1: vec![312101313],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(100_000),
                    attr: Some(HeroAttribute {
                        hp: Some(100_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![109390004, 103360262],
                    buffs: vec![BuffInfo {
                        uid: Some(60),
                        buff_id: Some(109390001),
                        layer: Some(3),
                        from_uid: Some(-1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(100_000),
                    attr: Some(HeroAttribute {
                        hp: Some(100_000),
                        ..Default::default()
                    }),
                    passive_skill: vec![109390013],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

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
        SkillInvocation {
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id: 312101313,
            }
            .into()
        },
    )
    .unwrap();

    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    let attack = steps
        .iter()
        .find_map(|step| crate::test_support::find_step(step, 312101313))
        .unwrap();
    let pos_boss_be_attacked = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(109390004))
        })
        .unwrap();
    let pos_boss_threshold = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(103360262))
        })
        .unwrap();
    let pos_second_be_attacked = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(109390013))
        })
        .unwrap();

    assert!(pos_boss_be_attacked < pos_boss_threshold);
    assert!(pos_boss_threshold < pos_second_be_attacked);
}
