use super::*;

#[test]
fn direct_use_skill_publishes_an_action_but_no_act_does_not() {
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext {
        active_card_index: 1,
        ..Default::default()
    };
    let mut emit = |behavior: &ParsedBehavior| {
        crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 99,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            behavior,
        )
        .unwrap()
    };

    let direct = emit(&ParsedBehavior::new(50008, "DirectUseSkill", vec![20]));
    let no_act = emit(&ParsedBehavior::new(50012, "DirectUseSkillNoAct", vec![20]));
    let no_act2 = emit(&ParsedBehavior::new(
        50038,
        "DirectUseSkillNoAct2",
        vec![22],
    ));
    let card = emit(&ParsedBehavior::new(
        50039,
        "DirectUseSkillCard",
        vec![21, 0],
    ));

    assert!(matches!(
        direct.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.mode
                == crate::engine::skill::action::SkillExecutionMode::Active
                && invocation.start
                    == crate::engine::skill::action::SkillStart::AfterCurrentAction
                && invocation.frame_target == Some(-1)
    ));
    assert!(matches!(
        no_act.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.mode
                == crate::engine::skill::action::SkillExecutionMode::NoAct
    ));
    assert!(matches!(
        no_act2.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 22
                && invocation.plan.source_uid == 10
                && invocation.target
                    == crate::engine::skill::action::SkillTarget::Explicit(-1)
                && invocation.mode
                    == crate::engine::skill::action::SkillExecutionMode::Nested
    ));
    assert!(matches!(
        card.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 21
                && invocation.target
                    == crate::engine::skill::action::SkillTarget::Configured
                && invocation.mode
                    == crate::engine::skill::action::SkillExecutionMode::Active
                && invocation.card_index == 1
    ));
}

#[test]
fn direct_use_skill_not_extra_keeps_the_nested_cast_out_of_extra_reactions() {
    let behavior = ParsedBehavior::new(60223, "DirectUseSkillNotExtra", vec![31473162]);
    assert!(crate::engine::skill::behavior::is_supported(&behavior));
    let definition = crate::engine::skill::behavior::registry::find(&behavior).unwrap();
    assert!(definition.destination);
    assert_eq!(definition.output_owner, OutputOwner::Parent);
    assert_eq!(
        definition.after_hit_consequence,
        Some(crate::engine::skill::condition::registry::ConsequencePolicy::AfterHitCast)
    );
    assert!(crate::engine::skill::behavior::is_supported(
        &ParsedBehavior::new(60223, "DirectUseSkillNotExtra", vec![30841512, 0])
    ));
    assert!(!crate::engine::skill::behavior::is_supported(
        &ParsedBehavior::new(50038, "DirectUseSkillNoAct2", vec![30841512, 0])
    ));
    assert!(!crate::engine::skill::behavior::is_supported(
        &ParsedBehavior::new(60223, "DirectUseSkillNotExtra", vec![31473162, 1])
    ));
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -5,
            active_skill_id: 31473161,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.source_uid == 10
                && invocation.plan.skill_id == 31473162
                && invocation.target
                    == crate::engine::skill::action::SkillTarget::Explicit(-5)
                && invocation.frame_target == Some(-5)
                && invocation.mode
                    == crate::engine::skill::action::SkillExecutionMode::Direct
                && invocation.target_observed_extra_action == Some(false)
    ));
}

#[test]
fn crystal_reuse_scales_the_configured_chance_by_selected_crystals() {
    crate::test_support::init_config();
    let behavior = ParsedBehavior::new(60242, "CrystalReuse", vec![334, 31340152, 1]);
    let mut managers = crate::engine::manager::BattleManagers::default();
    assert!(managers.emanation.select(10, 300));
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_permille_rolls([999]);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31340151,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 31340152
                && invocation.target
                    == crate::engine::skill::action::SkillTarget::Configured
                && invocation.extra_skill_kind == Some(ExtraSkillKind::FollowUp)
                && invocation.start
                    == crate::engine::skill::action::SkillStart::AfterCurrentAction
                && invocation.mode
                    == crate::engine::skill::action::SkillExecutionMode::Active
    ));
}

