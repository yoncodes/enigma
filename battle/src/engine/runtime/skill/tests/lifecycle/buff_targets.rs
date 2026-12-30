use super::*;

fn target_301_fight() -> Fight {
    let entity = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        ..Default::default()
    };
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100), entity(11, 0)],
            sub_entitys: vec![entity(12, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 100), entity(-3, 0)],
            sub_entitys: vec![entity(-2, 100)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn buff_grant_targets(ops: &[RuleOp], buff_id: i32) -> Vec<i64> {
    ops.iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.buff_id == buff_id =>
            {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn unbound_target_301_add_buff_covers_only_active_entities() {
    crate::test_support::init_config();
    let fight = target_301_fight();
    let ops = emit_all_ops(
        SkillRequest {
            source_uid: 10,
            skill_id: 303901431,
        }
        .into(),
        &BattleManagers::seeded(&fight),
        &TargetPool::from_fight(&fight),
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Setup {
            stage: SetupStage::EnterFight,
            priority: 0,
        },
    )
    .unwrap();

    assert_eq!(buff_grant_targets(&ops, 303901411), [10, -1]);
}

#[test]
fn hit_bound_target_301_add_buff_stays_on_attacked_enemies() {
    crate::test_support::init_config();
    let fight = target_301_fight();
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 6190237,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(208, "None"));
    invocation.phase = Some(SkillPhase::AfterDamage);
    invocation.mode = SkillExecutionMode::Active;
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: -1,
        card_index: 0,
        skill_id: 6190237,
        target_uid: 10,
        target_uids: vec![10],
        attacked_target_uids: vec![10],
        phase: SkillPhase::AfterDamage,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 0,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 1,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });
    let ops = emit_all_ops(
        invocation,
        &BattleManagers::seeded(&fight),
        &TargetPool::from_fight(&fight),
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Event(event),
    )
    .unwrap();

    for buff_id in [90271, 90231, 90161, 90221, 6190534] {
        assert_eq!(buff_grant_targets(&ops, buff_id), [10]);
    }
}

#[test]
fn hit_bound_self_target_add_buff_stays_on_the_owner() {
    crate::test_support::init_config();
    let fight = target_301_fight();
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 119381141,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(208, "None"));
    invocation.phase = Some(SkillPhase::AfterDamage);
    invocation.mode = SkillExecutionMode::Active;
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 30060117,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: SkillPhase::AfterDamage,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 0,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 1,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });
    let ops = emit_all_ops(
        invocation,
        &BattleManagers::seeded(&fight),
        &TargetPool::from_fight(&fight),
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Event(event),
    )
    .unwrap();

    assert_eq!(buff_grant_targets(&ops, 119381141), [10]);
}

#[test]
fn unsupported_behavior_is_skipped_without_aborting_the_skill() {
    crate::test_support::init_config();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });
    catalog.insert_issue(
        100,
        RuleIssue {
            effect_id: 100,
            slot: 1,
            opcode: Some(999),
            type_name: Some("Missing".to_owned()),
            raw: "999".to_owned(),
            reason: RuleIssueReason::UnsupportedBehavior,
        },
    );
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let ops = emit_all_ops(
        SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into(),
        &BattleManagers::seeded(&fight),
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Active,
    )
    .unwrap();

    assert!(ops.is_empty());
}

#[test]
fn configured_after_damage_buff_targets_every_resolved_action_target() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(10_000),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(10_000),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([
        crate::engine::runtime::determinism::SkillTargetChoice {
            skill_id: 30810481,
            source_uid: 10,
            target_code: 201,
            targets: vec![-1, -2],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        },
    ]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30810481,
    }
    .into();
    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    invocation.target = crate::engine::skill::action::SkillTarget::Explicit(-1);
    let result = crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut determinism,
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert_eq!(managers.buff.max_id_or_type_layer(-1, 4150001), 2);
    assert_eq!(managers.buff.max_id_or_type_layer(-2, 4150001), 2);
    assert!(result.outcomes.iter().any(|outcome| matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::ActionCompleted(action)
        ) if action.target_uids == [-1, -2]
    )));
    assert!(result.outcomes.iter().any(|outcome| matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action)
        ) if action.phase == crate::engine::skill::action::SkillPhase::Immediate
            && action.target_uids == [-1, -2]
    )));
}

