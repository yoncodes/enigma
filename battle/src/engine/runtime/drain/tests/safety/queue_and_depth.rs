use super::*;

#[test]
fn failed_once_per_action_condition_remains_eligible_until_it_fires() {
    let condition_key = DefinitionKey::new(1209, "LifeLess");
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 2340,
    }
    .into();
    invocation.condition_key = Some(condition_key);
    invocation.condition_slots = Some(1).into();
    invocation.reaction_batch_id = Some(0);
    invocation.reaction_action_path = Some(vec![0]);
    let mut state = DrainState::new(TargetContext::default());

    assert!(!reaction_already_fired(&mut state, &invocation));
    assert!(!reaction_already_fired(&mut state, &invocation));

    mark_reaction_fired(&mut state, &invocation, 1, condition_key);

    assert!(reaction_already_fired(&mut state, &invocation));
}

#[test]
fn canceling_an_action_releases_its_held_after_action_casts() {
    let rule = ConfiguredRuleKey::new(200, 2, DefinitionKey::new(60135, "ShellUseSkill"));
    let mut managers = BattleManagers::default();
    assert!(managers.advance_configured_rule_progress_until_cast(10, rule, 1, 1));

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    invocation.start = crate::engine::skill::action::SkillStart::AfterCurrentAction;
    invocation.release_progress = Some(rule);

    let action_path = vec![0];
    let mut state = DrainState::new(TargetContext::default());
    state.open_action(action_path.clone());
    state.push_after_action_cast(action_path.clone(), None, queued(RuleOp::Skill(invocation)));

    let current: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    cancel_invocation_progress(&mut managers, &mut state, Some(&action_path), &current);

    assert!(managers.advance_configured_rule_progress_until_cast(10, rule, 1, 1));
    assert!(!state.action_in_progress(&action_path));
    assert!(state.take_after_action_casts(&action_path).is_empty());
}

#[test]
fn retired_followup_releases_its_cleanup_before_the_next_cast() {
    let action_path = vec![0];
    let mut state = DrainState::new(TargetContext::default());
    state.open_action(action_path.clone());
    let cast = |skill_id| {
        queued(RuleOp::Skill(
            SkillRequest {
                source_uid: 10,
                skill_id,
            }
            .into(),
        ))
    };
    let mut retired = cast(100);
    retired.subscriber = Some(SubscriberContext::for_skill(10, 100));
    state.push_after_hit_cast(action_path.clone(), retired);
    let cleanup = RuleOp::Command(BattleCommand::Buff(BuffCommand::ForceExpire(BuffRemove {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60010, "DisperseForce2"),
        },
        target_uid: 10,
        selector: BuffRemoveSelector::IdOrType(30810109),
    })));
    assert!(
        state
            .bind_followup_cleanup(&action_path, queued(cleanup.clone()))
            .is_none()
    );
    state.push_after_hit_cast(action_path.clone(), cast(200));
    state.retire_replaced_subscriber_casts(10, [200]);

    let released = state.take_after_action_casts(&action_path);
    assert_eq!(released.len(), 2);
    assert_eq!(released[0].1.op, cleanup);
    assert!(matches!(&released[1].1.op, RuleOp::Skill(skill) if skill.plan.skill_id == 200));
}

#[test]
fn repeated_capped_state_commands_commit_cumulative_absolute_markers() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3146),
                current_hp: Some(1),
                buffs: vec![BuffInfo {
                    uid: Some(1006),
                    buff_id: Some(31460143),
                    from_uid: Some(10),
                    act_info: vec![sonettobuf::BuffActInfo {
                        act_id: Some(1139),
                        param: vec![70_000],
                        str_param: Some(String::new()),
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let command = RuleOp::Command(BattleCommand::Buff(BuffCommand::AccumulateCappedActState(
        crate::engine::manager::buff::BuffAccumulateCappedActState {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60298, "AddMeiLeiErCharge"),
            },
            target_uid: 10,
            buff_uid: 1006,
            act_id: 1139,
            delta: 40_000,
            maximum: 150_000,
        },
    )));
    let mut queue = VecDeque::from([queued(command.clone()), queued(command)]);

    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        Vec::new(),
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    let markers = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Buff(changes) => changes.act_info_markers.first(),
            _ => None,
        })
        .map(|marker| marker.params[0])
        .collect::<Vec<_>>();
    assert_eq!(markers, vec![110_000, 150_000]);
    assert_eq!(
        managers.buff.snapshot(10, 1006).unwrap().act_info[0].param,
        [150_000]
    );
}