#[test]
fn crystal_reuse_forwards_active_skill_primary_target() {
    crate::test_support::init_config();
    let behavior = ParsedBehavior::new(60242, "CrystalReuse", vec![334, 31340152, 10]);
    let mut managers = crate::engine::manager::BattleManagers::default();
    assert!(managers.emanation.select(10, 300));
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_permille_rolls([999]);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext {
        active_skill_primary_target: Some(-3),
        ..Default::default()
    };

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 313401534,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 31340152
                && invocation.target
                    == crate::engine::skill::action::SkillTarget::Explicit(-3)
    ));
}

#[test]
fn crystal_reuse_observed_failure_overrides_guaranteed_chance() {
    let behavior = ParsedBehavior::new(60242, "CrystalReuse", vec![1000, 31340152, 1]);
    let mut managers = crate::engine::manager::BattleManagers::default();
    assert!(managers.emanation.select(10, 100));
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    determinism.replace_crystal_reuse_choices([
        crate::engine::runtime::determinism::CrystalReuseChoice {
            source_uid: 10,
            skill_id: 31340151,
            result_skill_id: 31340152,
            success: false,
        },
    ]);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31340151,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(ops.is_empty());
}

#[test]
fn crystal_reuse_requires_the_configured_crystal_type() {
    let behavior = ParsedBehavior::new(60242, "CrystalReuse", vec![1000, 31340152, 1]);
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_random_skills([31340152]);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31340151,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(ops.is_empty());
    assert_eq!(determinism.take_random_skill(&[31340152]), Some(31340152));
}

#[test]
fn repeat_previous_skill_uses_the_event_actor_skill_and_target() {
    let behavior = ParsedBehavior::new(60014, "DirectUseSkillPrev", vec![]);
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext {
        active_skill_source_uid: 20,
        active_skill_id: 370001002,
        runtime_target_uid: -3,
        ..Default::default()
    };

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -3,
            active_skill_id: 370002100,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.source_uid == 20
                && invocation.plan.skill_id == 370001002
                && invocation.target
                    == crate::engine::skill::action::SkillTarget::Explicit(-3)
                && invocation.start
                    == crate::engine::skill::action::SkillStart::AfterCurrentAction
                && invocation.mode
                    == crate::engine::skill::action::SkillExecutionMode::Direct
    ));
}

#[test]
fn direct_use_skill_no_act_uses_its_configured_target() {
    let behavior = ParsedBehavior::new(50012, "DirectUseSkillNoAct", vec![434725, 1]);
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext {
        runtime_target_uid: 10,
        ..Default::default()
    };

    let ops = crate::engine::skill::behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 20,
            active_skill_id: 99,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 434725
                && invocation.mode == crate::engine::skill::action::SkillExecutionMode::NoAct
                && invocation.extra_skill_kind.is_none()
                && invocation.target
                    == crate::engine::skill::action::SkillTarget::Explicit(20)
    ));
}

#[test]
fn direct_use_skill_no_act_accepts_only_observed_arities() {
    assert!(supports_direct_no_action_skill(&ParsedBehavior::new(
        50012,
        "DirectUseSkillNoAct",
        vec![23390241],
    )));
    assert!(supports_direct_no_action_skill(&ParsedBehavior::new(
        50012,
        "DirectUseSkillNoAct",
        vec![23390241, 1],
    )));
    assert!(!supports_direct_no_action_skill(&ParsedBehavior::new(
        50012,
        "DirectUseSkillNoAct",
        vec![23390241, 1, 0],
    )));
}

#[test]
fn consume_power_skill_repeats_cost_and_extra_action_for_each_affordable_use() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(4),
                    max: Some(5),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::new(60188, "ConsumePowerUseSkill", vec![2, 31170121]);

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 99,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Eureka(EurekaCommand::Change(
                EurekaChange { delta: -2, .. }
            ))),
            RuleOp::Skill(first),
            RuleOp::Command(BattleCommand::Eureka(EurekaCommand::Change(
                EurekaChange { delta: -2, .. }
            ))),
            RuleOp::Skill(second),
        ] if [first, second].into_iter().all(|invocation|
            invocation.plan.skill_id == 31170121
            && invocation.extra_skill_kind == Some(ExtraSkillKind::ExtraAction)
            && invocation.mode
                == crate::engine::skill::action::SkillExecutionMode::NestedExtra
        )
    ));
}

