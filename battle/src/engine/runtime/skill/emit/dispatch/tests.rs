use super::*;
use crate::engine::skill::{
    behavior::classify::BehaviorSpec, condition::parse::parse_conditions, effect::ParsedBehavior,
    rule::route::ConditionRoute,
};

#[test]
fn phase_lookahead_propagates_a_conflicting_route() {
    let conditions = parse_conditions(crate::test_support::game_data(), "208&210");
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(1, "AddBuff"), vec![1, 1], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.compiled_route = ConditionRoute::compile(&conditions, Default::default());

    assert!(matches!(
        slot_runs_in_phase(&slot, SkillPhase::Immediate, 123),
        Err(SkillOpError::UncompiledRoute { skill_id: 123, .. })
    ));
}

#[test]
fn target_204_uses_action_targets() {
    let mut direct = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(1, "AddBuff"),
            vec![1, 52711901],
            Vec::new(),
        ),
        TargetRequest {
            code: 204,
            raw: Vec::new(),
        },
    );
    assert!(uses_action_targets(&direct, false));

    direct.target = TargetRequest {
        code: SOURCE_TARGET_CODE,
        raw: Vec::new(),
    };
    assert!(!uses_action_targets(&direct, false));

    let mut from_condition = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(1, "AddBuff"),
            vec![1, 52711901],
            Vec::new(),
        ),
        TargetRequest {
            code: SOURCE_TARGET_CODE,
            raw: Vec::new(),
        },
    );
    from_condition.target_from_condition = true;
    from_condition.condition_target = TargetRequest {
        code: 204,
        raw: Vec::new(),
    };
    assert!(uses_action_targets(&from_condition, false));
}

