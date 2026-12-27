use super::*;
use crate::engine::runtime::record::{FrameItem, SemanticFrame};

#[test]
fn measure_rewards_one_completed_allied_critical_action() {
    crate::test_support::init_config();
    let measure = 30770141;
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    passive_skill: vec![measure],
                    ..entity(10, 1)
                },
                entity(20, 2),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1), entity(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    for (source_uid, target_uid, crit_count, expected) in
        [(-1, 20, 2, 0), (20, -1, 0, 0), (20, -1, 2, 1)]
    {
        run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            BattleEvent::AllyAction(ActionEvent {
                source_uid,
                target_uid,
                crit_count,
                is_attack: true,
                mode: SkillExecutionMode::Active,
                direct_criticals: crate::engine::skill::action::DirectCriticals {
                    damage: crit_count > 0,
                    ..Default::default()
                },
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(managers.buff.buff_id_amount(10, measure), expected);
    }
}

const MEASURE: i32 = 30770141;

fn measure_fight(skill_id: i32) -> Fight {
    let entity = |uid, team_type, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    current_hp: Some(5_000),
                    passive_skill: vec![MEASURE],
                    ..entity(10, 1, 1)
                },
                FightEntityInfo {
                    skill_group1: vec![skill_id],
                    ..entity(20, 1, 2)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn measure_aims(frames: &[SemanticFrame]) -> Vec<Option<i64>> {
    fn collect(frame: &SemanticFrame, aims: &mut Vec<Option<i64>>) {
        if let FrameOwner::Skill {
            source_uid: 10,
            skill_id: MEASURE,
            target_uid,
            ..
        } = frame.owner
            && frame.items.iter().any(|item| {
                matches!(item, FrameItem::Change(change) if matches!(
                    change.as_ref(),
                    BattleChange::Buff(result) if result.change.added.as_ref().is_some_and(
                        |grant| grant.buff.buff_id == Some(MEASURE)
                    )
                ))
            })
        {
            aims.push(target_uid);
        }
        for item in &frame.items {
            if let FrameItem::Child(child) = item {
                collect(child, aims);
            }
        }
    }

    let mut aims = Vec::new();
    for frame in frames {
        collect(frame, &mut aims);
    }
    aims
}

#[test]
fn measure_aims_at_its_owner_when_an_enemy_gains_confusion() {
    crate::test_support::init_config();
    const LONG_LONG_JOURNEY: i32 = 30770131;
    const CONFUSION: i32 = 7111;
    let mut fight = measure_fight(LONG_LONG_JOURNEY);
    fight.attacker.as_mut().unwrap().entitys[0].ex_skill = Some(LONG_LONG_JOURNEY);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut cast = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: LONG_LONG_JOURNEY,
    });
    cast.mode = SkillExecutionMode::Active;
    cast.target = SkillTarget::Explicit(-1);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(cast)],
    )
    .unwrap();

    let grants = result.events.iter().filter_map(|event| match event {
        BattleEvent::BuffAdded(grant) if matches!(grant.buff_id, CONFUSION | MEASURE) => {
            Some((grant.buff_id, grant.target_uid, grant.after_amount))
        }
        _ => None,
    });
    assert!(grants.eq([(CONFUSION, -1, 1), (MEASURE, 10, 1)]));
    assert_eq!(measure_aims(&result.frames), [Some(10)]);
}

#[test]
fn measure_counts_direct_heal_and_damage_crits_separately() {
    crate::test_support::init_config();
    const RESTLESS_SOULS: i32 = 30950111;
    let fight = measure_fight(RESTLESS_SOULS);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    for (damage_crit, heal_crit, stacks) in [(true, false, 1), (true, true, 2), (false, true, 1)] {
        let mut managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_hidden_crits(RESTLESS_SOULS, 20, [damage_crit, heal_crit]);
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: 20,
            skill_id: RESTLESS_SOULS,
        });
        cast.mode = SkillExecutionMode::Active;
        cast.target = SkillTarget::Explicit(-1);
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Skill(cast)],
        )
        .unwrap();

        assert!(result.events.iter().any(|event| matches!(
            event,
            BattleEvent::AllyAction(action)
                if action.skill_id == RESTLESS_SOULS
                    && action.direct_criticals.damage == damage_crit
                    && action.direct_criticals.heal == heal_crit
        )));
        let measure_grants = result.events.iter().filter_map(|event| match event {
            BattleEvent::BuffAdded(grant) if grant.buff_id == MEASURE => {
                Some((grant.target_uid, grant.after_amount))
            }
            _ => None,
        });
        assert!(measure_grants.eq([(10, stacks)]));
        assert_eq!(managers.buff.buff_id_amount(10, MEASURE), stacks);
        assert_eq!(measure_aims(&result.frames), [Some(-1)]);
    }
}

