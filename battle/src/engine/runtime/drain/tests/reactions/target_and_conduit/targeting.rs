use super::*;
use crate::test_support::frame_contains_skill;

#[test]
fn configured_action_target_owns_the_projected_skill_frame() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    ex_point: Some(3),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    ex_point: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(12),
                    ex_point: Some(2),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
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
    let run_case = |logic_target, target| {
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::from_spec(
                    BehaviorSpec::new(20002, "AddExPoint"),
                    vec![1],
                    Vec::new(),
                ),
                TargetRequest::self_only(),
            )],
        });
        catalog.insert_logic_target(100, logic_target);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        invocation.target = target;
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
        let action_target = result
            .outcomes
            .iter()
            .find_map(|outcome| match outcome {
                crate::engine::runtime::executor::RuleOutcome::SkillLifecycle(
                    crate::engine::skill::action::SkillLifecycle::ActionCompleted(action),
                ) => Some(action.target_uid),
                _ => None,
            })
            .expect("the active skill completes its action");
        let phase_target = result
            .events
            .iter()
            .find_map(|event| match event {
                BattleEvent::SkillAction(action)
                    if action.phase == crate::engine::skill::action::SkillPhase::AfterHit =>
                {
                    Some(action.target_uid)
                }
                _ => None,
            })
            .expect("the action publishes AfterHit");
        (
            phase_target,
            crate::engine::packet::timeline::project_test(&result.frames).unwrap()[0].to_id,
            action_target,
        )
    };

    assert_eq!(run_case(101, SkillTarget::Explicit(-1)), (-1, Some(-1), -1));
    assert_eq!(run_case(111, SkillTarget::Explicit(-1)), (11, Some(11), 11));
    assert_eq!(run_case(112, SkillTarget::Explicit(-1)), (-1, Some(-1), -1));
    assert_eq!(run_case(130, SkillTarget::Explicit(-1)), (-1, Some(-1), -1));
    assert_eq!(
        run_case(
            crate::engine::skill::target::request::SOURCE_TARGET_CODE,
            SkillTarget::Explicit(-1)
        ),
        (-1, Some(-1), -1)
    );
    assert_eq!(
        run_case(
            crate::engine::skill::target::request::SOURCE_TARGET_CODE,
            SkillTarget::Configured
        ),
        (10, Some(10), 10)
    );
}

#[test]
fn after_ultimate_passive_preserves_action_anchor_and_self_effects() {
    crate::test_support::init_config();
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 1),
                FightEntityInfo {
                    ex_skill: Some(308801322),
                    passive_skill: vec![308801611],
                    ..entity(11, 2)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: 11,
        skill_id: 308801322,
    });
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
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
    let parent = steps
        .iter()
        .find_map(|step| crate::test_support::find_step(step, 308801322))
        .expect("the ultimate commits");
    assert_eq!(parent.to_id, Some(-1));
    let passive = crate::test_support::find_step(parent, 308801611)
        .expect("the post-ultimate passive commits");
    assert_eq!(
        passive.to_id,
        Some(-1),
        "post-ultimate passive must retain the selected action anchor"
    );
    let phase = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::SkillAction(action)
                if action.skill_id == 308801322
                    && action.phase == crate::engine::skill::action::SkillPhase::AfterHit =>
            {
                Some(action)
            }
            _ => None,
        })
        .expect("the ultimate publishes AfterHit");
    assert_eq!(phase.target_uid, -1);
    assert!(phase.target_uids.contains(&10));
    assert!(phase.target_uids.contains(&11));
    assert_eq!(managers.hp.get(10).current, 8_000);
    assert_eq!(managers.hp.get(11).current, 7_200);
    assert_eq!(managers.hp.get(-1).current, 10_000);
    assert_eq!(managers.ex_point.get(11), 1);
    let losses = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::HpLost {
                origin,
                target_uid: 11,
                amount,
                ..
            } if origin.key == DefinitionKey::new(30006, "LostLife") => Some(*amount),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(losses, vec![2_000, 800]);
}