#[test]
fn consume_power_direct_skill_spends_once_without_extra_action_or_team_energy() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(3),
                    max: Some(5),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::new(50036, "ConsumePowerDirectUseSkill", vec![3, 530000731]);

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 530000742,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Eureka(EurekaCommand::Change(EurekaChange {
                delta: -3,
                ..
            }))),
            RuleOp::Skill(invocation),
        ] if invocation.plan.skill_id == 530000731
            && invocation.target
                == crate::engine::skill::action::SkillTarget::Explicit(-1)
            && invocation.extra_skill_kind.is_none()
            && invocation.mode
                == crate::engine::skill::action::SkillExecutionMode::Nested
    ));
}

#[test]
fn per_consume_ex_point_direct_use_skill_casts_before_spending_common_moxie() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1),
                ex_point: Some(5),
                ex_point_type: Some(
                    crate::engine::manager::ex_point::ExPointKind::Common.as_wire(),
                ),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    managers
        .execute_buff(BuffCommand::Grant(
            crate::engine::manager::buff::BuffGrant {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::BuffAct,
                    key: crate::engine::skill::rule::DefinitionKey::new(
                        509,
                        "ImmunityExpointChange",
                    ),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 5081,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::new(
        60262,
        "PerConsumeExPointDirectUseSkill",
        vec![5, 31100521, 0, 31100201, 1],
    );

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 31100511,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Skill(invocation),
            RuleOp::DebitUltimate {
                action,
                cost: ExPointCommand::Spend(ExPointChange {
                    source_uid: 10,
                    target_uid: 10,
                    delta: -5,
                    config_effect,
                    effect_type,
                    ..
                }),
            }
        ] if *action == invocation.plan && invocation.plan.source_uid == 10
            && invocation.plan.skill_id == 31100521
            && invocation.target
                == crate::engine::skill::action::SkillTarget::Explicit(-1)
            && invocation.extra_skill_kind.is_none()
            && invocation.mode == crate::engine::skill::action::SkillExecutionMode::Nested
            && *config_effect == 0
            && *effect_type == sonettobuf::effect_type_enum::EffectType::Expointchange as i32
    ));

    let RuleOp::DebitUltimate { action, cost } = &ops[1] else {
        panic!("second operation must spend Moxie");
    };
    managers
        .pay_skill_moxie(action.source_uid, action.skill_id, *cost)
        .unwrap();
    assert_eq!(managers.ex_point.get(10), 0);
    assert_eq!(managers.ex_point.round_ultimate_spend(1), 5);
}

#[test]
fn per_consume_ex_point_direct_use_skill_skips_with_insufficient_moxie() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                ex_point: Some(4),
                ex_point_type: Some(
                    crate::engine::manager::ex_point::ExPointKind::Common.as_wire(),
                ),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::new(
        60262,
        "PerConsumeExPointDirectUseSkill",
        vec![5, 31100521, 0, 31100201, 1],
    );

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 31100511,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(ops.is_empty());
}

#[test]
fn allied_follow_up_reselects_a_defeated_enemy_for_its_own_cast() {
    use crate::engine::{
        event::payload::BattleEvent,
        manager::BattleManagers,
        skill::{
            action::{ActionEvent, SkillModifiers, SkillTarget},
            effect::{SkillEffectCatalog, SkillEffectSlot},
            target::{
                TargetContext,
                request::{ACTION_TARGET_CODE, SELECTED_TARGET_CODE, TargetRequest},
            },
        },
    };

    let entity = |uid, current, max| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(current),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(max),
            ..Default::default()
        }),
        ..Default::default()
    };
    let skill_id = 20;
    let slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![skill_id]),
        TargetRequest {
            code: ACTION_TARGET_CODE,
            raw: Vec::new(),
        },
    );
    let event = BattleEvent::AllyAction(ActionEvent {
        source_uid: 11,
        target_uid: -3,
        is_attack: true,
        ..Default::default()
    });

    for (version, (current, max), backup_hp, child_logic, expected) in [
        (7, (100, 100), 100, SELECTED_TARGET_CODE, -3),
        (7, (0, 100), 100, SELECTED_TARGET_CODE, -4),
        (7, (0, 0), 100, SELECTED_TARGET_CODE, -3),
        (7, (0, 100), 0, SELECTED_TARGET_CODE, -3),
        (7, (0, 100), 100, 222, -3),
        (6, (0, 100), 100, SELECTED_TARGET_CODE, -3),
    ] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![entity(10, 100, 100), entity(11, 100, 100)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-3, current, max), entity(-4, backup_hp, 100)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert_logic_target(skill_id, child_logic);
        catalog.insert_damage_rate(skill_id, 1000);
        let ops = Handler::emit_runtime_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -3,
                active_skill_id: 100,
                transfer_count: 1,
                event: Some(&event),
                managers: &managers,
                pool: &pool,
                determinism: &mut RoundDeterminism::default(),
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &slot,
            &catalog,
        )
        .unwrap();
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Skill(child)]
                if child.target == SkillTarget::Explicit(expected)
                    && child.frame_target == Some(expected)
        ));
    }
}