#[test]
fn mass_attack_target_204_emits_buff_grants_for_all_attacked_targets() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        version: Some(7),
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![
                sonettobuf::FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(11),
                    position: Some(2),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-2),
                position: Some(1),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(crate::test_support::game_data(), [104331211], []);
    let mut invocation: SkillInvocation = crate::engine::skill::action::SkillRequest {
        source_uid: -2,
        skill_id: 104331211,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(10);
    invocation.phase = Some(SkillPhase::AfterDamage);
    let mut execution = SkillExecution::new(crate::engine::skill::target::TargetContext {
        runtime_target_uid: 10,
        ..Default::default()
    });
    execution.configured_targets = Some(vec![10, 11]);
    execution.record_attacks([10, 11]);

    let emission = emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .expect("emit 104331211 AfterDamage");

    let grant_targets: Vec<i64> = emission
        .ops
        .iter()
        .filter_map(|op| match &op.op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.buff_id == 52711901 =>
            {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect();
    assert_eq!(grant_targets, vec![10, 11]);
}

#[test]
fn active_attack_after_damage_action_target_slot_skips_dead_targets() {
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-5),
                    team_type: Some(2),
                    current_hp: Some(0),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    team_type: Some(2),
                    current_hp: Some(5_000),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(crate::test_support::game_data(), [370001002], []);
    let mut invocation: SkillInvocation = crate::engine::skill::action::SkillRequest {
        source_uid: -1,
        skill_id: 370001002,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-5);
    invocation.phase = Some(SkillPhase::AfterDamage);
    let mut execution = SkillExecution::new(crate::engine::skill::target::TargetContext {
        runtime_target_uid: -5,
        ..Default::default()
    });
    execution.configured_targets = Some(vec![-5, -4]);
    execution.record_attacks([-5, -4]);

    let emission = emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &SkillOpTrigger::Active,
    )
    .expect("emit 370001002 AfterDamage");

    let grant_targets: Vec<i64> = emission
        .ops
        .iter()
        .filter_map(|op| match &op.op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.buff_id == 304 =>
            {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect();
    assert_eq!(grant_targets, vec![-4]);
}

#[test]
fn reactive_after_damage_attack_skill_slot_skips_dead_targets() {
    use crate::engine::{event::payload::BattleEvent, skill::action::SkillActionEvent};
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![370002160],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-5),
                    team_type: Some(2),
                    current_hp: Some(0),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    team_type: Some(2),
                    current_hp: Some(5_000),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        crate::test_support::game_data(),
        [370001002, 370002160],
        [],
    );
    let event = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: -1,
        card_index: 1,
        skill_id: 370001002,
        target_uid: -5,
        target_uids: vec![-5, -4],
        attacked_target_uids: vec![-5, -4],
        phase: SkillPhase::AfterDamage,
        skill_slot: 1,
        is_attack: true,
        rank: 3,
        skill_type: 1,
        effect_tag: 2,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 4506,
        kill_count: 1,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Box::default(),
    });
    let mut invocation: SkillInvocation = crate::engine::skill::action::SkillRequest {
        source_uid: -1,
        skill_id: 370002160,
    }
    .into();
    invocation.mode = SkillExecutionMode::Nested;
    invocation.target = SkillTarget::LogicRule(0);
    invocation.phase = Some(SkillPhase::AfterDamage);
    invocation.condition_key = Some(crate::engine::skill::rule::DefinitionKey::new(
        662208,
        "ActiveUseSkillId",
    ));
    let mut execution = SkillExecution::new(crate::engine::skill::target::TargetContext::default());

    let emission = emit_ops(
        invocation,
        &managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        &mut execution,
        &SkillOpTrigger::Event(event),
    )
    .expect("emit 370002160 reactive AfterDamage");

    let grant_targets: Vec<i64> = emission
        .ops
        .iter()
        .filter_map(|op| match &op.op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.buff_id == 304 =>
            {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect();
    assert_eq!(grant_targets, vec![-4]);
}

#[test]
fn target_from_condition_204_uses_active_skill_hit_targets() {
    use crate::engine::{
        event::payload::BattleEvent,
        skill::action::{SkillActionEvent, SkillRequest},
    };
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3056),
                team_type: Some(1),
                current_hp: Some(10_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(901),
                        buff_id: Some(30560101),
                        duration: Some(2),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        crate::test_support::game_data(),
        [305601411, 30560143, 30560161],
        [],
    );
    let emit_30560143 = |event: BattleEvent| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 30560143,
        }
        .into();
        invocation.mode = SkillExecutionMode::Nested;
        invocation.target = SkillTarget::LogicRule(0);
        invocation.phase = Some(SkillPhase::AfterDamage);
        invocation.condition_key = Some(crate::engine::skill::rule::DefinitionKey::new(
            78208,
            "NoBuffGroup",
        ));
        let mut execution =
            SkillExecution::new(crate::engine::skill::target::TargetContext::default());
        emit_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            &mut execution,
            &SkillOpTrigger::Event(event),
        )
        .expect("emit 30560143")
        .ops
        .into_iter()
        .filter_map(|op| match op.op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.buff_id == 30560101 =>
            {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect::<Vec<_>>()
    };

    // Non-attack skill 305601411 has no attacked targets -> must not inflict Poison on self.
    let non_attack = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 305601411,
        target_uid: 10,
        target_uids: vec![-1, -2],
        attacked_target_uids: Vec::new(),
        phase: SkillPhase::AfterDamage,
        skill_slot: 0,
        is_attack: false,
        rank: 1,
        skill_type: 2,
        effect_tag: 3,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 0,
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
        buff_additions: Box::default(),
    });
    assert!(emit_30560143(non_attack).is_empty());

    // Attack skill hitting [-1, -2] (where -2 already has Poison) inflicts Poison only on -1.
    let attack = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 1,
        skill_id: 30560161,
        target_uid: -1,
        target_uids: vec![-1, -2],
        attacked_target_uids: vec![-1, -2],
        phase: SkillPhase::AfterDamage,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 2,
        effect_tag: 1,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 1000,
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
        buff_additions: Box::default(),
    });
    assert_eq!(emit_30560143(attack), vec![-1]);

    // Pre-damage Immediate phase (attacked_target_uids still empty) still resolves runtime target.
    let immediate_fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(10_000),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(902),
                    buff_id: Some(3120001),
                    duration: Some(2),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let immediate_managers = BattleManagers::seeded(&immediate_fight);
    let immediate_pool = TargetPool::from_fight(&immediate_fight);
    let immediate_catalog =
        SkillEffectCatalog::from_roots(crate::test_support::game_data(), [6190225], []);
    let immediate_event = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 1,
        skill_id: 30560161,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: Vec::new(),
        phase: SkillPhase::Immediate,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 1,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 0,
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
        buff_additions: Box::default(),
    });
    let mut immediate_invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 6190225,
    }
    .into();
    immediate_invocation.mode = SkillExecutionMode::Nested;
    immediate_invocation.target = SkillTarget::LogicRule(0);
    immediate_invocation.phase = Some(SkillPhase::Immediate);
    immediate_invocation.condition_key = Some(crate::engine::skill::rule::DefinitionKey::new(
        19203,
        "HasBuffId",
    ));
    let mut immediate_execution =
        SkillExecution::new(crate::engine::skill::target::TargetContext::default());
    let immediate_grants: Vec<i64> = emit_ops(
        immediate_invocation,
        &immediate_managers,
        &immediate_pool,
        &immediate_catalog,
        &mut RoundDeterminism::default(),
        &mut immediate_execution,
        &SkillOpTrigger::Event(immediate_event),
    )
    .expect("emit 6190225")
    .ops
    .into_iter()
    .filter_map(|op| match op.op {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
            if grant.buff_id == 90222 =>
        {
            Some(grant.target_uid)
        }
        _ => None,
    })
    .collect();
    assert_eq!(immediate_grants, vec![-1]);
}

