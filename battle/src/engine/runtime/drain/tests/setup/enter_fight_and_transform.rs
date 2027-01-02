use super::*;

#[test]
fn entry_charge_applies_after_the_carrier_across_reserves_waves_and_transforms() {
    use crate::engine::event::payload::{EntityEntry, TransformEntry};
    let db = crate::test_support::game_data();
    for (passive, carrier, expected_moxie, expected_charge) in [
        (31460171, 31460141, 3, 70000),
        (31460174, 31460141, 5, 70000),
        (31460172, 31460142, 5, 85000),
        (31460173, 31460143, 5, 100000),
    ] {
        for skills in [vec![passive, carrier], vec![carrier, passive]] {
            let fight = Fight {
                version: Some(7),
                attacker: Some(FightTeam {
                    entitys: vec![FightEntityInfo {
                        uid: Some(13),
                        model_id: Some(3146),
                        team_type: Some(1),
                        entity_type: Some(1),
                        position: Some(2),
                        current_hp: Some(1000),
                        ex_point: Some(0),
                        ex_point_max: Some(5),
                        passive_skill: skills,
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            };
            let catalog = SkillEffectCatalog::from_fight(db, &fight);
            let pool = TargetPool::from_fight(&fight);
            for event in [
                BattleEvent::EntityEntered {
                    target_uid: 13,
                    entry: EntityEntry::Reserve,
                },
                BattleEvent::EntityEntered {
                    target_uid: 13,
                    entry: EntityEntry::Wave,
                },
                BattleEvent::EntityTransformed {
                    target_uid: 13,
                    entry: TransformEntry::Sibling,
                },
                BattleEvent::EntityTransformed {
                    target_uid: 13,
                    entry: TransformEntry::WithinTransform,
                },
            ] {
                let mut managers = BattleManagers::seeded(&fight);
                let result = crate::engine::runtime::drain::run_owner_event(
                    &mut managers,
                    &pool,
                    &catalog,
                    &mut RoundDeterminism::with_seed(421),
                    TargetContext {
                        current_round: 2,
                        ..Default::default()
                    },
                    event.clone(),
                    &[13],
                )
                .unwrap();
                let carriers: Vec<_> = managers
                    .buff
                    .active_for(13)
                    .filter(|buff| buff.buff_id == Some(carrier))
                    .collect();
                assert_eq!(carriers.len(), 1, "{event:?} passive {passive}");
                let charge = carriers[0]
                    .act_info
                    .iter()
                    .find(|act| act.act_id == Some(1139))
                    .unwrap();
                assert_eq!(
                    charge.param,
                    [expected_charge],
                    "{event:?} passive {passive}"
                );
                assert_eq!(managers.ex_point.get(13), expected_moxie);
                let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
                let mut effects = Vec::new();
                crate::test_support::effects(&steps, &mut effects);
                let slot = effects
                    .iter()
                    .position(|e| e.buff.as_ref().and_then(|b| b.buff_id) == Some(carrier))
                    .unwrap();
                let deposit = effects
                    .iter()
                    .position(|e| {
                        e.buff_act_info.as_ref().is_some_and(|info| {
                            info.act_id == Some(1139) && info.param == [expected_charge]
                        })
                    })
                    .unwrap();
                assert!(slot < deposit, "{event:?} passive {passive}");
                assert_eq!(effects[deposit].reserve_id, carriers[0].uid);
            }
        }
    }
}

#[test]
fn round_start_harmonization_preserves_each_owned_passive_in_version_seven() {
    use crate::engine::runtime::determinism::ConditionRandomChoice;

    crate::test_support::init_config();
    let passive = 103377010;
    for (version, expected) in [(7, 100), (6, 50)] {
        let fight = Fight {
            version: Some(version),
            custom_data: vec![sonettobuf::CustomData {
                r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
                data: Some(
                    r#"{"career":4,"attrFinalVal":{"101":6,"102":16,"103":12,"104":4,"105":11}}"#
                        .to_owned(),
                ),
            }],
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3149),
                    entity_type: Some(1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point_type: Some(4),
                    ex_point_max: Some(100),
                    passive_skill: vec![passive, passive],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_condition_random_choices(vec![
            ConditionRandomChoice {
                skill_id: passive,
                source_uid: 10,
                opcode: 1022101,
                roll: 0,
            };
            2
        ]);
        run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            SetupStage::RoundStartCondition,
            101,
        )
        .unwrap();
        assert_eq!(managers.ex_point.get(10), expected, "version {version}");
    }
}

#[test]
fn version_seven_enter_fight_commits_assist_passives_before_side_rules() {
    crate::test_support::init_config();
    for version in [7, 6] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                assist_boss: Some(FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![103373154],
                    ..Default::default()
                }),
                ..Default::default()
            }),
            custom_data: vec![sonettobuf::CustomData {
                r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
                data: Some(r#"{"career":4,"attrFinalVal":{"101":5}}"#.to_owned()),
            }],
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            SetupStage::EnterFight,
            0,
        )
        .unwrap();

        let assist = managers.buff.buff_id_uid(-1, 103373157).unwrap();
        let dissonance = managers.buff.buff_id_uid(10, 108300002).unwrap();
        let attributes = managers.buff.buff_id_uid(10, 108300003).unwrap();
        assert!(dissonance < attributes);
        assert_eq!(assist < dissonance, version == 7, "version {version}");
    }
}

