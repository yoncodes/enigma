use super::*;

#[test]
fn reactive_skill_frame_finishes_its_commands_before_sibling_reactions() {
    crate::test_support::init_config();
    const ACTIVE: i32 = 100;
    const REACTIVE: i32 = 101;
    const OTHER_EX_OBSERVER: i32 = 102;
    const AFTER_BUFF_OBSERVER: i32 = 103;
    const ADVANCEMENT: i32 = 30860131;
    const DYNAMO: i32 = 90071;

    let compile = |condition: &str, behavior: ParsedBehavior, target: TargetRequest| {
        let mut slot = SkillEffectSlot::new(behavior, target);
        slot.condition_target = TargetRequest::self_only();
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), condition);
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTIVE,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(20002, "AddExPoint", vec![1]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: REACTIVE,
        slots: vec![
            compile(
                "579018#1#0",
                ParsedBehavior::new(1, "AddBuff", vec![ADVANCEMENT]),
                TargetRequest::self_only(),
            ),
            compile(
                "579018#1#0",
                ParsedBehavior::new(20002, "AddExPoint", vec![1]),
                TargetRequest {
                    code: 102,
                    raw: Vec::new(),
                },
            ),
        ],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: OTHER_EX_OBSERVER,
        slots: vec![compile(
            "579018#1#0",
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 2]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: AFTER_BUFF_OBSERVER,
        slots: vec![compile(
            &format!("19004#{ADVANCEMENT}"),
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 3]),
            TargetRequest {
                code: 102,
                raw: Vec::new(),
            },
        )],
    });

    let entity = |uid, passives: &[i32]| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ex_point: Some(0),
        passive_skill: passives.to_vec(),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, &[REACTIVE, AFTER_BUFF_OBSERVER]),
                entity(11, &[OTHER_EX_OBSERVER]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SkillRequest {
            source_uid: 10,
            skill_id: ACTIVE,
        }
        .into(),
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let [action] = steps.as_slice() else {
        panic!("expected one active skill step");
    };
    let reactive = action
        .act_effect
        .iter()
        .find_map(|effect| effect.fight_step.as_ref())
        .expect("reactive skill step inside active action");
    assert_eq!(reactive.act_id, Some(REACTIVE));
    assert!(
        reactive
            .act_effect
            .iter()
            .all(|effect| effect.fight_step.is_none()),
        "reactive skill frame must finish without nested secondary fight steps: {:?}",
        reactive.act_effect
    );

    let child_skills = action
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
        .collect::<Vec<_>>();
    assert_eq!(
        child_skills,
        vec![REACTIVE, AFTER_BUFF_OBSERVER, OTHER_EX_OBSERVER]
    );
    let ex_pos = action
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
                && effect.target_id == Some(10)
        })
        .expect("active BeforePublish reaction still precedes active AddExPoint");
    let first_child_pos = action
        .act_effect
        .iter()
        .position(|effect| effect.fight_step.is_some())
        .unwrap();
    assert!(first_child_pos < ex_pos);
}

