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
