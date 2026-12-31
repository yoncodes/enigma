use super::*;

#[test]
fn lucy_entity_defeat_follow_up_respects_its_configured_round_limit() {
    crate::test_support::init_config();

    let fires = |passive_skill, round_limit| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    passive_skill: vec![passive_skill],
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
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(-1),
                        team_type: Some(2),
                        current_hp: Some(0),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-2),
                        team_type: Some(2),
                        current_hp: Some(1_000_000),
                        attr: Some(HeroAttribute {
                            hp: Some(1_000_000),
                            defense: Some(100),
                            mdefense: Some(100),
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
        let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
        let mut managers = BattleManagers::seeded(&fight);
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
        let effect = catalog.get(passive_skill).unwrap();
        let subscriber = dispatched
            .passes()
            .flat_map(|pass| &pass.skills)
            .map(|(subscriber, _)| subscriber)
            .find(|subscriber| {
                subscriber.skill_id == passive_skill
                    && subscriber
                        .slot_index
                        .is_some_and(|slot| effect.slots[slot].round_limit == round_limit)
            })
            .unwrap();
        let slot_index = subscriber.slot_index.unwrap();
        let slot = &effect.slots[slot_index];
        assert_eq!(slot.round_limit, round_limit);
        let can_fire = |managers: &BattleManagers| {
            managers.can_fire_rule(
                10,
                passive_skill,
                catalog.rule_limit_owner(passive_skill, slot_index),
                slot.limit,
                slot.round_limit,
            )
        };

        for _ in 0..round_limit {
            assert!(can_fire(&managers));
            run_event(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
                event.clone(),
            )
            .unwrap();
        }

        assert!(!can_fire(&managers));
        for _ in 0..2 {
            run_event(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
                event.clone(),
            )
            .unwrap();
        }
        assert!(!can_fire(&managers));
        managers.begin_round();
        assert!(can_fire(&managers));
        run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            event,
        )
        .unwrap();
        assert_eq!(can_fire(&managers), round_limit > 1);
    };

    fires(30865171, 2);
    fires(30865175, 4);
    fires(30865186, 4);
}