#[test]
fn reactive_skill_frame_runs_intra_frame_buff_acts_before_next_command() {
    crate::test_support::init_config();
    const ACTIVE: i32 = 100;
    const REACTIVE: i32 = 101;
    const SIBLING_OBSERVER: i32 = 102;
    const TRIGGER_BUFF: i32 = 30860131;
    const THIRST_FOR_GLORY: i32 = 103374114;
    const SURGE_EX_MAX: i32 = 31320116;
    const DYNAMO: i32 = 90071;

    let compile = |condition: &str, behavior: ParsedBehavior, target: TargetRequest| {
        let mut slot = SkillEffectSlot::new(behavior, target);
        slot.condition_target = TargetRequest::self_only();
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), condition);
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTIVE,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![TRIGGER_BUFF]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: REACTIVE,
        slots: vec![
            compile(
                &format!("10#{TRIGGER_BUFF}"),
                ParsedBehavior::new(1, "AddBuff", vec![THIRST_FOR_GLORY]),
                TargetRequest::self_only(),
            ),
            compile(
                &format!("10#{TRIGGER_BUFF}"),
                ParsedBehavior::new(1, "AddBuff", vec![SURGE_EX_MAX]),
                TargetRequest::self_only(),
            ),
            compile(
                &format!("10#{TRIGGER_BUFF}"),
                ParsedBehavior::new(20002, "AddExPoint", vec![3]),
                TargetRequest::self_only(),
            ),
        ],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: SIBLING_OBSERVER,
        slots: vec![compile(
            &format!("10#{THIRST_FOR_GLORY}"),
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 2]),
            TargetRequest {
                code: 102,
                raw: Vec::new(),
            },
        )],
    });

    let entity = |uid, ex_point, passives: &[i32]| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1000),
        ex_point: Some(ex_point),
        ex_point_max: Some(5),
        attr: Some(HeroAttribute {
            hp: Some(1000),
            ..Default::default()
        }),
        passive_skill: passives.to_vec(),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 5, &[REACTIVE, SIBLING_OBSERVER]),
                entity(11, 0, &[]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SkillRequest {
            source_uid: 10,
            skill_id: ACTIVE,
        }
        .into(),
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();

    // AfterPublish ExPointMaxAdd (+5) from Behavior 2 must run before Behavior 3's AddExPoint (+3).
    assert_eq!(managers.ex_point.get(10), 8);

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let [action] = steps.as_slice() else {
        panic!("expected one active skill step");
    };
    let child_skills = action
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
        .collect::<Vec<_>>();
    assert_eq!(child_skills, vec![REACTIVE, SIBLING_OBSERVER]);

    let reactive = action
        .act_effect
        .iter()
        .find_map(|effect| effect.fight_step.as_ref())
        .expect("reactive skill step inside active action");
    assert_eq!(reactive.act_id, Some(REACTIVE));
    assert!(
        reactive
            .act_effect
            .iter()
            .all(|effect| effect.fight_step.is_none()),
        "reactive skill frame must not nest sibling skill fight steps: {:?}",
        reactive.act_effect
    );

    let effect_type = |kind: sonettobuf::effect_type_enum::EffectType| Some(kind as i32);
    let max_hp_pos = reactive
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type == effect_type(sonettobuf::effect_type_enum::EffectType::Maxhpchange)
        })
        .expect("BeforePublish Attr(Hp) max-hp change inside reactive skill frame");
    let buff_add_pos = reactive
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type == effect_type(sonettobuf::effect_type_enum::EffectType::Buffadd)
                && effect.effect_num == Some(THIRST_FOR_GLORY)
        })
        .expect("BuffAdd inside reactive skill frame");
    assert!(
        max_hp_pos < buff_add_pos,
        "BeforePublish Attr(Hp) must precede BuffAdd inside the reactive skill frame"
    );
}