#[test]
fn direct_use_skill_owns_its_random_ally_target_code() {
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1), entity(-2), entity(-3)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let behavior = ParsedBehavior::new(50008, "DirectUseSkill", vec![10]);

    assert_eq!(
        resolve_targets(
            20,
            -1,
            201,
            &pool,
            &mut RoundDeterminism::default(),
            &behavior,
        ),
        Some(vec![-3])
    );

    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([
        crate::engine::runtime::determinism::SkillTargetChoice {
            skill_id: 20,
            source_uid: -1,
            target_code: 201,
            targets: vec![-2],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        },
    ]);
    assert_eq!(
        resolve_targets(20, -1, 201, &pool, &mut determinism, &behavior),
        Some(vec![-2])
    );
}

#[test]
fn direct_use_skill_does_not_use_a_captured_nested_target() {
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1), entity(-2), entity(-3)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let behavior = ParsedBehavior::new(50008, "DirectUseSkill", vec![10]);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([
        crate::engine::runtime::determinism::SkillTargetChoice {
            skill_id: 20,
            source_uid: 10,
            target_code: 206,
            targets: vec![-2],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        },
    ]);

    assert_eq!(
        resolve_targets(20, 10, 206, &pool, &mut determinism, &behavior),
        None
    );
    assert_eq!(
        resolve_targets(20, 10, 206, &pool, &mut determinism, &behavior),
        None
    );
}

#[test]
fn direct_use_skill_two_defers_extra_kind_to_invoked_skill() {
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::new(60053, "DirectUseSkill2", vec![30860143, 0, 0, 5]);

    assert!(supports_direct_use_skill_two(&behavior));

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 30860176,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 30860143
                && invocation.target
                    == crate::engine::skill::action::SkillTarget::Explicit(-1)
                && invocation.extra_skill_kind.is_none()
    ));
}

#[test]
fn direct_use_skill_two_rejects_unproven_modes() {
    assert!(!supports_direct_use_skill_two(&ParsedBehavior::new(
        60053,
        "DirectUseSkill2",
        vec![102011481, 0, 1, 5],
    )));
}

#[test]
fn direct_use_skill_defaults_extra_kind_to_extra_action_without_overwriting_catalog_kind() {
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_extra_kind(304101336, 0);
    catalog.insert_extra_kind(304101337, ExtraSkillKind::Riposte.id());

    let plain_slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![304101336, 0]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let plain_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 304101435,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &plain_slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        plain_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 304101336
                && invocation.extra_skill_kind == Some(ExtraSkillKind::ExtraAction)
    ));

    let riposte_slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![304101337, 0]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let riposte_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 304101435,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &riposte_slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        riposte_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 304101337
                && invocation.extra_skill_kind == Some(ExtraSkillKind::Riposte)
    ));
}