#[test]
fn main_ally_effects_keep_the_selected_target_on_reaction_frames() {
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
            entitys: vec![
                FightEntityInfo {
                    passive_skill: vec![116330011],
                    ..entity(10)
                },
                entity(11),
            ],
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
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31270121, 116330011], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31270121,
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
    let action = crate::engine::packet::timeline::project_test(&result.frames)
        .unwrap()
        .into_iter()
        .find(|step| step.act_id == Some(31270121))
        .expect("the source skill projects a step");
    assert_eq!(action.to_id, Some(-1));
    let reaction = action
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .find(|step| step.act_id == Some(116330011))
        .expect("the effect-tag reaction projects a nested step");
    assert_eq!(reaction.to_id, Some(-1));
    assert_eq!(
        reaction
            .act_effect
            .iter()
            .filter(|effect| {
                effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(116330004)
            })
            .filter_map(|effect| effect.target_id)
            .collect::<Vec<_>>(),
        vec![10, 11]
    );
}

#[test]
fn be_attacked_reaction_commits_before_same_hit_threshold() {
    crate::test_support::init_config();
    let entity = |uid, team_type, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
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
            entitys: vec![
                FightEntityInfo {
                    buffs: vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(31430151),
                        from_uid: Some(10),
                        layer: Some(4),
                        ..Default::default()
                    }],
                    ..entity(10, 1, vec![31430141, 31430151])
                },
                entity(11, 1, Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                skill_group1: vec![1163855063],
                ..entity(-1, 2, Vec::new())
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
            attack_afflatus: Default::default(),
            trigger: Default::default(),
            source_uid: 10,
            card_index: 0,
            skill_id: 1163855063,
            target_uid: -1,
            target_uids: vec![-1],
            attacked_target_uids: vec![-1],
            phase: crate::engine::skill::action::SkillPhase::AfterHit,
            skill_slot: 1,
            is_attack: true,
            rank: 1,
            skill_type: 1,
            effect_tag: 1,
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
        }),
    )
    .unwrap();
    assert_eq!(managers.buff.buff_id_amount(10, 31430151), 4);

    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 1163855063,
    }
    .into();
    invocation.target = SkillTarget::Explicit(11);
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

    assert_eq!(managers.buff.buff_id_amount(10, 31430151), 0);
    assert!(
        result
            .frames
            .iter()
            .any(|frame| frame_contains_skill(frame, 31430181))
    );
}

#[test]
fn death_reaction_targets_the_killer() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3002),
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
                FightEntityInfo {
                    uid: Some(-1),
                    model_id: Some(100101),
                    team_type: Some(2),
                    current_hp: Some(1),
                    passive_skill: vec![2345],
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(100101),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    passive_skill: vec![2345],
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    let result = run_event(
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

    assert_eq!(managers.buff.buff_id_amount(10, 5072), 1);
    assert_eq!(managers.buff.buff_id_amount(-1, 5072), 0);

    fn collect_death_frames(
        frame: &crate::engine::runtime::record::SemanticFrame,
        owners: &mut Vec<(i64, Option<i64>)>,
    ) {
        if let crate::engine::runtime::record::FrameOwner::Skill {
            source_uid,
            skill_id: 2345,
            target_uid,
            ..
        } = frame.owner
        {
            owners.push((source_uid, target_uid));
        }
        for item in &frame.items {
            if let crate::engine::runtime::record::FrameItem::Child(child) = item {
                collect_death_frames(child, owners);
            }
        }
    }

    let mut owners = Vec::new();
    for frame in &result.frames {
        collect_death_frames(frame, &mut owners);
    }
    assert_eq!(
        owners,
        vec![(crate::engine::fight::rules::DEFENDER_SIDE_UID, Some(-1))]
    );
}