#[test]
fn measure_counts_direct_genesis_crit_without_row_crit() {
    crate::test_support::init_config();
    const PROTECTION_TO_THE_BODY: i32 = 30740111;
    let fight = measure_fight(PROTECTION_TO_THE_BODY);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_hidden_crits(PROTECTION_TO_THE_BODY, 20, [false, true]);
    let mut cast = SkillInvocation::from(SkillRequest {
        source_uid: 20,
        skill_id: PROTECTION_TO_THE_BODY,
    });
    cast.mode = SkillExecutionMode::Active;
    cast.target = SkillTarget::Explicit(-1);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [RuleOp::Skill(cast)],
    )
    .unwrap();

    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::AllyAction(action)
            if action.skill_id == PROTECTION_TO_THE_BODY && action.crit_count == 0
                && action.direct_criticals.damage && !action.direct_criticals.heal
    )));
    assert_eq!(managers.buff.buff_id_amount(10, MEASURE), 1);
}

#[test]
fn measure_does_not_count_linked_damage_or_reaction_healing() {
    use crate::engine::{
        manager::hp::{
            DamageEffectKind, HpCommand, HpDamage, HpHeal, HpHealKind, HurtDamageFromType,
            HurtInfoData, LinkedHit,
        },
        runtime::record::FrameTrigger,
        skill::action::SkillLifecycle,
    };

    crate::test_support::init_config();
    const RESTLESS_SOULS: i32 = 30950111;
    let fight = measure_fight(RESTLESS_SOULS);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut result = DrainResult::default();
    let mut state = DrainState::new(TargetContext::default());
    let owner = FrameOwner::Skill {
        source_uid: 20,
        skill_id: RESTLESS_SOULS,
        card_index: 0,
        target_uid: Some(-1),
    };
    let action = push_root(&mut result.frames, owner, FrameTrigger::Active);
    state.open_action(action.clone());
    let queued = |op, trigger| QueuedOp {
        op,
        trigger,
        skill_execution: None,
        frame_path: Some(action.clone()),
        parent_path: None,
        frame_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
        independent_parent_group: None,
    };
    let completion = ActionEvent {
        source_uid: 20,
        target_uid: -1,
        skill_id: RESTLESS_SOULS,
        mode: SkillExecutionMode::Active,
        is_attack: true,
        ..Default::default()
    };
    let damage = |effect_kind, damage_from| {
        HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::Lifecycle,
                key: DefinitionKey::new(0, "MeasureTest"),
            },
            source_uid: 20,
            target_uid: -1,
            amount: 200,
            config_effect: -1,
            effect_kind,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: 20,
                is_crit: effect_kind == DamageEffectKind::Critical,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: RESTLESS_SOULS,
                damage_from,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            },
            leech: None,
        })
    };
    drain_nested_queue(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        [
            queued(
                RuleOp::Command(BattleCommand::Hp(damage(
                    DamageEffectKind::Normal,
                    HurtDamageFromType::Skill,
                ))),
                SkillOpTrigger::Active,
            ),
            queued(
                RuleOp::Command(BattleCommand::LinkedDamage(vec![LinkedHit {
                    target_uid: -1,
                    commands: vec![damage(
                        DamageEffectKind::Critical,
                        HurtDamageFromType::Additional,
                    )],
                }])),
                SkillOpTrigger::Active,
            ),
            queued(
                RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(20001, "Heal"),
                    },
                    source_uid: 10,
                    target_uid: 10,
                    amount: 500,
                    config_effect: 20001,
                    kind: HpHealKind::Critical,
                }))),
                SkillOpTrigger::Event(BattleEvent::AllyAction(completion.clone())),
            ),
            queued(
                RuleOp::SkillLifecycle(SkillLifecycle::ActionCompleted(completion)),
                SkillOpTrigger::Active,
            ),
        ]
        .into(),
        &mut result,
        &mut state,
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 9_600);
    assert_eq!(managers.hp.current(10), 5_500);
    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::AllyAction(action)
            if action.skill_id == RESTLESS_SOULS && action.direct_criticals.count() == 0
    )));
    assert_eq!(managers.buff.buff_id_amount(10, MEASURE), 0);
}

