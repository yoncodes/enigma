use super::*;
use crate::test_support::find_step;

#[test]
fn allied_action_observer_keeps_the_triggering_action_target() {
    let event = BattleEvent::AllyAction(ActionEvent {
        source_uid: 10,
        target_uid: -2,
        skill_id: 100,
        skill_slot: 1,
        is_attack: true,
        rank: 1,

        skill_type: 0,
        effect_tag: 1,
        additional_moxie: 0,
        extra_skill_kind: 0,
        assassinate: false,
        ..Default::default()
    });

    assert_eq!(
        reaction_counterparty(&TargetPool::default(), &event, 99),
        Some(-2)
    );
}

#[test]
fn active_ally_reaction_without_parent_keeps_the_action_target() {
    crate::test_support::init_config();
    let entity = |uid, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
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
                entity(10, 3149),
                FightEntityInfo {
                    passive_skill: vec![31430151],
                    ..entity(30, 3143)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1001)],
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
        BattleEvent::AllyAction(ActionEvent {
            source_uid: 10,
            skill_id: 31490111,
            target_uid: 30,
            target_uids: vec![30],
            skill_slot: 1,
            is_attack: true,
            rank: 1,
            mode: SkillExecutionMode::Active,
            ..Default::default()
        }),
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(30, 31430151), 1);

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let reaction = steps
        .iter()
        .find_map(|step| find_step(step, 31430151))
        .unwrap();
    assert_eq!(reaction.to_id, Some(30));
    assert!(reaction.act_effect.iter().any(|effect| {
        effect.target_id == Some(30)
            && effect
                .buff
                .as_ref()
                .is_some_and(|buff| buff.buff_id == Some(31430151))
    }));
}

#[test]
fn rejected_seal_triggers_the_configured_moxie_fallback() {
    crate::test_support::init_config();
    let fight = |immune: bool| Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    attack: Some(1),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ex_skill: Some(30200135),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100_000),
                ex_point: Some(5),
                ex_point_max: Some(5),
                attr: Some(HeroAttribute {
                    defense: Some(1_000),
                    hp: Some(100_000),
                    ..Default::default()
                }),
                buffs: immune
                    .then_some(BuffInfo {
                        buff_id: Some(5140006),
                        uid: Some(20),
                        from_uid: Some(-1),
                        ..Default::default()
                    })
                    .into_iter()
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let execute = |fight: &Fight| {
        let pool = TargetPool::from_fight(fight);
        let mut managers = BattleManagers::seeded(fight);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 30200135,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        invocation.mode = SkillExecutionMode::Active;
        let result = run(
            &mut managers,
            &pool,
            crate::engine::skill::effect::catalog::global(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();
        (managers, result)
    };

    let (immune_managers, immune_result) = execute(&fight(true));
    assert!(!immune_managers.buff.has_buff_id_or_type(-1, 4007));
    assert_eq!(immune_managers.ex_point.get(-1), 3);
    assert!(immune_result.events.iter().any(|event| matches!(
        event,
        BattleEvent::BuffRejected(rejected)
            if rejected.target_uid == -1
                && rejected.buff_id == 720202
                && rejected.type_id == 4007
    )));
    let immune_steps =
        crate::engine::packet::timeline::project_test(&immune_result.frames).unwrap();
    assert!(
        immune_steps
            .iter()
            .any(|step| step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Buffreject as i32)
                    && effect.target_id == Some(-1)
            }))
    );

    let (normal_managers, _) = execute(&fight(false));
    assert!(normal_managers.buff.has_buff_id_or_type(-1, 4007));
    assert_eq!(normal_managers.ex_point.get(-1), 5);
}

#[test]
fn eureka_threshold_reaction_observes_the_gain_from_the_same_action() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                passive_skill: vec![30660143, 30660193],
                power_infos: vec![PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(4),
                    max: Some(5),
                }],
                attr: Some(HeroAttribute {
                    attack: Some(1_000),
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
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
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
        BattleEvent::AllyAction(ActionEvent {
            source_uid: 10,
            skill_id: 30660111,
            target_uid: -1,
            target_uids: vec![-1],
            skill_slot: 1,
            is_attack: true,
            rank: 1,
            ..Default::default()
        }),
    )
    .unwrap();

    let deltas = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::EurekaChanged(change) if change.target_uid == 10 => {
                Some(change.applied_delta)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(deltas, [1, -5]);
    assert_eq!(managers.eureka.get(10, EUREKA_RESOURCE_ID).current, 0);
    assert!(managers.hp.current(-1) < 10_000);
}

#[test]
fn critical_stage_reward_follows_preparation_once_per_attack() {
    crate::test_support::init_config();
    let entity = |uid, position, team_type| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(team_type),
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
            entitys: vec![FightEntityInfo {
                passive_skill: vec![1181002],
                power_infos: vec![PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(0),
                    max: Some(5),
                }],
                ..entity(10, 1, 1)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1, 2), entity(-2, 2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30770124, 1181002], []);
    for (crit, expected_eureka) in [(0, 1), (1_000, 2)] {
        let mut managers = BattleManagers::seeded(&fight);
        managers.attribute.override_ex(
            10,
            &HeroExAttribute {
                cri: Some(crit),
                cri_dmg: Some(1_500),
                ..Default::default()
            },
        );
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
            SkillInvocation {
                mode: SkillExecutionMode::Active,
                target: SkillTarget::Explicit(-1),
                ..SkillRequest {
                    source_uid: 10,
                    skill_id: 30770124,
                }
                .into()
            },
        )
        .unwrap();
        let settled: Vec<&str> = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::EurekaChanged(change)
                    if change.target_uid == 10 && change.applied_delta == 1 =>
                {
                    Some("Eureka")
                }
                BattleEvent::BuffAdded(change)
                    if change.target_uid == 10 && change.buff_id == 30770122 =>
                {
                    Some("Preparation")
                }
                _ => None,
            })
            .collect();
        let expected = if crit == 0 {
            &["Eureka", "Preparation"][..]
        } else {
            &["Eureka", "Preparation", "Eureka"][..]
        };
        assert_eq!(settled, expected);
        assert_eq!(
            managers.eureka.get(10, EUREKA_RESOURCE_ID).current,
            expected_eureka
        );
    }
}