#[test]
fn drain_budget_rejects_unbounded_work_and_recursion() {
    let mut budget = DrainBudget {
        remaining_operations: 1,
    };

    assert_eq!(budget.consume(0), Ok(()));
    assert_eq!(budget.consume(0), Err(DrainError::OperationLimitExceeded));
    assert_eq!(
        DrainBudget {
            remaining_operations: 1,
        }
        .consume(MAX_DRAIN_DEPTH),
        Err(DrainError::RecursionLimitExceeded)
    );
}

#[test]
fn drain_state_preserves_deferred_order_and_empty_release_points() {
    let mut state = DrainState::new(TargetContext::default());
    let action_path = vec![0];
    let skill = |skill_id| {
        queued(RuleOp::Skill(
            SkillRequest {
                source_uid: 10,
                skill_id,
            }
            .into(),
        ))
    };

    state.defer_after_hit(Some(&action_path), vec![skill(1)]);
    state.defer_after_hit(Some(&action_path), vec![skill(2)]);
    let skill_ids = state
        .take_after_hit(Some(&action_path))
        .unwrap()
        .into_iter()
        .map(|queued| match queued.op {
            RuleOp::Skill(invocation) => invocation.plan.skill_id,
            _ => unreachable!("test queue contains only skill invocations"),
        })
        .collect::<Vec<_>>();
    assert_eq!(skill_ids, vec![2, 1]);

    state.defer_after_hit(Some(&action_path), Vec::new());
    assert_eq!(
        state
            .take_after_hit(Some(&action_path))
            .map(|queued| queued.len()),
        Some(0)
    );
}

#[test]
fn nested_drain_restores_depth_after_error() {
    let fight = Fight::default();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut result = DrainResult::default();
    let mut state = DrainState::new(TargetContext::default());

    let error = drain_nested_queue(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        VecDeque::from([queued(RuleOp::ModifyActiveSkillTargets {
            additional_count: 1,
        })]),
        &mut result,
        &mut state,
    )
    .unwrap_err();

    assert!(matches!(error, DrainError::MissingActiveSkillContext));
    assert_eq!(state.depth(), 0);
}

#[test]
fn death_settlement_restores_depth_after_nested_error() {
    let fight = Fight::default();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut result = DrainResult::default();
    let mut state = DrainState::new(TargetContext::default());

    let error = drain_death_settlement_queue(
        crate::engine::runtime::drain::DrainAccess {
            managers: &mut managers,
            pool: &pool,
            catalog: &SkillEffectCatalog::default(),
            determinism: &mut RoundDeterminism::default(),
            result: &mut result,
            state: &mut state,
        },
        VecDeque::from([queued(RuleOp::ModifyActiveSkillTargets {
            additional_count: 1,
        })]),
        &[],
    )
    .unwrap_err();

    assert!(matches!(error, DrainError::MissingActiveSkillContext));
    assert_eq!(state.depth(), 0);
    assert!(!state.defeats.in_progress());
}

#[test]
fn missing_buff_act_definition_preserves_exact_runtime_identity() {
    assert_eq!(
        required_buff_act_definition(Some(999_999), "MissingExactType").unwrap_err(),
        DrainError::MissingBuffActDefinition {
            opcode: Some(999_999),
            type_name: "MissingExactType".to_owned(),
        }
    );
}