#[test]
fn ally_action_banks_add_power_by_crit_count_before_nested_followup() {
    crate::test_support::init_config();
    const OUTER_SKILL: i32 = 31340111;
    const FOLLOWUP_PASSIVE: i32 = 304101434;
    const FOLLOWUP_SKILL: i32 = 304101142;
    const CRIT_EUREKA_PASSIVE: i32 = 31170141;

    let fighter = |uid, team_type, position, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        power_infos: vec![PowerInfo {
            power_id: Some(crate::engine::manager::eureka::EUREKA_RESOURCE_ID),
            num: Some(0),
            max: Some(5),
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    skill_group1: vec![OUTER_SKILL],
                    ..fighter(10, 1, 1, 100_000)
                },
                FightEntityInfo {
                    passive_skill: vec![FOLLOWUP_PASSIVE],
                    skill_group1: vec![FOLLOWUP_SKILL],
                    ..fighter(20, 1, 2, 100_000)
                },
                FightEntityInfo {
                    passive_skill: vec![CRIT_EUREKA_PASSIVE],
                    ..fighter(30, 1, 3, 100_000)
                },
                FightEntityInfo {
                    passive_skill: vec![CRIT_EUREKA_PASSIVE],
                    ..fighter(40, 1, 4, 0)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                fighter(-1, 2, 1, 100_000),
                FightEntityInfo {
                    passive_skill: vec![CRIT_EUREKA_PASSIVE],
                    ..fighter(-2, 2, 2, 100_000)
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
    determinism.enqueue_hidden_crits(OUTER_SKILL, 10, [true]);
    determinism.enqueue_hidden_crits(FOLLOWUP_SKILL, 20, [true]);

    let mut cast = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: OUTER_SKILL,
    });
    cast.target = SkillTarget::Explicit(-1);
    cast.mode = SkillExecutionMode::Active;
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [RuleOp::Skill(cast)],
    )
    .unwrap();

    assert_eq!(
        managers
            .eureka
            .get(30, crate::engine::manager::eureka::EUREKA_RESOURCE_ID)
            .current,
        1
    );
    assert_eq!(
        managers
            .eureka
            .get(40, crate::engine::manager::eureka::EUREKA_RESOURCE_ID)
            .current,
        0
    );
    assert_eq!(
        managers
            .eureka
            .get(-2, crate::engine::manager::eureka::EUREKA_RESOURCE_ID)
            .current,
        0
    );

    fn eureka_gain_parent_skills(
        frame: &SemanticFrame,
        parent_skill: Option<i32>,
        out: &mut Vec<Option<i32>>,
    ) {
        let current_skill = match frame.owner {
            FrameOwner::Skill { skill_id, .. } => Some(skill_id),
            _ => parent_skill,
        };
        if let FrameOwner::Skill {
            source_uid: 30,
            skill_id: CRIT_EUREKA_PASSIVE,
            ..
        } = frame.owner
            && frame.items.iter().any(|item| {
                matches!(
                    item,
                    FrameItem::Change(change)
                        if matches!(
                            change.as_ref(),
                            BattleChange::Eureka(
                                crate::engine::manager::eureka::EurekaChanges::Changed {
                                    change,
                                    ..
                                }
                            ) if change.target_uid == 30 && change.requested_delta > 0
                        )
                )
            })
        {
            out.push(parent_skill);
        }
        for item in &frame.items {
            if let FrameItem::Child(child) = item {
                eureka_gain_parent_skills(child, current_skill, out);
            }
        }
    }

    let mut parents = Vec::new();
    for frame in &result.frames {
        eureka_gain_parent_skills(frame, None, &mut parents);
    }
    assert_eq!(parents, vec![Some(FOLLOWUP_SKILL)]);
}
