use super::*;
use crate::engine::{
    manager::buff::{BuffCommand, BuffGrant},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain, output::BattleCommand},
};

#[test]
fn team_buff_layers_pay_accepted_enemy_grants_at_settlement() {
    crate::test_support::init_config();
    const BURN: i32 = 4150001;
    const OTHER_BURN: i32 = 31100144;
    const CONVERSION: i32 = 31350131;
    const DYNAMO: i32 = 90071;
    const PASSIVE: i32 = 100;
    const GRANTER: i32 = 101;
    const ACTION: i32 = 102;
    let mut passive = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![CONVERSION, 2]),
        TargetRequest::self_only(),
    );
    passive.condition_target = TargetRequest {
        code: 206,
        raw: Vec::new(),
    };
    passive.conditions = crate::engine::skill::condition::parse_conditions(
        config::configs::get(),
        "761004#4150001#3",
    );
    passive.compiled_route = ConditionRoute::compile(&passive.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: PASSIVE,
        slots: vec![passive],
    });
    let mut granter = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 5]),
        TargetRequest::self_only(),
    );
    granter.condition_target = TargetRequest::self_only();
    granter.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "579018#1#0");
    granter.compiled_route = ConditionRoute::compile(&granter.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: GRANTER,
        slots: vec![granter],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTION,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(20002, "AddExPoint", vec![1]),
            TargetRequest::self_only(),
        )],
    });

    let entity = |uid, has_passive| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        passive_skill: if has_passive {
            vec![PASSIVE]
        } else {
            Vec::new()
        },
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, true),
                FightEntityInfo {
                    passive_skill: vec![GRANTER],
                    ..entity(11, false)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    buffs: vec![BuffInfo {
                        uid: Some(21),
                        buff_id: Some(BURN),
                        from_uid: Some(-1),
                        layer: Some(29),
                        ..Default::default()
                    }],
                    ..entity(-1, false)
                },
                entity(-2, false),
                entity(-3, true),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut untouched_rng = RoundDeterminism::default();
    let grant = |source_uid, target_uid, buff_id, layer| {
        BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid,
            target_uid,
            buff_id,
            amount: Some(layer),
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };
    let mut apply = |grants| {
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Command(BattleCommand::BuffBatch(grants))],
        )
        .unwrap();
        let rewards = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change)
                    if change.buff_id == CONVERSION =>
                {
                    Some((
                        change.target_uid,
                        change.after_amount - change.before_amount,
                    ))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        (rewards, managers.buff.max_id_or_type_layer(10, CONVERSION))
    };

    assert_eq!(apply(vec![grant(-3, -3, BURN, 6)]), (vec![], 0));
    assert_eq!(apply(vec![grant(11, 11, BURN, 6)]), (vec![], 0));
    assert_eq!(
        apply(vec![grant(11, -1, BURN, 5), grant(11, -2, OTHER_BURN, 5)]),
        (vec![(10, 4)], 4),
    );
    assert_eq!(apply(vec![grant(11, -2, OTHER_BURN, 7)]), (vec![], 4));
    assert_eq!(apply(vec![grant(-3, -3, BURN, 3)]), (vec![], 4));
    assert_eq!(apply(vec![grant(11, 11, DYNAMO, 5)]), (vec![(10, 4)], 8));
    assert_eq!(
        apply(vec![grant(11, -2, OTHER_BURN, 2), grant(11, 11, DYNAMO, 5)]),
        (vec![(10, 2)], 10),
    );
    assert_eq!(apply(vec![grant(11, -2, OTHER_BURN, 3)]), (vec![], 10));

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [RuleOp::Skill(
            SkillRequest {
                source_uid: 11,
                skill_id: ACTION,
            }
            .into(),
        )],
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let [action] = steps.as_slice() else {
        panic!("expected one action");
    };
    let children = action
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
        .collect::<Vec<_>>();
    assert_eq!(children, vec![GRANTER, PASSIVE]);
    assert_eq!(managers.buff.max_id_or_type_layer(10, CONVERSION), 12);
    for _ in 0..4 {
        assert_eq!(
            determinism.lua_random_index(1000),
            untouched_rng.lua_random_index(1000),
        );
    }
}