#[test]
fn direct_use_skill_defaults_to_riposte_when_triggered_by_target_attacked() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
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
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_extra_kind(9001, 0);
    catalog.insert_extra_kind(9002, ExtraSkillKind::ExtraAction.id());

    let attacked_event = BattleEvent::Hit(crate::engine::event::payload::HitEvent {
        origin: crate::engine::skill::rule::CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Behavior,
            key: crate::engine::skill::rule::DefinitionKey::new(0, "Hit"),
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
        typed_attack: Some(crate::engine::damage::DamageKind::Reality),
        share_count: 0,
        received_share_count: 0,
        action_receipts: Vec::new(),
        defeat: None,
        assassinate: false,
        ignore_riposte: false,
    });
    let round_end_event =
        BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundEndFinalSettlement);

    let plain_slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![9001]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let attacked_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid: -1,
            active_skill_id: 9000,
            transfer_count: 1,
            event: Some(&attacked_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &plain_slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        attacked_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 9001
                && invocation.extra_skill_kind == Some(ExtraSkillKind::Riposte)
                && invocation.start == crate::engine::skill::action::SkillStart::Immediate
    ));

    let round_end_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid: 10,
            active_skill_id: 9000,
            transfer_count: 1,
            event: Some(&round_end_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &plain_slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        round_end_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 9001
                && invocation.extra_skill_kind == Some(ExtraSkillKind::ExtraAction)
                && invocation.start == crate::engine::skill::action::SkillStart::AfterCurrentAction
    ));

    let explicit_slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![9002]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let explicit_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid: -1,
            active_skill_id: 9000,
            transfer_count: 1,
            event: Some(&attacked_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &explicit_slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        explicit_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 9002
                && invocation.extra_skill_kind == Some(ExtraSkillKind::ExtraAction)
                && invocation.start == crate::engine::skill::action::SkillStart::Immediate
    ));

    // Attacker's own hit follow-up (source_uid != hit.target_uid) stays ExtraAction and deferred.
    let attacker_followup_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 9000,
            transfer_count: 1,
            event: Some(&attacked_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &plain_slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        attacker_followup_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 9001
                && invocation.extra_skill_kind == Some(ExtraSkillKind::ExtraAction)
                && invocation.start == crate::engine::skill::action::SkillStart::AfterCurrentAction
    ));
}

#[test]
fn direct_use_skill_runs_immediately_on_self_transform() {
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let transform_event = crate::engine::event::payload::BattleEvent::EntityTransformed {
        target_uid: -2,
        entry: crate::engine::event::payload::TransformEntry::Sibling,
    };
    let slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![119401157, 1]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let self_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -2,
            source_team: 2,
            target_uid: 10,
            active_skill_id: 119401150,
            transfer_count: 1,
            event: Some(&transform_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        self_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 119401157
                && invocation.start == crate::engine::skill::action::SkillStart::Immediate
    ));

    let other_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -3,
            source_team: 2,
            target_uid: 10,
            active_skill_id: 119401150,
            transfer_count: 1,
            event: Some(&transform_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        other_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 119401157
                && invocation.start == crate::engine::skill::action::SkillStart::AfterCurrentAction
    ));
}

#[test]
fn direct_use_skill_runs_immediately_on_self_hp_lost() {
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let hp_lost_event = crate::engine::event::payload::BattleEvent::HpLost {
        origin: crate::engine::skill::rule::CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Skill,
            key: crate::engine::skill::rule::DefinitionKey::new(312451011, "SkillDamage"),
        },
        source_uid: 10,
        skill_id: 312451011,
        target_uid: -1,
        amount: 18_152,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        buff_uid: None,
    };
    let slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![119381172, 1]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let self_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid: -1,
            active_skill_id: 119381171,
            transfer_count: 1,
            event: Some(&hp_lost_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        self_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 119381172
                && invocation.start == crate::engine::skill::action::SkillStart::Immediate
    ));

    let other_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -2,
            source_team: 2,
            target_uid: -2,
            active_skill_id: 119381171,
            transfer_count: 1,
            event: Some(&hp_lost_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        other_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 119381172
                && invocation.start == crate::engine::skill::action::SkillStart::AfterCurrentAction
    ));
}

#[test]
fn direct_use_skill_runs_immediately_on_self_entity_died() {
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = TargetPool::default();
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let died_event = crate::engine::event::payload::BattleEvent::EntityDied(
        crate::engine::event::payload::EntityDiedEvent {
            source_uid: 10,
            target_uid: -1,
        },
    );
    let slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![116385670, 1]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let self_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid: -1,
            active_skill_id: 116385667,
            transfer_count: 1,
            event: Some(&died_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        self_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 116385670
                && invocation.start == crate::engine::skill::action::SkillStart::Immediate
    ));

    let other_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -2,
            source_team: 2,
            target_uid: -2,
            active_skill_id: 116385667,
            transfer_count: 1,
            event: Some(&died_event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        other_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 116385670
                && invocation.start == crate::engine::skill::action::SkillStart::AfterCurrentAction
    ));
}