#[test]
fn enter_fight_preserves_owned_occurrences_and_enforces_slot_limits() {
    use crate::engine::runtime::record::FrameItem;

    crate::test_support::init_config();
    let might = 1259001;
    let capped = 1303023;
    for (version, expected) in [(7, &[might, capped, might][..]), (6, &[might, capped][..])] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    passive_skill: vec![might, capped, might, capped],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let result = run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            SetupStage::EnterFight,
            0,
        )
        .unwrap();

        assert_eq!(
            managers
                .buff
                .active_for(10)
                .filter(|buff| buff.buff_id == Some(13030231))
                .count(),
            1
        );

        let [FrameItem::Child(entity)] = result.frames[0].items.as_slice() else {
            panic!("setup should have an entity frame");
        };
        let skill_ids = entity
            .items
            .iter()
            .filter_map(|item| {
                let FrameItem::Child(frame) = item else { return None };
                let FrameOwner::Skill { skill_id, .. } = frame.owner else { return None };
                frame.items.iter().any(|item| match item {
                        FrameItem::Change(change) => matches!(change.as_ref(), BattleChange::Buff(result) if result.change.added.is_some()),
                    _ => false,
                }).then_some(skill_id)
            })
            .collect::<Vec<_>>();
        assert_eq!(skill_ids, expected, "version {version}");
    }
}

#[test]
fn compiled_setup_schedule_owns_stage_order() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(0),
                passive_skill: vec![100],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 5,
        type_name: "EnterFight".to_owned(),
        kind: ParsedConditionKind::Lifecycle(LifecycleMode::EnterFight),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut battle_start = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![2], Vec::new()),
        TargetRequest::self_only(),
    );
    battle_start.conditions = vec![ParsedCondition {
        opcode: 5021,
        type_name: "EnterFight".to_owned(),
        kind: ParsedConditionKind::Lifecycle(LifecycleMode::BattleStart),
        raw_args: Vec::new(),
    }];
    battle_start.compiled_route =
        ConditionRoute::compile(&battle_start.conditions, Default::default());

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot, battle_start],
    });

    let result = run_setup_schedule(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        crate::engine::runtime::schedule::START,
        SetupScope::default(),
    )
    .unwrap();

    assert!(matches!(
        result.outcomes.as_slice(),
        [
            RuleOutcome::ExPoint(crate::engine::manager::ex_point::ExPointChanges::Value {
                change: battle_start,
                ..
            }),
            RuleOutcome::ExPoint(crate::engine::manager::ex_point::ExPointChanges::Value {
                change: enter_fight,
                ..
            })
        ] if battle_start.applied_delta == 2 && enter_fight.applied_delta == 1
    ));
    assert!(
        result
            .frames
            .iter()
            .all(|frame| matches!(frame.owner, FrameOwner::SetupSide(SetupSide::Attacker)))
    );
    for frame in &result.frames {
        let [crate::engine::runtime::record::FrameItem::Child(entity)] = frame.items.as_slice()
        else {
            panic!("setup stage should contain one entity frame")
        };
        assert!(matches!(
            entity.owner,
            FrameOwner::SetupEntity { owner_uid: 10 }
        ));
        assert!(matches!(
            entity.items.as_slice(),
            [crate::engine::runtime::record::FrameItem::Child(skill)]
                if matches!(skill.owner, FrameOwner::Skill { source_uid: 10, skill_id: 100, .. })
        ));
    }
}

#[test]
fn progress_init_new_commits_during_enter_fight() {
    crate::test_support::init_config();
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-99999),
                team_type: Some(2),
                current_hp: Some(1),
                passive_skill: vec![119381117],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(
            BehaviorSpec::new(100015, "ProgressInitNew"),
            vec![0, 100, 10, 8],
            vec!["0".into(), "100".into(), "10".into(), "8".into()],
        ),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 5,
        type_name: "EnterFight".to_owned(),
        kind: ParsedConditionKind::Lifecycle(LifecycleMode::EnterFight),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 119381117,
        slots: vec![slot],
    });

    let result = run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::EnterFight,
        0,
    )
    .unwrap();

    assert!(matches!(
        result.outcomes.as_slice(),
        [RuleOutcome::FightProgress(change)]
            if change.state.id == 8
                && change.state.max == 100
                && change.state.value == 0
                && change.state.show_id == 10
                && change.state.skill_id == 119381117
    ));
    assert_eq!(managers.fight_progress.get(8).unwrap().skill_id, 119381117);
    managers.sync_entities(&mut fight);
    assert_eq!(
        fight.progress_list,
        vec![managers.fight_progress.get(8).unwrap().into()]
    );
}