#[test]
fn after_hit_514210_and_513210_branch_7253203_on_team_true_form_marker() {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_roots(crate::test_support::game_data(), [7253203], []);
    let run_branch = |true_bag_alive: bool| {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(-3),
                        team_type: Some(2),
                        current_hp: Some(10_000),
                        attr: Some(sonettobuf::HeroAttribute {
                            hp: Some(20_000),
                            ..Default::default()
                        }),
                        buffs: vec![BuffInfo {
                            uid: Some(1001),
                            buff_id: Some(7253204),
                            duration: Some(1),
                            from_uid: Some(-3),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-5),
                        team_type: Some(2),
                        current_hp: Some(if true_bag_alive { 10_000 } else { 0 }),
                        attr: Some(sonettobuf::HeroAttribute {
                            hp: Some(20_000),
                            ..Default::default()
                        }),
                        buffs: vec![BuffInfo {
                            uid: Some(1002),
                            buff_id: Some(7253202),
                            duration: Some(-1),
                            layer: Some(1),
                            from_uid: Some(-5),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut invocation: SkillInvocation = crate::engine::skill::action::SkillRequest {
            source_uid: -3,
            skill_id: 7253203,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.phase = Some(SkillPhase::AfterHit);
        let mut execution =
            SkillExecution::new(crate::engine::skill::target::TargetContext::default());
        emit_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            &mut execution,
            &SkillOpTrigger::Active,
        )
        .expect("emit 7253203 AfterHit")
        .ops
    };

    let has_heal = |ops: &[SkillEmissionOp]| {
        ops.iter().any(|op| match &op.op {
            RuleOp::Command(BattleCommand::Hp(crate::engine::manager::hp::HpCommand::Heal(_))) => {
                true
            }
            RuleOp::Command(BattleCommand::HpBatch(batch)) => batch
                .iter()
                .any(|cmd| matches!(cmd, crate::engine::manager::hp::HpCommand::Heal(_))),
            _ => false,
        })
    };

    // True Garbage Bag alive -> 513210 fires Heal + DisperseForce2; 514210 does not fire.
    let alive_ops = run_branch(true);
    assert!(has_heal(&alive_ops));
    assert!(!alive_ops.iter().any(|op| matches!(
        &op.op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) if grant.buff_id == 27391
    )));

    // True Garbage Bag dead -> 514210 fires AddBuff(27391) + Kill; 513210 does not fire.
    let dead_ops = run_branch(false);
    assert!(dead_ops.iter().any(|op| matches!(
        &op.op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) if grant.buff_id == 27391
    )));
    assert!(!has_heal(&dead_ops));
}

#[test]
fn condition_502201_triggers_jessica_pre_cast_petrify_when_ready() {
    use crate::engine::{event::payload::BattleEvent, skill::action::SkillActionEvent};
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let catalog =
        SkillEffectCatalog::from_roots(crate::test_support::game_data(), [30560151, 30560161], []);
    let run_case = |has_ready_marker: bool, is_attack: bool| {
        let mut buffs = Vec::new();
        if has_ready_marker {
            buffs.push(BuffInfo {
                uid: Some(901),
                buff_id: Some(30560121),
                duration: Some(1),
                layer: Some(1),
                from_uid: Some(10),
                ..Default::default()
            });
        }
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3056),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let event = BattleEvent::SkillAction(SkillActionEvent {
            attack_afflatus: Default::default(),
            trigger: Default::default(),
            source_uid: 10,
            card_index: 1,
            skill_id: 30560161,
            target_uid: -1,
            target_uids: vec![-1],
            attacked_target_uids: Vec::new(),
            phase: SkillPhase::Immediate,
            skill_slot: 1,
            is_attack,
            rank: 1,
            skill_type: 1,
            effect_tag: if is_attack { 1 } else { 3 },
            assassinate: false,
            ignore_riposte: false,
            damage_amount: 0,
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
            buff_additions: Box::default(),
        });
        let mut invocation: SkillInvocation = crate::engine::skill::action::SkillRequest {
            source_uid: 10,
            skill_id: 30560151,
        }
        .into();
        invocation.mode = SkillExecutionMode::Nested;
        invocation.phase = Some(SkillPhase::Immediate);
        invocation.condition_key = Some(crate::engine::skill::rule::DefinitionKey::new(
            502201,
            "ActiveUseSkill",
        ));
        let mut execution =
            SkillExecution::new(crate::engine::skill::target::TargetContext::default());
        emit_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            &mut execution,
            &SkillOpTrigger::Event(event),
        )
        .expect("emit 30560151 Immediate")
        .ops
        .into_iter()
        .filter_map(|op| match op.op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.buff_id == 4020 =>
            {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect::<Vec<_>>()
    };

    assert_eq!(run_case(true, true), vec![-1]);
    assert!(run_case(false, true).is_empty());
    assert!(run_case(true, false).is_empty());
}
