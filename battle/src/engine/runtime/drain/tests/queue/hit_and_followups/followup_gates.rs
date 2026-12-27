use super::*;

#[test]
fn after_current_action_skill_starts_after_parent_action_completed() {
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
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    assert!(managers.emanation.select(10, 300));

    let parent_skill = 31340151;
    let child_skill = 31340152;
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: parent_skill,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60242, "CrystalReuse"),
                vec![1_000, child_skill, 1],
                Vec::new(),
            ),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: child_skill,
        slots: Vec::new(),
    });
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_random_skills([child_skill]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: parent_skill,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let mut completed_skills = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::SkillAction(action) => Some(action.skill_id),
            _ => None,
        })
        .collect::<Vec<_>>();
    completed_skills.dedup();
    assert_eq!(completed_skills, vec![parent_skill, child_skill]);
}

#[test]
fn manager_followup_runs_the_skill_emitted_after_shell_progress() {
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
        skill_id: 200,
        slots: Vec::new(),
    });

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Shell(
            ShellCommand::AccumulateAndUseSkill {
                rule: ConfiguredRuleKey::new(200, 1, DefinitionKey::new(60135, "ShellUseSkill")),
                source_uid: 10,
                target_uid: -1,
                threshold: 5,
                delta: 5,
                skill_id: 200,
            },
        ))],
    )
    .unwrap();

    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::SkillAction(action)
            if action.source_uid == 10 && action.skill_id == 200 && action.target_uid == -1
    )));
}

#[test]
fn dead_entity_cannot_execute_an_already_queued_active_skill() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(0),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut managers = BattleManagers::seeded(&fight);
    let held_rule = ConfiguredRuleKey::new(200, 1, DefinitionKey::new(60135, "ShellUseSkill"));
    assert!(managers.advance_configured_rule_progress_until_cast(10, held_rule, 1, 1));
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.release_progress = Some(held_rule);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert!(result.events.is_empty());
    assert!(result.frames.is_empty());
    assert!(managers.advance_configured_rule_progress_until_cast(10, held_rule, 1, 1));
}

#[test]
fn attack_followup_does_not_start_without_a_living_configured_target() {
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
            sub_entitys: vec![FightEntityInfo {
                uid: Some(-20),
                current_hp: Some(100),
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
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(200, 1000);
    catalog.insert_logic_target(200, 202);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert!(result.events.is_empty());
    assert!(result.frames.is_empty());
}

#[test]
fn lethal_injury_waits_for_the_next_attack_including_from_its_applier() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [312431212, 31090111], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 312431212,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();

    // "Inflicts 2 stacks of [Lethal Injury] on the target hit": the hit itself is not an Assassination.
    assert_eq!(managers.buff.max_id_or_type_layer(-1, 31240121), 2);

    for source_uid in [10, 11] {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid,
            skill_id: 31090111,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        run_skill(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            invocation,
            crate::engine::skill::action::SkillModifiers::default(),
        )
        .unwrap();
        assert_eq!(
            managers.buff.max_id_or_type_layer(-1, 31240121),
            if source_uid == 10 { 1 } else { 0 }
        );
    }
}

#[test]
fn lethal_injury_consumption_is_its_appliers_buff_act_step() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                buffs: vec![BuffInfo {
                    uid: Some(30),
                    buff_id: Some(31240121),
                    from_uid: Some(10),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..entity(-1)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31090111], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 11,
        skill_id: 31090111,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();

    fn lethal_injury_steps(effects: &[sonettobuf::ActEffect], found: &mut Vec<Option<i64>>) {
        for step in effects
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            if step.act_id == Some(31240121) {
                found.push(step.from_id);
            }
            lethal_injury_steps(&step.act_effect, found);
        }
    }
    let mut found = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
        lethal_injury_steps(&step.act_effect, &mut found);
    }
    assert_eq!(managers.buff.max_id_or_type_layer(-1, 31240121), 0);
    assert_eq!(found, vec![Some(10)]);
}