#[test]
fn team_buff_layers_settlement_precedes_buff_event_observers() {
    crate::test_support::init_config();
    const BURN: i32 = 4150001;
    const DISGUISE_DISSOLVED: i32 = 31350151;
    const CONVERSION: i32 = 31350131;
    const ADVANCEMENT: i32 = 30860131;
    const PASSIVE: i32 = 100;
    const OBSERVER: i32 = 101;
    const APPLY_BURN: i32 = 102;
    const APPLY_DISTINCT_BUFF: i32 = 103;

    let compile = |condition: &str,
                   condition_target: i32,
                   behavior: ParsedBehavior,
                   behavior_target: i32| {
        let mut slot = SkillEffectSlot::new(
            behavior,
            TargetRequest {
                code: behavior_target,
                raw: Vec::new(),
            },
        );
        slot.condition_target = TargetRequest {
            code: condition_target,
            raw: Vec::new(),
        };
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), condition);
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: PASSIVE,
        slots: vec![compile(
            "761004#4150001#3",
            206,
            ParsedBehavior::new(1, "AddBuff", vec![CONVERSION, 2]),
            103,
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: OBSERVER,
        slots: vec![compile(
            &format!("19004#{ADVANCEMENT}"),
            103,
            ParsedBehavior::new(60037, "NotifyUpgradeHero", vec![308665]),
            103,
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: APPLY_BURN,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![BURN, 3]),
            TargetRequest {
                code: 0,
                raw: Vec::new(),
            },
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: APPLY_DISTINCT_BUFF,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![DISGUISE_DISSOLVED, 1]),
            TargetRequest {
                code: 0,
                raw: Vec::new(),
            },
        )],
    });

    let hero = |uid, passives: &[i32], buffs: Vec<BuffInfo>| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        passive_skill: passives.to_vec(),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                hero(10, &[PASSIVE], Vec::new()),
                hero(
                    11,
                    &[OBSERVER],
                    vec![BuffInfo {
                        uid: Some(200),
                        buff_id: Some(ADVANCEMENT),
                        from_uid: Some(11),
                        duration: Some(1),
                        ..Default::default()
                    }],
                ),
            ],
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
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

    let mut run_cast = |skill_id| {
        let mut invocation: crate::engine::skill::action::SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        invocation.target = crate::engine::skill::action::SkillTarget::Explicit(-1);
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let [action] = steps.as_slice() else {
            panic!("expected one action step");
        };
        action
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
            .collect::<Vec<_>>()
    };

    assert_eq!(run_cast(APPLY_BURN), vec![PASSIVE, OBSERVER, OBSERVER]);
    assert!(run_cast(APPLY_BURN).is_empty());
    assert_eq!(
        run_cast(APPLY_DISTINCT_BUFF),
        vec![PASSIVE, OBSERVER, OBSERVER]
    );
}

#[test]
fn marcus_settles_all_complete_groups_of_experience_and_keeps_the_remainder() {
    use crate::engine::event::kind::EventKind;
    const EXPERIENCE: i32 = 30650201;
    const EXTRA_ACTION: i32 = 30650205;
    let db = crate::test_support::game_data();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3065),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1000),
                buffs: vec![BuffInfo {
                    uid: Some(100),
                    from_uid: Some(10),
                    buff_id: Some(30650203),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let gain = RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
        origin,
        source_uid: 10,
        target_uid: 10,
        buff_id: EXPERIENCE,
        amount: Some(1),
        occurrences: 1,
        child_uid_reservations: 0,
    })));
    for total in [7, 8, 9, 16, 17] {
        let mut managers = BattleManagers::seeded(&fight);
        let mut rng = RoundDeterminism::with_seed(421);
        let context = TargetContext {
            current_round: 2,
            ..Default::default()
        };
        // Spending the held layers does not spend the passive's recorded progress.
        let mut gains = vec![gain.clone(); 7];
        gains.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(
            BuffRemove {
                origin,
                target_uid: 10,
                selector: BuffRemoveSelector::ExactId(EXPERIENCE),
            },
        ))));
        gains.extend(vec![gain.clone(); total - 7]);
        run(&mut managers, &pool, &catalog, &mut rng, context, gains).unwrap();
        assert_eq!(managers.buff.act_value(100, 10009), total as i32);
        assert!(!managers.buff.has_buff_id(10, EXTRA_ACTION));
        for repeat in [false, true] {
            let result = run_group_event(
                BattleAccess::new(&mut managers, &pool, &catalog, &mut rng, context),
                BattleEvent::Kind(EventKind::RoundEndAfterSettlement),
                ReactionLane::BuffActs,
                Some(&[10]),
            )
            .unwrap();
            let granted = result.events.iter().any(|event| {
                matches!(event,
                    BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change)
                        if change.buff_id == EXTRA_ACTION && change.target_uid == 10
                )
            });
            assert_eq!(granted, !repeat && total >= 8);
            assert_eq!(
                managers.buff.act_value(100, 10009),
                (total % 8) as i32,
                "total {total}, repeat {repeat}"
            );
            crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        }
    }
}