#[test]
fn event_required_behavior_does_not_run_from_its_configured_setup_route() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![115380001],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    let result = run_skill_setup_schedule(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &[(SetupStage::RoundStart, 1)],
        None,
        SetupFrameContainer::Standalone,
    )
    .unwrap();

    assert!(result.outcomes.is_empty());
}

#[test]
fn only_enter_fight_repeats_and_linked_aliases_share_the_first_frame() {
    use crate::engine::runtime::record::FrameItem;

    crate::test_support::init_config();
    let linked_skill = 434425;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ex_point: Some(0),
                passive_skill: vec![linked_skill, linked_skill],
                buffs: vec![BuffInfo {
                    buff_id: Some(434435),
                    uid: Some(2),
                    from_uid: Some(10),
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
    let slot = |opcode, type_name: &str, args: &[String], amount| {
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
            type_name: type_name.to_owned(),
            kind: crate::engine::skill::condition::registry::parse(opcode, type_name, args)
                .expect("test condition is registered"),
            raw_args: args.to_vec(),
        }];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        slot
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: linked_skill,
        slots: vec![
            slot(5, "EnterFight", &[], 1),
            slot(57002, "NoBuffId", &["999".into()], 2),
        ],
    });

    let result = run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::EnterFight,
        0,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 4);
    let [FrameItem::Child(entity)] = result.frames[0].items.as_slice() else {
        panic!("setup stage should contain one entity frame")
    };
    let [FrameItem::Child(first), FrameItem::Child(second)] = entity.items.as_slice() else {
        panic!("only the two owned occurrences should have activation frames")
    };
    for (frame, count) in [(first, 2), (second, 1)] {
        assert!(
            matches!(frame.owner, FrameOwner::Skill { skill_id, .. } if skill_id == linked_skill)
        );
        assert_eq!(
            frame
                .items
                .iter()
                .filter(|item| matches!(item, FrameItem::Change(_)))
                .count(),
            count
        );
    }
}

#[test]
fn transform_commit_publishes_the_exact_enter_fight_route() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(30111001),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                ex_point: Some(0),
                attr: Some(HeroAttribute {
                    hp: Some(100),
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
    let transformed =
        crate::engine::fight::defender::Defender::test_monster(30111005, -1, 1, 2).unwrap();
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        transformed.passive_skill,
        std::iter::empty(),
    );

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Entity(
            crate::engine::manager::entity::EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(40006, "MonsterChange"),
                },
                source_uid: -1,
                target_uid: -1,
                operation: crate::engine::manager::entity::EntityOperation::Transform {
                    model_id: 30111005,
                    parameters: [1000, 0],
                },
            },
        ))],
    )
    .unwrap();

    assert!(managers.buff.has_buff_id(-1, 530000417));
    assert!(result.events.contains(&BattleEvent::EntityTransformed {
        target_uid: -1,
        entry: crate::engine::event::payload::TransformEntry::Sibling,
    }));
    fn ordered_changes<'a>(
        frame: &'a crate::engine::runtime::record::SemanticFrame,
        changes: &mut Vec<&'a BattleChange>,
    ) {
        for item in &frame.items {
            match item {
                crate::engine::runtime::record::FrameItem::Change(change) => changes.push(change),
                crate::engine::runtime::record::FrameItem::Child(child) => {
                    ordered_changes(child, changes)
                }
                crate::engine::runtime::record::FrameItem::Cue(_) => {}
            }
        }
    }
    let mut changes = Vec::new();
    for frame in &result.frames {
        ordered_changes(frame, &mut changes);
    }
    let transform_index = changes
        .iter()
        .position(|change| matches!(change, BattleChange::Entity(_)))
        .unwrap();
    let reactivated_index = changes
        .iter()
        .position(|change| {
            matches!(change, BattleChange::Buff(buff) if buff.change.added.as_ref()
                .is_some_and(|grant| grant.buff.buff_id == Some(530000417)))
        })
        .unwrap();
    assert!(transform_index < reactivated_index);
}

#[test]
fn transform_retires_held_casts_from_replaced_passives() {
    crate::test_support::init_config();
    let mut target =
        crate::engine::fight::defender::Defender::test_monster(119382110, -1, 1, 2).unwrap();
    target.current_hp = Some(1);
    let fight = Fight {
        battle_id: Some(119382110),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    attack: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target.clone()],
            ..Default::default()
        }),
        progress_list: vec![sonettobuf::FightProgressInfo {
            id: Some(8),
            max: Some(100),
            value: Some(100),
            show_id: Some(10),
            skill_id: Some(119381117),
        }],
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        target.passive_skill.into_iter().chain([119381117]),
        std::iter::empty(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(200, 1_000);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(-1);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 119382110,
            ..Default::default()
        },
        [RuleOp::Skill(attack)],
    )
    .unwrap();

    assert_eq!(managers.entity.model_id(-1), Some(119383111));
    assert!(!result.events.iter().any(
        |event| matches!(event, BattleEvent::SkillAction(action) if action.skill_id == 119381116)
    ));
}