#[test]
fn after_action_threshold_skill_waits_for_held_direct_use_skill() {
    crate::test_support::init_config();
    const ACTIVE_WITH_HELD: i32 = 100;
    const HELD_CAST: i32 = 101;
    const LOOP_CHAIN_GAIN: i32 = 102;
    const THRESHOLD_CONSUMER: i32 = 103;
    const ACTIVE_NO_HELD: i32 = 104;
    const CONSUMED_SKILL: i32 = 105;
    const LOOP_CHAIN: i32 = 31430155;
    const DYNAMO: i32 = 90071;

    let compile = |condition: &str,
                   condition_target: TargetRequest,
                   behavior: ParsedBehavior,
                   target: TargetRequest,
                   limit: i32| {
        let mut slot = SkillEffectSlot::new(behavior, target);
        slot.condition_target = condition_target;
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), condition);
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot.limit = limit;
        slot
    };

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTIVE_WITH_HELD,
        slots: vec![
            SkillEffectSlot::new(
                ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 2]),
                TargetRequest::self_only(),
            ),
            compile(
                "402",
                TargetRequest::self_only(),
                ParsedBehavior::new(50008, "DirectUseSkill", vec![HELD_CAST]),
                TargetRequest::self_only(),
                0,
            ),
        ],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTIVE_NO_HELD,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 2]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: HELD_CAST,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 3]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: CONSUMED_SKILL,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 4]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: LOOP_CHAIN_GAIN,
        slots: vec![compile(
            "502212#0",
            TargetRequest {
                code: 101,
                raw: Vec::new(),
            },
            ParsedBehavior::new(1, "AddBuff", vec![LOOP_CHAIN, 5]),
            TargetRequest::self_only(),
            1,
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: THRESHOLD_CONSUMER,
        slots: vec![compile(
            &format!("535215#{LOOP_CHAIN}#5"),
            TargetRequest::self_only(),
            ParsedBehavior::new(
                60311,
                "ConsumeBuffUseSkill3",
                vec![LOOP_CHAIN, 5, CONSUMED_SKILL],
            ),
            TargetRequest::self_only(),
            0,
        )],
    });

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1000),
                    passive_skill: vec![THRESHOLD_CONSUMER],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(1000),
                    passive_skill: vec![LOOP_CHAIN_GAIN],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);

    let run = |skill_id| {
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation: crate::engine::skill::action::SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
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
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let [action] = steps.as_slice() else {
            panic!("expected one active skill step");
        };
        let mut flattened = Vec::new();
        for effect in &action.act_effect {
            if let Some(step) = effect.fight_step.as_ref() {
                if let Some(id) = step.act_id {
                    flattened.push(id);
                }
                for nested in &step.act_effect {
                    if let Some(id) = nested.fight_step.as_ref().and_then(|step| step.act_id) {
                        flattened.push(id);
                    }
                }
            }
        }
        (managers, flattened)
    };

    let (managers_held, steps_held) = run(ACTIVE_WITH_HELD);
    let gain_pos = steps_held
        .iter()
        .position(|&id| id == LOOP_CHAIN_GAIN)
        .expect("Loop Chain gain step");
    let held_pos = steps_held
        .iter()
        .position(|&id| id == HELD_CAST)
        .expect("held DirectUseSkill step");
    let consumer_pos = steps_held
        .iter()
        .position(|&id| id == THRESHOLD_CONSUMER)
        .expect("AfterAction threshold consumer step");
    assert!(
        gain_pos < held_pos && held_pos < consumer_pos,
        "535215 must wait until held DirectUseSkill finishes: {steps_held:?}"
    );
    assert_eq!(managers_held.buff.max_id_or_type_layer(10, LOOP_CHAIN), 0);

    let (managers_plain, steps_plain) = run(ACTIVE_NO_HELD);
    assert_eq!(
        steps_plain,
        vec![LOOP_CHAIN_GAIN, THRESHOLD_CONSUMER, CONSUMED_SKILL]
    );
    assert_eq!(managers_plain.buff.max_id_or_type_layer(10, LOOP_CHAIN), 0);
}

