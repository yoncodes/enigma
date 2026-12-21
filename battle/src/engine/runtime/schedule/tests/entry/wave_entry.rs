use super::*;

#[test]
fn wave_entry_event_and_setup_each_own_their_stage() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-3),
                    current_hp: Some(100),
                    passive_skill: vec![2531, 2370, 521300001, 6150040, 40, 50],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    current_hp: Some(100),
                    passive_skill: vec![521300001],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut entry_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    entry_slot.conditions = vec![ParsedCondition {
        opcode: 55,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::EnterBattle),
        raw_args: Vec::new(),
    }];
    entry_slot.compiled_route = ConditionRoute::compile(&entry_slot.conditions, Default::default());
    let mut alternative = SkillEffectSlot::new(
        ParsedBehavior::new(20002, "AddExPoint", vec![2]),
        TargetRequest::self_only(),
    );
    alternative.conditions = crate::engine::skill::condition::parse_conditions(
        config::configs::get(),
        "5&19012#4130045|5021",
    );
    alternative.compiled_route =
        ConditionRoute::compile(&alternative.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![entry_slot, alternative],
    });
    let mut early_round_slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    early_round_slot.conditions = vec![ParsedCondition {
        opcode: 727100,
        type_name: "RoundAfter".to_owned(),
        kind: ParsedConditionKind::RoundInterval {
            start_round: 0,
            period: 1,
        },
        raw_args: Vec::new(),
    }];
    early_round_slot.compiled_route =
        ConditionRoute::compile(&early_round_slot.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 50,
        slots: vec![early_round_slot],
    });

    fn collect_act_ids(step: &sonettobuf::FightStep, ids: &mut Vec<i32>) {
        if let Some(skill_id) = step.act_id.filter(|skill_id| *skill_id > 0) {
            ids.push(skill_id);
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            collect_act_ids(child, ids);
        }
    }

    let wave = run_wave_entry(crate::engine::manager::wave::WaveAdvanced {
        wave: 2,
        entering_uids: vec![-3],
        fight: fight.clone(),
    })
    .unwrap();
    let mut wave_act_ids = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&wave.frames).unwrap() {
        collect_act_ids(&step, &mut wave_act_ids);
    }
    assert!(wave_act_ids.is_empty());

    let result = run_wave_entry_setup(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[-3],
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let mut act_ids = Vec::new();
    for step in &steps {
        collect_act_ids(step, &mut act_ids);
    }
    assert_eq!(steps.len(), 1);
    assert_eq!(act_ids, vec![2531, 2370, 521300001, 6150040, 40, 50]);
    assert!(managers.buff.has_active_buff_id(-3, 4130045));
    assert_eq!(managers.ex_point.get(-3), 4);
    let [phase] = result.frames.as_slice() else {
        panic!("entry setup owns one phase frame")
    };
    assert!(matches!(
        phase.owner,
        FrameOwner::RoundPhase(RoundPhase::EntityEntrySetup)
    ));
    let event_frames = phase
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(frame) if matches!(frame.owner, FrameOwner::EventRule) => {
                Some(frame.as_ref())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let [event_frame] = event_frames.as_slice() else {
        panic!("entry setup owns one event frame")
    };
    assert!(matches!(
        event_frame.trigger,
        FrameTrigger::Event(BattleEvent::EntityEntered {
            target_uid: -3,
            entry: EntityEntry::Wave,
        })
    ));
    let event_skills = event_frame
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(frame) => match frame.owner {
                FrameOwner::Skill {
                    source_uid,
                    skill_id,
                    target_uid,
                    ..
                } => Some((source_uid, skill_id, target_uid)),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        event_skills,
        vec![
            (-3, 2531, Some(-3)),
            (-3, 2370, Some(-3)),
            (-3, 521300001, Some(-3)),
            (-3, 6150040, Some(-3)),
            (-3, 40, Some(-3))
        ]
    );
    assert!(managers.buff.has_active_buff_id(-3, 25241));
    assert!(managers.buff.has_active_buff_id(-3, 2137001));
    assert!(managers.buff.has_active_buff_id(-3, 521000611));
    assert!(!managers.buff.has_active_buff_id(-4, 521000611));

    let (slot_index, slot) = catalog
        .get(521300001)
        .unwrap()
        .slots
        .iter()
        .enumerate()
        .find(|(_, slot)| slot.behavior.slot == 9)
        .unwrap();
    assert_eq!(slot.behavior.args, [521000611]);
    assert_eq!(
        result.events.iter().filter(|event| {
            matches!(event, BattleEvent::BuffAdded(change) if change.target_uid == -3 && change.buff_id == 521000611)
        }).count(),
        1,
    );
    assert_eq!(slot.limit, 1);
    let limit_owner = catalog.rule_limit_owner(521300001, slot_index);
    assert!(!managers.can_fire_rule(-3, 521300001, limit_owner, slot.limit, slot.round_limit));
    assert!(managers.can_fire_rule(-4, 521300001, limit_owner, slot.limit, slot.round_limit));
}

#[test]
fn wave_entry_round_start_condition_runs_once_before_the_first_ai_turn() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-3),
                current_hp: Some(100),
                ex_point: Some(0),
                passive_skill: vec![40, 50, 60],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    for (skill_id, opcode, amount, kind) in [
        (
            40,
            727100,
            1,
            ParsedConditionKind::RoundInterval {
                start_round: 0,
                period: 1,
            },
        ),
        (50, 101, 1, ParsedConditionKind::None(NoneMode::RoundStart)),
        (60, 102, 1, ParsedConditionKind::None(NoneMode::RoundStart)),
    ] {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(20002, "AddExPoint"),
                vec![amount],
                Vec::new(),
            ),
            TargetRequest::self_only(),
        );
        slot.conditions = vec![ParsedCondition {
            opcode,
            type_name: if opcode == 727100 {
                "RoundAfter".to_owned()
            } else {
                "None".to_owned()
            },
            kind,
            raw_args: Vec::new(),
        }];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![slot],
        });
    }
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        current_round: 2,
        ..Default::default()
    };

    let entry = run_wave_entry_setup(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        &[-3],
    )
    .unwrap();
    managers.begin_round();
    let before_ai = run_before_ai_round_start(
        BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
        2,
        &[-3],
        None,
    )
    .unwrap();

    fn act_ids(result: &DrainResult) -> Vec<i32> {
        fn collect(step: &sonettobuf::FightStep, result: &mut Vec<i32>) {
            if let Some(skill_id) = step.act_id.filter(|skill_id| *skill_id > 0) {
                result.push(skill_id);
            }
            for child in step
                .act_effect
                .iter()
                .filter_map(|effect| effect.fight_step.as_ref())
            {
                collect(child, result);
            }
        }
        let mut result_ids = Vec::new();
        for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
            collect(&step, &mut result_ids);
        }
        result_ids
    }
    assert_eq!(act_ids(&entry), vec![40]);
    assert_eq!(act_ids(&before_ai), vec![50, 60]);
    assert_eq!(managers.ex_point.get(-3), 3);
}

#[test]
fn wave_entry_resolves_configured_identity_before_the_next_action() {
    init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-7),
                    model_id: Some(151417),
                    team_type: Some(2),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    passive_skill: vec![1144003, 1144004],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-6),
                    model_id: Some(151415),
                    team_type: Some(2),
                    current_hp: Some(1),
                    buffs: [11430011, 11430031, 11430051]
                        .into_iter()
                        .map(|buff_id| BuffInfo {
                            buff_id: Some(buff_id),
                            duration: Some(1),
                            ..Default::default()
                        })
                        .collect(),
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

    run_wave_entry_setup(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 4,
            ..Default::default()
        },
        &[-7],
    )
    .unwrap();

    assert_eq!(managers.entity_snapshot(-7).unwrap().model_id, Some(151407));
}