#[test]
fn restrained_ultimate_consumes_bedrock_before_damage_once_per_round() {
    crate::test_support::init_config();
    let fight = || Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                career: Some(3),
                current_hp: Some(10_000),
                ex_point: Some(5),
                ex_skill: Some(30060133),
                skill_group1: vec![30060111],
                attr: Some(HeroAttribute {
                    attack: Some(1),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                career: Some(8),
                weak_careers: vec![3],
                current_hp: Some(1_000_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000_000),
                    ..Default::default()
                }),
                passive_skill: vec![109360013],
                buffs: vec![BuffInfo {
                    uid: Some(100),
                    buff_id: Some(109360005),
                    from_uid: Some(-1),
                    layer: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let action = |skill_id| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        invocation.mode = SkillExecutionMode::Active;
        invocation
    };
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let context = TargetContext {
        current_round: 1,
        ..Default::default()
    };

    let normal_fight = fight();
    let normal_pool = TargetPool::from_fight(&normal_fight);
    let mut normal_managers = BattleManagers::seeded(&normal_fight);
    run_action(
        BattleAccess::new(
            &mut normal_managers,
            &normal_pool,
            &catalog,
            &mut RoundDeterminism::default(),
            context,
        ),
        [],
        None,
        action(30060111),
    )
    .unwrap();
    assert_eq!(normal_managers.buff.buff_id_amount(-1, 109360005), 7);

    let ultimate_fight = fight();
    let ultimate_pool = TargetPool::from_fight(&ultimate_fight);
    let mut ultimate_managers = BattleManagers::seeded(&ultimate_fight);
    let ultimate_result = run_action(
        BattleAccess::new(
            &mut ultimate_managers,
            &ultimate_pool,
            &catalog,
            &mut RoundDeterminism::default(),
            context,
        ),
        [],
        Some(ExPointCommand::Spend(ExPointChange {
            origin: CARD_PLAY_ORIGIN,
            source_uid: 10,
            target_uid: 10,
            delta: -5,
            config_effect: 0,
            effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
        })),
        action(30060133),
    )
    .unwrap();
    assert_eq!(ultimate_managers.buff.buff_id_amount(-1, 109360005), 0);

    fn ordered_changes<'a>(
        frame: &'a crate::engine::runtime::record::SemanticFrame,
        changes: &mut Vec<&'a BattleChange>,
    ) {
        for item in &frame.items {
            match item {
                crate::engine::runtime::record::FrameItem::Change(change) => changes.push(change),
                crate::engine::runtime::record::FrameItem::Child(child) => {
                    ordered_changes(child, changes)
                }
                crate::engine::runtime::record::FrameItem::Cue(_) => {}
            }
        }
    }
    let mut changes = Vec::new();
    for frame in &ultimate_result.frames {
        ordered_changes(frame, &mut changes);
    }
    let bedrock_removal = changes
        .iter()
        .position(|change| {
            matches!(
                change,
                BattleChange::Buff(change)
                    if change.change.removed.iter().any(|removed| {
                        removed.buff.buff_id == Some(109360005)
                    })
            )
        })
        .unwrap();
    let incoming_damage = changes
        .iter()
        .position(|change| {
            matches!(
                change,
                BattleChange::Hp(change)
                    if change.target_uid == -1 && change.damage.is_some()
            )
        })
        .unwrap();
    assert!(bedrock_removal < incoming_damage);

    run(
        &mut ultimate_managers,
        &ultimate_pool,
        &catalog,
        &mut RoundDeterminism::default(),
        context,
        [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: -1,
                target_uid: -1,
                buff_id: 109360005,
                amount: Some(10),
                occurrences: 1,
                child_uid_reservations: 0,
            },
        )))],
    )
    .unwrap();
    run_action(
        BattleAccess::new(
            &mut ultimate_managers,
            &ultimate_pool,
            &catalog,
            &mut RoundDeterminism::default(),
            context,
        ),
        [],
        None,
        action(30060133),
    )
    .unwrap();
    assert_eq!(ultimate_managers.buff.buff_id_amount(-1, 109360005), 10);
}

#[test]
fn gorgon_death_kills_tentacles_and_exposes_the_core() {
    crate::test_support::init_config();
    let entity = |uid, model_id, position, hp, passive_skill| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        position: Some(position),
        team_type: Some(2),
        current_hp: Some(hp),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 150401, 1, 10_000, vec![114200141]),
                entity(-2, 150402, 2, 10_000, vec![]),
                entity(-3, 150403, 3, 10_000, vec![]),
            ],
            sp_entitys: vec![entity(-4, 150404, 4, 10_000, vec![114200143])],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    managers.hp.lose(-1, 10_000, 10, None);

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

    assert_eq!(managers.hp.current(-2), 0);
    assert_eq!(managers.hp.current(-3), 0);
    assert_eq!(managers.hp.current(-1), 5_000);
    assert!(managers.buff.has_buff_id(-4, 11410082));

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

    assert_eq!(managers.hp.current(-1), 5_000);
}