#[test]
fn literary_imagery_uses_its_hits_when_defeating_the_remaining_enemies() {
    crate::test_support::init_config();
    for (enemies, narrative, other) in [(1, 31140111, 31140112), (2, 31140112, 31140111)] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(100),
                    attr: Some(sonettobuf::HeroAttribute {
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: (1..=enemies)
                    .map(|position| FightEntityInfo {
                        uid: Some(-i64::from(position)),
                        position: Some(position),
                        team_type: Some(2),
                        current_hp: Some(1),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 31140121,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = crate::engine::skill::action::SkillTarget::Explicit(-1);
        crate::engine::runtime::drain::run(
            &mut managers,
            &TargetPool::from_fight(&fight),
            crate::engine::skill::effect::catalog::global(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();

        assert!((1..=enemies).all(|position| managers.hp.current(-i64::from(position)) == 0));
        assert_eq!(managers.buff.max_id_or_type_layer(10, narrative), 5);
        assert_eq!(managers.buff.max_id_or_type_layer(10, other), 0);
    }
}

#[test]
fn aggregate_buff_count_with_target_999_applies_to_the_action_targets() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(10_000),
        team_type: Some(if uid > 0 { 1 } else { 2 }),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11), entity(12), entity(13)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1),
                FightEntityInfo {
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(530000712),
                        from_uid: Some(-2),
                        count: Some(1),
                        ..Default::default()
                    }],
                    ..entity(-2)
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };

    let seeded = BattleManagers::seeded(&fight);
    let effect = crate::engine::skill::effect::catalog::global()
        .get(530000531)
        .unwrap();
    assert!(
        crate::engine::skill::rule::ownership::behavior_is_owned_by_buff_act(
            &effect.slots[0],
            -2,
            &seeded,
        ),
        "hp={} buff={:?} features={:?} slot={:?}",
        seeded.hp.current(-2),
        seeded.buff.snapshot(-2, 20),
        seeded.buff.active_features(&seeded.hp),
        effect.slots[0]
    );
    let ops = emit_all_ops(
        SkillRequest {
            source_uid: -2,
            skill_id: 530000531,
        }
        .into(),
        &seeded,
        &TargetPool::from_fight(&fight),
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Active,
    )
    .unwrap();
    let targets = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.buff_id == 530000412 =>
            {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect::<Vec<_>>();

    assert!(targets.is_empty());

    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -2,
        skill_id: 530000531,
    }
    .into();
    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    let result = crate::engine::runtime::drain::run(
        &mut managers,
        &TargetPool::from_fight(&fight),
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let present = [10, 11, 12, 13].map(|uid| (uid, managers.buff.has_buff_id(uid, 530000412)));
    assert!(
        present.iter().all(|(_, present)| *present),
        "present={present:?} events={:?}",
        result.events
    );
}

#[test]
fn after_hit_inherits_attack_targets_only_for_implicit_targeting() {
    crate::test_support::init_config();
    let mut fight = target_301_fight();
    fight.defender.as_mut().unwrap().entitys = [-1, -2, -3]
        .into_iter()
        .map(|uid| FightEntityInfo {
            uid: Some(uid),
            current_hp: Some(100),
            ..Default::default()
        })
        .collect();
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 30620121,
        target_uid: -2,
        target_uids: vec![-2, -1],
        attacked_target_uids: vec![-2, -1],
        phase: SkillPhase::AfterHit,
        skill_slot: 2,
        is_attack: true,
        rank: 1,
        skill_type: 2,
        effect_tag: 0,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 2,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [30620144, 823100141, 823100142, 1183003],
        [],
    );
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    for (skill_id, buff_id, condition, targets) in [
        (
            30620144,
            30620111,
            DefinitionKey::new(502210, "ActiveUseSkill"),
            &[-2, -1][..],
        ),
        (
            823100141,
            823100104,
            DefinitionKey::new(501210, "UseHurtSkill"),
            &[-2, -1][..],
        ),
        (
            823100142,
            823100101,
            DefinitionKey::new(210, "None"),
            &[-2, -1][..],
        ),
        (
            1183003,
            4071,
            DefinitionKey::new(501210, "UseHurtSkill"),
            &[-2][..],
        ),
    ] {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        invocation.condition_key = Some(condition);
        invocation.phase = Some(SkillPhase::AfterHit);
        let ops = emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(event.clone()),
        )
        .unwrap();

        assert_eq!(
            buff_grant_targets(&ops, buff_id),
            targets,
            "skill {skill_id}"
        );
    }

    let attack_target_catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [30390156], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30390156,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(210, "None"));
    invocation.phase = Some(SkillPhase::AfterHit);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_random_buffs([4150001, 300704]);
    let ops = emit_all_ops(
        invocation.clone(),
        &managers,
        &pool,
        &attack_target_catalog,
        &mut determinism,
        TargetContext::default(),
        &SkillOpTrigger::Event(event.clone()),
    )
    .unwrap();
    let granted: Vec<(i64, i32, Option<i32>)> = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) => {
                Some((grant.target_uid, grant.buff_id, grant.amount))
            }
            _ => None,
        })
        .collect();
    assert_eq!(granted, vec![(-2, 4150001, Some(5)), (-1, 300704, None)]);

    let non_attack_event = match event {
        BattleEvent::SkillAction(mut action) => {
            action.is_attack = false;
            action.target_uids = vec![10];
            action.attacked_target_uids.clear();
            BattleEvent::SkillAction(action)
        }
        other => other,
    };
    let mut non_attack_determinism = RoundDeterminism::default();
    non_attack_determinism.enqueue_random_buffs([4150001]);
    let non_attack_ops = emit_all_ops(
        invocation,
        &managers,
        &pool,
        &attack_target_catalog,
        &mut non_attack_determinism,
        TargetContext::default(),
        &SkillOpTrigger::Event(non_attack_event),
    )
    .unwrap();
    assert!(
        !non_attack_ops.iter().any(|op| matches!(
            op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(_)))
        )),
        "non-attack action must not grant AttackTargets (204) debuffs: {non_attack_ops:?}"
    );
}