#[test]
fn repeated_replace_existing_grant_allocates_distinct_uids_and_triggers_reactions() {
    crate::test_support::init_config();
    const ADVANCEMENT: i32 = 30860131;
    const DYNAMO: i32 = 90071;
    const DYNAMO_LIMIT_UP: i32 = 31430173;
    const THE_FIRST_PUSH: i32 = 30864156;
    const ACTION: i32 = 9101;
    let mut grant_slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![DYNAMO, 40]),
        TargetRequest::self_only(),
    );
    grant_slot.condition_target = TargetRequest::self_only();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3086),
                current_hp: Some(1_000),
                passive_skill: vec![THE_FIRST_PUSH],
                buffs: vec![
                    BuffInfo {
                        uid: Some(100),
                        buff_id: Some(ADVANCEMENT),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(101),
                        buff_id: Some(DYNAMO_LIMIT_UP),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: ACTION,
        slots: vec![grant_slot],
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SkillRequest {
            source_uid: 10,
            skill_id: ACTION,
        }
        .into(),
        crate::engine::skill::action::SkillModifiers::default(),
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let [action] = steps.as_slice() else {
        panic!("expected one active skill step");
    };
    let push_steps = action
        .act_effect
        .iter()
        .filter_map(|effect| {
            effect
                .fight_step
                .as_ref()
                .filter(|step| step.act_id == Some(THE_FIRST_PUSH))
        })
        .collect::<Vec<_>>();
    assert_eq!(push_steps.len(), 3, "push_steps={push_steps:#?}");

    let buff_del_type = sonettobuf::effect_type_enum::EffectType::Buffdel as i32;
    let buff_add_type = sonettobuf::effect_type_enum::EffectType::Buffadd as i32;
    let notify_type = sonettobuf::effect_type_enum::EffectType::Notifyupgradehero as i32;

    let first_effects = &push_steps[0].act_effect;
    assert_eq!(
        first_effects
            .iter()
            .filter(|effect| effect.effect_type == Some(buff_del_type))
            .count(),
        2
    );
    let added = first_effects
        .iter()
        .filter(|effect| effect.effect_type == Some(buff_add_type))
        .collect::<Vec<_>>();
    assert_eq!(added.len(), 2);
    for effect in &added {
        let buff = effect.buff.as_ref().unwrap();
        assert_eq!(buff.buff_id, Some(ADVANCEMENT));
        assert_eq!(buff.layer.unwrap_or_default(), 0);
    }
    let first_uid = added[0].buff.as_ref().unwrap().uid.unwrap();
    let second_uid = added[1].buff.as_ref().unwrap().uid.unwrap();
    assert_eq!(second_uid, first_uid + 1);
    assert_eq!(
        first_effects
            .iter()
            .filter(|effect| effect.effect_type == Some(notify_type))
            .count(),
        1
    );
    for sibling in &push_steps[1..] {
        assert_eq!(sibling.act_effect.len(), 1);
        assert_eq!(sibling.act_effect[0].effect_type, Some(notify_type));
    }
}

#[test]
fn reactive_skill_flushes_sibling_reactions_before_child_skill() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_roots(db, [306601111, 306601941, 434735], []);
    let run_case = |passives_ally: &[i32]| {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        team_type: Some(1),
                        model_id: Some(3066),
                        career: Some(2),
                        current_hp: Some(10_000),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            attack: Some(2_000),
                            technic: Some(5_000),
                            ..Default::default()
                        }),
                        power_infos: vec![sonettobuf::PowerInfo {
                            power_id: Some(1),
                            num: Some(5),
                            max: Some(10),
                        }],
                        passive_skill: vec![306601941],
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        team_type: Some(1),
                        model_id: Some(3117),
                        career: Some(2),
                        current_hp: Some(10_000),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            ..Default::default()
                        }),
                        passive_skill: passives_ally.to_vec(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    model_id: Some(1),
                    career: Some(2),
                    current_hp: Some(1_000_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000_000),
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
        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: 306601111,
        });
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        let result = crate::engine::runtime::drain::run_round_action(
            crate::engine::runtime::drain::BattleAccess::new(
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
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        (managers, steps)
    };

    let (_, baseline_steps) = run_case(&[]);
    let (managers, steps) = run_case(&[434735]);
    assert_eq!(managers.buff.buff_id_amount(10, 434725), 5);

    let formula_damage = |steps: &[sonettobuf::FightStep]| -> i32 {
        steps[0]
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find(|step| step.act_id == Some(306601941))
            .unwrap()
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find(|step| step.act_id == Some(306601841))
            .unwrap()
            .act_effect
            .iter()
            .find_map(|effect| {
                (effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Crit as i32))
                    .then_some(effect.effect_num)
                    .flatten()
            })
            .unwrap()
    };
    assert!(formula_damage(&steps) > formula_damage(&baseline_steps));

    let child_skills = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
        .collect::<Vec<_>>();
    assert_eq!(child_skills, vec![306601941, 434735]);
}