#[test]
fn active_skill_publishes_hits_between_after_damage_and_after_hit_rows() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                skill_group1: vec![31280111],
                attr: Some(HeroAttribute {
                    attack: Some(1_000),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        uid: Some(30),
                        buff_id: Some(31280113),
                        layer: Some(50),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(33),
                        buff_id: Some(4150002),
                        count: Some(1),
                        layer: Some(1),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(34),
                        buff_id: Some(430111),
                        count: Some(1),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                passive_skill: vec![530000151],
                buffs: vec![
                    BuffInfo {
                        uid: Some(31),
                        buff_id: Some(31280111),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(32),
                        buff_id: Some(530000111),
                        layer: Some(2),
                        from_uid: Some(-1),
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
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31280111,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    let result = run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let effects = &steps
        .iter()
        .find(|step| step.act_id == Some(31280111))
        .unwrap()
        .act_effect;
    let fear_act_info = effects
        .iter()
        .position(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Buffactinfoupdate as i32)
                && effect.target_id == Some(-1)
        })
        .unwrap();
    let fear_delete = effects
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31280111)
        })
        .unwrap();
    let fear = effects
        .iter()
        .rposition(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31280111))
        .unwrap();
    let attacked = effects
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().and_then(|step| step.act_id) == Some(530000151)
        })
        .unwrap();
    let combustion_cleanup = effects
        .iter()
        .position(|effect| effect.fight_step.as_ref().and_then(|step| step.act_id) == Some(4150002))
        .unwrap();
    let incantation_cleanup: Vec<_> = effects
        .iter()
        .enumerate()
        .filter_map(|(index, effect)| {
            (effect.fight_step.as_ref().and_then(|step| step.act_id) == Some(430111))
                .then_some(index)
        })
        .collect();
    let [incantation_cleanup] = incantation_cleanup.as_slice() else {
        panic!("expected one Incantation Might expiry");
    };
    let shock_wave = effects
        .iter()
        .position(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31280113))
        .unwrap();

    assert!(fear_act_info < fear_delete);
    assert!(
        fear < attacked
            && attacked < combustion_cleanup
            && combustion_cleanup < *incantation_cleanup
            && *incantation_cleanup < shock_wave,
        "fear={fear} attacked={attacked} combustion_cleanup={combustion_cleanup} incantation_cleanup={incantation_cleanup} shock_wave={shock_wave}"
    );
}

#[test]
fn reaction_round_cap_is_spent_when_each_queued_cast_starts() {
    crate::test_support::init_config();
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1), entity(20, 1), entity(30, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 300,
        slots: Vec::new(),
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let key = crate::engine::skill::rule::DefinitionKey::new(10010, "BeAttackedFromUseSkill");
    let cast = |target| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 30,
            skill_id: 300,
        }
        .into();
        invocation.target = SkillTarget::Explicit(target);
        invocation.round_cap = Some(crate::engine::skill::action::BuffActRoundCap {
            owner_uid: 30,
            buff_uid: 0,
            key,
            limit: 2,
        });
        RuleOp::Skill(invocation)
    };

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [cast(10), cast(20), cast(30)],
    )
    .unwrap();

    let completed = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::SkillAction(action)
                if action.phase == crate::engine::skill::action::SkillPhase::AfterHit =>
            {
                Some(action.target_uid)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(completed, vec![10, 20]);
    assert!(!managers.can_fire_buff_act(30, 0, key, 2));
    assert!(managers.can_fire_buff_act(30, 0, key, 3));
}

#[test]
fn be_attacked_from_use_skill_drains_in_roster_order_and_rechecks_hp_threshold() {
    crate::test_support::init_config();
    let key = crate::engine::skill::rule::DefinitionKey::new(10010, "BeAttackedFromUseSkill");
    let run_case = |vila_start_hp: i32| {
        let buff = |uid, buff_id| sonettobuf::BuffInfo {
            uid: Some(uid),
            buff_id: Some(buff_id),
            from_uid: Some(30),
            duration: Some(99),
            count: Some(1),
            ..Default::default()
        };
        let ally = |uid, current_hp, attack, buffs| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(1),
            current_hp: Some(current_hp),
            attr: Some(HeroAttribute {
                hp: Some(10_000),
                attack: Some(attack),
                defense: Some(100),
                mdefense: Some(100),
                ..Default::default()
            }),
            buffs,
            ..Default::default()
        };
        let enemy = FightEntityInfo {
            uid: Some(-1),
            team_type: Some(2),
            current_hp: Some(100_000),
            attr: Some(HeroAttribute {
                hp: Some(100_000),
                attack: Some(1_000),
                defense: Some(100),
                mdefense: Some(100),
                ..Default::default()
            }),
            ..Default::default()
        };
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![
                    ally(10, 6_000, 100, vec![buff(1, 30870301)]),
                    ally(
                        30,
                        vila_start_hp,
                        3_000,
                        vec![buff(2, 30870301), buff(3, 30870131)],
                    ),
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![enemy],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
        let mut managers = BattleManagers::seeded(&fight);
        let mut attack: SkillInvocation = SkillRequest {
            source_uid: -1,
            skill_id: 109400110,
        }
        .into();
        attack.mode = crate::engine::skill::action::SkillExecutionMode::Active;
        attack.target = SkillTarget::Explicit(30);

        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(attack)],
        )
        .unwrap();

        let healed_targets = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::SkillAction(action)
                    if action.skill_id == 30870121
                        && action.phase == crate::engine::skill::action::SkillPhase::AfterHit =>
                {
                    Some(action.target_uid)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let second_charge_available = managers.can_fire_buff_act(30, 0, key, 2);
        (
            healed_targets,
            second_charge_available,
            managers.hp.current(30),
        )
    };

    // Hit order is [30, 10], but roster order drains 10 first; its Wordless Song heals 30 above
    // 70% HP, so 30's queued reaction is skipped without spending the second round-cap charge.
    let (targets_healed_above, second_charge_available, vila_hp_after) = run_case(6_800);
    assert!(
        vila_hp_after >= 7_000,
        "expected 30 healed >= 70%, got {vila_hp_after}"
    );
    assert_eq!(targets_healed_above, vec![10]);
    assert!(second_charge_available);

    // Control: when 30 stays below 70% after 10's heal, both fire in roster order [10, 30].
    let (targets_still_low, second_charge_available_low, _) = run_case(3_000);
    assert_eq!(targets_still_low, vec![10, 30]);
    assert!(!second_charge_available_low);
}