#[test]
fn after_damage_reaction_requires_an_action_for_other_skills() {
    crate::test_support::init_config();
    let fight = target_301_fight();
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 119381141,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(208, "None"));
    invocation.phase = Some(SkillPhase::AfterDamage);
    invocation.mode = SkillExecutionMode::Active;
    let action = crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 30060151,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: SkillPhase::AfterDamage,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 0,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 1,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: SkillExecutionMode::Nested,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    };
    for (skill_id, mode, grants) in [
        (30060151, SkillExecutionMode::Nested, false),
        (30060151, SkillExecutionMode::Active, true),
        (119381141, SkillExecutionMode::Nested, true),
    ] {
        let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
            skill_id,
            mode,
            ..action.clone()
        });
        let ops = emit_all_ops(
            invocation.clone(),
            &BattleManagers::seeded(&fight),
            &TargetPool::from_fight(&fight),
            crate::engine::skill::effect::catalog::global(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(event),
        )
        .unwrap();
        assert_eq!(buff_grant_targets(&ops, 119381141).contains(&10), grants);
    }
}

#[test]
fn each_random_ally_slot_uses_its_own_seeded_choice_in_order() {
    crate::test_support::init_config();
    let ally = |uid, passive_skill| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(10_000),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                ally(10, vec![725400122]),
                ally(11, Vec::new()),
                ally(12, Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![ally(-1, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([12, 11, 12].map(|target| {
        crate::engine::runtime::determinism::SkillTargetChoice {
            skill_id: 725400122,
            source_uid: 10,
            target_code: 106,
            targets: vec![target],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        }
    }));
    crate::engine::runtime::drain::run_setup_stage(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut determinism,
        TargetContext::default(),
        crate::engine::skill::rule::SetupStage::RoundStart,
        -1,
    )
    .unwrap();

    for (buff_id, holder) in [(72540007, 12), (72540008, 11), (72540009, 12)] {
        assert!(managers.buff.has_buff_id(holder, buff_id), "{buff_id}");
    }
    assert!(
        determinism
            .take_skill_target_choice(725400122, 10, 106)
            .is_none()
    );
}

#[test]
fn each_random_enemy_slot_uses_its_own_seeded_choice_in_order() {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(10_000),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2), entity(-2, 2), entity(-3, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    let slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(1, "AddBuff"), vec![101], Vec::new()),
        TargetRequest {
            code: 206,
            raw: Vec::new(),
        },
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 990001,
        slots: vec![slot.clone(), slot],
    });
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([-3, -2].map(|target| {
        crate::engine::runtime::determinism::SkillTargetChoice {
            skill_id: 990001,
            source_uid: 10,
            target_code: 206,
            targets: vec![target],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        }
    }));

    let invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 990001,
    }
    .into();
    let ops = emit_all_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        &SkillOpTrigger::Active,
    )
    .unwrap();
    assert_eq!(buff_grant_targets(&ops, 101), vec![-3, -2]);
    assert!(
        determinism
            .take_skill_target_choice(990001, 10, 206)
            .is_none()
    );
}

#[test]
fn condition_61304_with_behavior_target_999_counts_stacks_per_ally() {
    crate::test_support::init_config();
    let ally = |uid, layers: i32| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        buffs: (layers > 0)
            .then(|| sonettobuf::BuffInfo {
                uid: Some(1000 + uid),
                buff_id: Some(13010014),
                from_uid: Some(-2),
                duration: Some(2),
                layer: Some(layers),
                ..Default::default()
            })
            .into_iter()
            .collect(),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![ally(10, 4), ally(11, 2), ally(12, 0)],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-2),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [1303010], []);
    let invocation: SkillInvocation = SkillRequest {
        source_uid: -2,
        skill_id: 1303010,
    }
    .into();
    let ops = emit_all_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &SkillOpTrigger::Event(BattleEvent::Kind(EventKind::RoundEndAfterSettlement)),
    )
    .unwrap();
    let grants = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(
                crate::engine::manager::buff::BuffCommand::Grant(grant),
            )) if grant.buff_id == 13030101 => Some((grant.target_uid, grant.occurrences)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(grants, vec![(10, 4), (11, 2)]);
}