#[test]
fn direct_use_skill_spends_available_moxie_for_non_exempt_big_skill_only() {
    use crate::engine::{
        manager::{
            BattleManagers,
            ex_point::{ExPointChange, ExPointCommand},
        },
        skill::{
            action::{ActionPayment, SkillModifiers},
            target::TargetContext,
        },
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                ex_point: Some(2),
                ex_point_max: Some(5),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [104332132, 725400114], []);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    // 104332132: isBigSkill=1, bigSkillPoint=5, needExPoint=0 -> spends available 2 Moxie.
    let paid_slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![104332132]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let paid_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid: 10,
            active_skill_id: 104332141,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &paid_slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        paid_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 104332132
                && matches!(
                    &invocation.action_payment,
                    Some(ActionPayment::ExPoint {
                        cost: ExPointCommand::Spend(ExPointChange {
                            origin,
                            source_uid: -1,
                            target_uid: -1,
                            delta: -2,
                            config_effect: 0,
                            effect_type,
                        }),
                        composition,
                    }) if composition.is_empty()
                        && origin.key == crate::engine::skill::behavior::registry::DIRECT_USE_SKILL_KEY
                        && *effect_type == sonettobuf::effect_type_enum::EffectType::Expointchange as i32
                )
    ));

    // 725400114: isBigSkill=1, bigSkillPoint=5, needExPoint=1 -> Moxie-exempt, no payment.
    let exempt_slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![725400114]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let exempt_ops = Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid: 10,
            active_skill_id: 725400121,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &exempt_slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        exempt_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 725400114 && invocation.action_payment.is_none()
    ));

    // Shared direct::cast (used by 60156 DirectUseSkillByBuff) must not attach 50008 payment.
    let shared_op = super::super::direct::cast(
        &BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid: 10,
            active_skill_id: 104332141,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        Some(&catalog),
        104332132,
        10,
    );
    assert!(matches!(
        shared_op,
        RuleOp::Skill(invocation)
            if invocation.plan.skill_id == 104332132 && invocation.action_payment.is_none()
    ));
}

#[test]
fn direct_use_skill_no_act_spends_available_moxie_for_non_exempt_big_skill_only() {
    use crate::engine::{
        manager::{
            BattleManagers,
            ex_point::{ExPointChange, ExPointCommand},
        },
        skill::{
            action::{ActionPayment, SkillExecutionMode, SkillModifiers},
            target::TargetContext,
        },
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-3),
                team_type: Some(2),
                current_hp: Some(1000),
                ex_point: Some(2),
                ex_point_max: Some(5),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [7253203, 725400114, 434725], []);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    // 7253203: isBigSkill=1, bigSkillPoint=0, needExPoint=0 -> spends available 2 Moxie.
    let paid_slot = SkillEffectSlot::new(
        ParsedBehavior::new(50012, "DirectUseSkillNoAct", vec![7253203, 1]),
        crate::engine::skill::target::request::TargetRequest::self_only(),
    );
    let paid_ops = super::super::no_action::Handler::emit_runtime_ops(
        BehaviorOpContext {
            source_uid: -3,
            source_team: 2,
            target_uid: -3,
            active_skill_id: 7253201,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &paid_slot,
        &catalog,
    )
    .unwrap();
    assert!(matches!(
        paid_ops.as_slice(),
        [RuleOp::Skill(invocation)]
            if invocation.plan.skill_id == 7253203
                && invocation.mode == SkillExecutionMode::NoAct
                && matches!(
                    &invocation.action_payment,
                    Some(ActionPayment::ExPoint {
                        cost: ExPointCommand::Spend(ExPointChange {
                            origin,
                            source_uid: -3,
                            target_uid: -3,
                            delta: -2,
                            config_effect: 0,
                            effect_type,
                        }),
                        composition,
                    }) if composition.is_empty()
                        && origin.key
                            == crate::engine::skill::behavior::registry::DIRECT_USE_SKILL_NO_ACT_KEY
                        && *effect_type == sonettobuf::effect_type_enum::EffectType::Expointchange as i32
                )
    ));

    // 725400114 (needExPoint=1) and 434725 (isBigSkill=0) attach no payment.
    for skill_id in [725400114, 434725] {
        let slot = SkillEffectSlot::new(
            ParsedBehavior::new(50012, "DirectUseSkillNoAct", vec![skill_id, 1]),
            crate::engine::skill::target::request::TargetRequest::self_only(),
        );
        let ops = super::super::no_action::Handler::emit_runtime_ops(
            BehaviorOpContext {
                source_uid: -3,
                source_team: 2,
                target_uid: -3,
                active_skill_id: 7253201,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &slot,
            &catalog,
        )
        .unwrap();
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Skill(invocation)]
                if invocation.plan.skill_id == skill_id && invocation.action_payment.is_none()
        ));
    }
}