#[test]
fn per_team_entity_exit_batches_double_defeat_after_dead_and_respects_round_limit() {
    crate::test_support::init_config();

    let attacker = |uid, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(10_000),
        passive_skill,
        attr: Some(HeroAttribute {
            attack: Some(10_000),
            hp: Some(10_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let defender = |uid, hp, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(hp),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![attacker(10, Vec::new()), attacker(20, vec![30865186])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                defender(-1, 1_000_000, vec![103374115]),
                defender(-2, 100, Vec::new()),
                defender(-3, 100, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: 9001,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(9001, 1_000);
    catalog.insert_logic_target(9001, 202);
    let pool = TargetPool::from_fight(&fight);

    let run_double_kill = |pre_fires: i32| {
        let mut managers = BattleManagers::seeded(&fight);
        for _ in 0..pre_fires {
            managers.mark_rule_fired(20, 30865186, catalog.rule_limit_owner(30865186, 5));
        }
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 9001,
        }
        .into();
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        (managers, steps)
    };

    fn collect(
        steps: &[sonettobuf::FightStep],
        dead_positions: &mut Vec<usize>,
        exit_frames: &mut Vec<(usize, Option<i64>, i32)>,
        followups: &mut usize,
        counter: &mut usize,
    ) {
        for step in steps {
            for act in &step.act_effect {
                let index = *counter;
                *counter += 1;
                if act.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Dead as i32) {
                    dead_positions.push(index);
                }
                if let Some(child) = act.fight_step.as_ref() {
                    if child.act_id == Some(30865186) {
                        exit_frames.push((index, child.to_id, child.act_effect.len() as i32));
                    }
                    if child.act_id == Some(30860143) {
                        *followups += 1;
                    }
                    collect(
                        std::slice::from_ref(child),
                        dead_positions,
                        exit_frames,
                        followups,
                        counter,
                    );
                }
            }
        }
    }

    let (managers, steps) = run_double_kill(0);
    let mut dead_positions = Vec::new();
    let mut exit_frames = Vec::new();
    let mut followups = 0;
    let mut counter = 0;
    collect(
        &steps,
        &mut dead_positions,
        &mut exit_frames,
        &mut followups,
        &mut counter,
    );
    assert_eq!(dead_positions.len(), 2, "steps={steps:#?}");
    assert_eq!(exit_frames.len(), 1, "exit_frames={exit_frames:#?}");
    assert!(dead_positions.iter().all(|&dead| dead < exit_frames[0].0));
    assert_eq!(exit_frames[0].1, Some(20));
    assert_eq!(followups, 2);
    assert_eq!(managers.buff.buff_id_amount(20, 30860113), 4);
    assert!(!managers.can_fire_rule(20, 30865186, catalog.rule_limit_owner(30865186, 5), 0, 2));
    assert!(managers.can_fire_rule(20, 30865186, catalog.rule_limit_owner(30865186, 5), 0, 3));

    let (clamped_managers, clamped_steps) = run_double_kill(3);
    let mut clamped_followups = 0;
    let mut clamped_counter = 0;
    collect(
        &clamped_steps,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut clamped_followups,
        &mut clamped_counter,
    );
    assert_eq!(clamped_followups, 1);
    assert_eq!(clamped_managers.buff.buff_id_amount(20, 30860113), 4);
    assert!(!clamped_managers.can_fire_rule(
        20,
        30865186,
        catalog.rule_limit_owner(30865186, 5),
        0,
        4,
    ));
}

#[test]
fn per_team_entity_exit_ignores_revived_targets_in_batch() {
    crate::test_support::init_config();

    let attacker = |uid, attack, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(10_000),
        passive_skill,
        attr: Some(HeroAttribute {
            attack: Some(attack),
            hp: Some(10_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let defender = |uid, hp, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(hp),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let run_with_revives = |revive_two: bool| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![
                    attacker(10, 10_000, Vec::new()),
                    attacker(20, 1, vec![30865186]),
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    defender(-1, 1_000_000, Vec::new()),
                    defender(-2, 100, vec![811201]),
                    defender(-3, 100, if revive_two { vec![811201] } else { Vec::new() }),
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        catalog.insert(ParsedSkillEffect {
            skill_id: 9001,
            slots: Vec::new(),
        });
        catalog.insert_damage_rate(9001, 1_000);
        catalog.insert_logic_target(9001, 202);
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 9001,
        }
        .into();
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
        run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();
        managers.buff.buff_id_amount(20, 30860113)
    };

    assert_eq!(run_with_revives(false), 2);
    assert_eq!(run_with_revives(true), 0);
}

#[test]
fn ancestor_reactive_skill_does_not_reenter_on_its_own_descendant_ally_action() {
    crate::test_support::init_config();

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(37),
                    model_id: Some(3066),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    level: Some(180),
                    passive_skill: vec![306601951],
                    power_infos: vec![sonettobuf::PowerInfo {
                        power_id: Some(1),
                        num: Some(10),
                        max: Some(10),
                    }],
                    attr: Some(HeroAttribute {
                        attack: Some(1_000),
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3094),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    level: Some(180),
                    skill_group1: vec![30941172],
                    attr: Some(HeroAttribute {
                        attack: Some(1_000),
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1_000_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000_000),
                    defense: Some(100),
                    mdefense: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: 9001,
        slots: Vec::new(),
    });
    catalog.insert_logic_target(9001, 202);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let context = TargetContext {
        current_round: 1,
        ..Default::default()
    };

    fn count_skill_steps(steps: &[sonettobuf::FightStep], skill_id: i32) -> usize {
        steps
            .iter()
            .map(|step| {
                usize::from(step.act_id == Some(skill_id))
                    + step
                        .act_effect
                        .iter()
                        .filter_map(|effect| effect.fight_step.as_ref())
                        .map(|nested| count_skill_steps(std::slice::from_ref(nested), skill_id))
                        .sum::<usize>()
            })
            .sum()
    }

    let mut active: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 9001,
    }
    .into();
    active.target = SkillTarget::Explicit(-1);
    active.mode = SkillExecutionMode::Active;
    let first = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            context,
        ),
        [],
        None,
        active,
    )
    .unwrap();
    let first_steps = crate::engine::packet::timeline::project_test(&first.frames).unwrap();
    assert_eq!(count_skill_steps(&first_steps, 306601851), 1);
    assert_eq!(managers.eureka.get(37, 1).current, 5);

    let mut sibling_extra: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30941172,
    }
    .into();
    sibling_extra.target = SkillTarget::Explicit(-1);
    sibling_extra.mode = SkillExecutionMode::Active;
    let second = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            context,
        ),
        [],
        None,
        sibling_extra,
    )
    .unwrap();
    let second_steps = crate::engine::packet::timeline::project_test(&second.frames).unwrap();
    assert_eq!(count_skill_steps(&second_steps, 306601851), 1);
    assert_eq!(managers.eureka.get(37, 1).current, 0);
}