#[test]
fn ally_action_212_reactions_run_before_late_ally_action_power_compare() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_roots(db, [306601211, 306601941, 31170141], []);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    model_id: Some(3066),
                    career: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(2_000),
                        technic: Some(5_000),
                        ..Default::default()
                    }),
                    power_infos: vec![sonettobuf::PowerInfo {
                        power_id: Some(1),
                        num: Some(5),
                        max: Some(10),
                    }],
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(900),
                        buff_id: Some(306601611),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    passive_skill: vec![306601941],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    position: Some(2),
                    model_id: Some(3117),
                    career: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    power_infos: vec![sonettobuf::PowerInfo {
                        power_id: Some(1),
                        num: Some(0),
                        max: Some(5),
                    }],
                    passive_skill: vec![31170141],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(2),
                    model_id: Some(1),
                    career: Some(2),
                    current_hp: Some(1_000_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: 306601211,
    });
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
    let result = crate::engine::runtime::drain::run_round_action(
        crate::engine::runtime::drain::BattleAccess::new(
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
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let child_skills = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref()?.act_id)
        .collect::<Vec<_>>();
    assert_eq!(child_skills, vec![31170141, 306601941]);
}

#[test]
fn reactive_skill_buff_id_add_sibling_allocates_uid_before_remaining_burn_refreshes() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_roots(db, [30940111, 30940141, 30940161], []);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                model_id: Some(3094),
                career: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![30940141, 30940161],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                model_id: Some(1),
                career: Some(1),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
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
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: 30940111,
    });
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
    let result = crate::engine::runtime::drain::run_round_action(
        crate::engine::runtime::drain::BattleAccess::new(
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

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let child_steps = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect::<Vec<_>>();
    let burn_return = child_steps
        .iter()
        .find(|step| step.act_id == Some(30940141))
        .expect("30940141 reactive Burn return step");
    let immunity = child_steps
        .iter()
        .find(|step| step.act_id == Some(30940161))
        .expect("30940161 sibling BuffIdAdd step");
    let burn_return_pos = child_steps
        .iter()
        .position(|step| step.act_id == Some(30940141))
        .unwrap();
    let immunity_pos = child_steps
        .iter()
        .position(|step| step.act_id == Some(30940161))
        .unwrap();
    assert!(
        burn_return_pos < immunity_pos,
        "30940161 must project as a sibling after 30940141"
    );

    let buff_add_type = sonettobuf::effect_type_enum::EffectType::Buffadd as i32;
    let buff_update_type = sonettobuf::effect_type_enum::EffectType::Buffupdate as i32;
    let burn_add_uid = burn_return
        .act_effect
        .iter()
        .find(|effect| {
            effect.effect_type == Some(buff_add_type)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(4150001)
        })
        .and_then(|effect| effect.buff.as_ref()?.uid)
        .expect("first 4150001 Burn BUFFADD uid");
    let burn_update_count = burn_return
        .act_effect
        .iter()
        .filter(|effect| {
            effect.effect_type == Some(buff_update_type)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(4150001)
        })
        .count();
    assert!(
        burn_update_count >= 1,
        "expected at least one Burn BUFFUPDATE refresh in 30940141"
    );
    let immunity_uid = immunity
        .act_effect
        .iter()
        .find(|effect| {
            effect.effect_type == Some(buff_add_type)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(30940201)
        })
        .and_then(|effect| effect.buff.as_ref()?.uid)
        .expect("30940201 immunity BUFFADD uid");
    assert_eq!(
        immunity_uid,
        burn_add_uid + 2,
        "30940201 must allocate right after the first Burn BUFFADD + pre-grant reservation, before the remaining {burn_update_count} Burn refreshes"
    );
}