#[test]
fn after_hit_passive_uses_the_active_skills_successful_buff_additions() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![200],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(4150001),
                    from_uid: Some(10),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2, -3]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    for (args, expected) in [
        (vec![4150001], &[(20, 2, 3), (20, 3, 4), (20, 4, 5)][..]),
        (vec![4150001, 1], &[(20, 2, 3), (20, 3, 4), (20, 4, 5)][..]),
    ] {
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut passive_slot = SkillEffectSlot::new(
            ParsedBehavior::new(60059, "AddBurnBySkillAddBurnCount", args),
            TargetRequest::self_only(),
        );
        passive_slot.conditions = vec![ParsedCondition {
            opcode: 210,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::SkillActionAfterHit),
            raw_args: Vec::new(),
        }];
        passive_slot.compiled_route =
            ConditionRoute::compile(&passive_slot.conditions, Default::default());
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 100,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::from_spec(
                    BehaviorSpec::new(1, "AddBuff"),
                    vec![4150001],
                    Vec::new(),
                ),
                TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            )],
        });
        catalog.insert(ParsedSkillEffect {
            skill_id: 200,
            slots: vec![passive_slot],
        });

        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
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

        let changes = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::BuffChanged(change)
                    if change.target_uid == 10 && change.buff_id == 4150001 =>
                {
                    Some((change.buff_uid, change.before_amount, change.after_amount))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(changes, expected);
        assert_eq!(managers.buff.max_id_or_type_layer(10, 4150001), 5);
        assert!(managers.buff.has_buff_id(-1, 4150001));
        assert!(managers.buff.has_buff_id(-2, 4150001));
        assert!(managers.buff.has_buff_id(-3, 4150001));
    }
}

#[test]
fn eureka_reaction_frame_stays_owned_by_the_subscriber() {
    let event = BattleEvent::EurekaChanged(crate::engine::event::payload::EurekaChangeEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "SpendEureka"),
        },
        source_uid: 10,
        target_uid: 20,
        power_id: EUREKA_RESOURCE_ID,
        before: 3,
        requested_delta: -2,
        applied_delta: -2,
        after: 1,
        overflow: 0,
    });

    assert_eq!(
        reaction_skill_target(
            &TargetPool::default(),
            &event,
            99,
            crate::engine::skill::condition::registry::ReactionFrameTarget::Owner,
            None,
        ),
        Some(99)
    );
}

#[test]
fn event_emitted_skill_starts_a_fresh_cast_with_its_explicit_target() {
    crate::test_support::init_config();
    let entity = |uid, model_id, position, career, current_hp, max_hp| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        position: Some(position),
        career: Some(career),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(max_hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let facade = |uid| BuffInfo {
        uid: Some(uid),
        buff_id: Some(530000111),
        layer: Some(2),
        count: Some(1),
        ..Default::default()
    };
    let mut ally = entity(20, 3114, 2, 1, 100, 100);
    ally.skill_group1 = vec![31140111, 31140112, 31140113];
    ally.skill_group2 = vec![31140121, 31140122, 31140123];
    let mut pickles = entity(30, 3063, 3, 1, 100, 100);
    pickles.passive_skill = vec![30630151];
    pickles.skill_group1 = vec![30630111, 30630112, 30630113];
    pickles.skill_group2 = vec![30630121, 30630122, 30630123];
    let mut first = entity(-1, 30110801, 1, 4, 50, 100);
    first.buffs = vec![facade(101)];
    let mut second = entity(-2, 30110802, 2, 4, 100, 100);
    second.buffs = vec![facade(102)];
    let mut third = entity(-3, 30110803, 3, 4, 100, 100);
    third.buffs = vec![facade(103)];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![ally, pickles],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![first, second, third],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    run_event(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::AllyAction(ActionEvent {
            source_uid: 20,
            skill_id: 31140131,
            target_uid: -1,
            skill_slot: 3,
            is_attack: false,
            rank: 1,
            skill_type: 0,
            effect_tag: 4,
            additional_moxie: 0,
            extra_skill_kind: 0,
            assassinate: false,
            ..Default::default()
        }),
    )
    .unwrap();

    assert!(managers.buff.has_buff_id(-1, 530000111));
    assert!(!managers.buff.has_buff_id(-2, 530000111));
    assert!(!managers.buff.has_buff_id(-3, 530000111));
}
