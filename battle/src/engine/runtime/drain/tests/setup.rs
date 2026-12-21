use super::*;

mod array_entry;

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

fn entry_halo_summon_fixture(version: i32) -> (TargetPool, BattleManagers, SkillEffectCatalog) {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(version),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(116330001),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    buff_id: Some(109320111),
                    uid: Some(1101),
                    from_uid: Some(-1),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let summoned =
        crate::engine::fight::defender::Defender::test_monster(116330100, -2, 3, 2).unwrap();
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        summoned.passive_skill,
        std::iter::empty(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60008, "Summon"),
                vec![116330100],
                vec!["116330100".to_owned()],
            ),
            TargetRequest::self_only(),
        )],
    });

    (pool, managers, catalog)
}

fn entry_halo_summon() -> SkillInvocation {
    SkillRequest {
        source_uid: -1,
        skill_id: 100,
    }
    .into()
}

#[test]
fn combatant_entry_runs_its_enter_fight_passives() {
    let (pool, mut managers, mut catalog) = entry_halo_summon_fixture(6);
    let mut passive = catalog.get(109330114).unwrap().clone();
    let mut opening = SkillEffectSlot::new(
        ParsedBehavior::new(20002, "AddExPoint", vec![2]),
        TargetRequest::self_only(),
    );
    opening.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "5021");
    opening.compiled_route = ConditionRoute::compile(&opening.conditions, Default::default());
    passive.slots.push(opening);
    catalog.insert(passive);

    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        entry_halo_summon(),
        Default::default(),
    )
    .unwrap();

    let entered_uid = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::EntityEntered { target_uid, .. } => Some(*target_uid),
            _ => None,
        })
        .expect("combatant entry event");
    assert!(managers.buff.has_buff_id(entered_uid, 109330114));
    assert_eq!(managers.ex_point.get(entered_uid), 0);
    assert_eq!(managers.buff.buff_id_amount(entered_uid, 109320111), 2);
    let skill = result
        .frames
        .iter()
        .find(|frame| matches!(frame.owner, FrameOwner::Skill { skill_id: 100, .. }))
        .expect("the active summon has a skill frame");
    assert_eq!(
        skill
            .items
            .iter()
            .filter(|item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. })))
            .count(),
        1
    );
}

#[test]
fn entry_grants_apply_to_opposing_summoned_combatant_after_halo() {
    use crate::engine::runtime::record::FrameItem;

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(315701),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    buff_id: Some(31570011),
                    uid: Some(1001),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(116330001),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    buff_id: Some(109320111),
                    uid: Some(1101),
                    from_uid: Some(-1),
                    layer: Some(2),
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
    let summoned =
        crate::engine::fight::defender::Defender::test_monster(116330100, -2, 3, 2).unwrap();
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        summoned.passive_skill,
        std::iter::empty(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60008, "Summon"),
                vec![116330100],
                vec!["116330100".to_owned()],
            ),
            TargetRequest::self_only(),
        )],
    });

    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        entry_halo_summon(),
        Default::default(),
    )
    .unwrap();

    let entered_uid = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::EntityEntered { target_uid, .. } => Some(*target_uid),
            _ => None,
        })
        .expect("summon enters");
    let grants: Vec<_> = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::BuffAdded(change) if change.target_uid == entered_uid => {
                Some((change.buff_id, change.source_uid))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        grants,
        [
            (109320106, entered_uid),
            (109330114, entered_uid),
            (109320111, -1),
            (31570012, 10),
        ]
    );
    let skill = result
        .frames
        .iter()
        .find(|frame| matches!(frame.owner, FrameOwner::Skill { skill_id: 100, .. }))
        .expect("active summon frame");
    let halo_pos = skill
        .items
        .iter()
        .position(|item| matches!(item, FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. })))
        .expect("halo entry child");
    let entry_grant_pos = skill
        .items
        .iter()
        .position(|item| matches!(item, FrameItem::Change(change) if matches!(change.as_ref(), crate::engine::runtime::change::BattleChange::Buff(buff) if buff.change.added.as_ref().is_some_and(|added| added.buff.buff_id == Some(31570012)))))
        .expect("direct 31570012 grant inside causing frame");
    assert!(halo_pos < entry_grant_pos);

    let grant_uids: Vec<_> = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::BuffAdded(change) if change.target_uid == entered_uid => {
                Some((change.buff_id, change.buff_uid))
            }
            _ => None,
        })
        .collect();
    let halo_uid = grant_uids
        .iter()
        .find_map(|(buff_id, uid)| (*buff_id == 109320111).then_some(*uid))
        .expect("halo uid");
    let entry_grant_uid = grant_uids
        .iter()
        .find_map(|(buff_id, uid)| (*buff_id == 31570012).then_some(*uid))
        .expect("AddBuffToEnter uid");
    assert_eq!(entry_grant_uid, halo_uid + 1);

    let post_entry = managers
        .buff
        .add(&managers.hp, 10, entered_uid, 109320106, 1)
        .expect("normal grant after AddBuffToEnter");
    assert_eq!(post_entry.buff.uid, Some(entry_grant_uid + 2));
}

#[test]
fn add_buff_to_enter_uses_child_uid_without_preceding_halo_and_resumes_normal_step() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    buff_id: Some(31280119),
                    uid: Some(1001),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    position: Some(0),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        buff_id: Some(109320106),
                        uid: Some(1102),
                        from_uid: Some(-2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::default();

    let result = run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityEntered {
            target_uid: -2,
            entry: crate::engine::event::payload::EntityEntry::Reserve,
        },
    )
    .unwrap();

    let added = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::BuffAdded(change)
                if change.target_uid == -2 && change.buff_id == 31280111 =>
            {
                Some(change.buff_uid)
            }
            _ => None,
        })
        .expect("31280111 entry grant");
    assert_eq!(added, 1103);

    let post_entry = managers
        .buff
        .add(&managers.hp, 10, -2, 109320106, 1)
        .expect("normal grant after reserve AddBuffToEnter");
    assert_eq!(post_entry.buff.uid, Some(1105));
}

#[test]
fn special_entry_runs_its_enter_fight_passives() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(151401),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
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
    let summoned =
        crate::engine::fight::defender::Defender::test_monster(151416, -2, 5, 2).unwrap();
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        summoned.passive_skill,
        std::iter::empty(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60056, "SummonSp2"),
                vec![151416],
                vec!["151416".to_owned()],
            ),
            TargetRequest::self_only(),
        )],
    });

    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SkillRequest {
            source_uid: -1,
            skill_id: 100,
        }
        .into(),
        Default::default(),
    )
    .unwrap();

    let entered_uid = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::EntityEntered { target_uid, .. } => Some(*target_uid),
            _ => None,
        })
        .expect("special entry event");
    assert!(managers.buff.has_buff_id(entered_uid, 11430021));
}

#[test]
fn entry_halos_share_the_event_rule_that_cast_the_summon() {
    let (pool, mut managers, catalog) = entry_halo_summon_fixture(6);
    let trigger = SkillOpTrigger::Event(BattleEvent::Kind(
        crate::engine::event::kind::EventKind::RoundEndEntitySettlement,
    ));
    let mut frames = Vec::new();
    let event_rule = push_root(&mut frames, FrameOwner::EventRule, frame_trigger(&trigger));
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Skill(entry_halo_summon()),
        trigger,
        skill_execution: None,
        frame_path: None,
        parent_path: Some(event_rule),
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);

    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    assert!(result.frames[0].items.iter().any(
        |item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::Skill { skill_id: 100, .. }))
    ));
    assert!(result.frames[0].items.iter().any(
        |item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. }))
    ));
}

#[test]
fn entry_halos_stay_in_a_nested_active_skill() {
    let (pool, mut managers, catalog) = entry_halo_summon_fixture(6);
    let mut frames = Vec::new();
    let setup = push_root(
        &mut frames,
        FrameOwner::SetupEntity { owner_uid: -1 },
        FrameTrigger::Setup {
            stage: SetupStage::EnterFight,
            priority: 0,
        },
    );
    let skill = push_child(
        &mut frames,
        &setup,
        FrameOwner::Skill {
            source_uid: -1,
            skill_id: 100,
            card_index: -1,
            target_uid: None,
        },
        FrameTrigger::Active,
    );
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Skill(entry_halo_summon()),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(skill),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);

    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    let crate::engine::runtime::record::FrameItem::Child(skill) = &result.frames[0].items[0] else {
        panic!("setup keeps the active summon skill");
    };
    assert!(skill.items.iter().any(
        |item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. }))
    ));
    assert!(!result.frames[0].items.iter().any(
        |item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. }))
    ));
}

#[test]
fn battle_start_tag_threshold_applies_the_configured_team_buff() {
    crate::test_support::init_config();
    let entity = |uid, model_id, passive_skill| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        entity_type: Some(1),
        current_hp: Some(100),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 3086, Vec::new()),
                entity(11, 3107, Vec::new()),
                entity(12, 3128, Vec::new()),
                entity(13, 3143, vec![31_430_151]),
            ],
            ..Default::default()
        }),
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
        SetupStage::BattleStart,
        0,
    )
    .unwrap();

    for uid in 10..=13 {
        assert!(
            managers
                .buff
                .active_for(uid)
                .any(|buff| buff.buff_id == Some(31_430_154)),
            "team member {uid} should receive the configured battle-tag buff"
        );
    }
}

#[test]
fn enter_fight_tag_check_applies_the_support_role_buff() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3146),
                entity_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![103_335_200],
                ..Default::default()
            }],
            ..Default::default()
        }),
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

    assert!(
        managers
            .buff
            .active_for(10)
            .any(|buff| buff.buff_id == Some(103_335_120))
    );
}

#[test]
fn grant_time_buff_acts_stay_in_the_granting_skill_frame() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![31140141],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let result = run_setup_stage(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::EnterFight,
        0,
    )
    .unwrap();

    let [crate::engine::runtime::record::FrameItem::Child(entity)] =
        result.frames[0].items.as_slice()
    else {
        panic!("expected setup entity frame")
    };
    let [crate::engine::runtime::record::FrameItem::Child(skill)] = entity.items.as_slice() else {
        panic!("expected one granting skill frame")
    };
    assert!(matches!(
        skill.owner,
        FrameOwner::Skill {
            source_uid: 10,
            skill_id: 31140141,
            ..
        }
    ));
    assert!(skill.items.iter().any(|item| matches!(
        item,
        crate::engine::runtime::record::FrameItem::Change(change)
            if matches!(change.as_ref(), BattleChange::Buff(_))
    )));
    assert!(skill.items.iter().any(|item| matches!(
        item,
        crate::engine::runtime::record::FrameItem::Change(change)
            if matches!(
                change.as_ref(),
                BattleChange::ExPoint(
                    crate::engine::manager::ex_point::ExPointChanges::Max { .. }
                )
            )
    )));
    assert!(matches!(
        skill.items.last(),
        Some(crate::engine::runtime::record::FrameItem::Change(change))
            if matches!(change.as_ref(), BattleChange::BuffFeatureMarker(marker)
                if marker.target_uid == 10
                    && marker.effect_type == sonettobuf::effect_type_enum::EffectType::None as i32)
    ));
}

#[test]
fn repeated_power_skill_interleaves_each_spend_with_its_cast() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3117),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    attack: Some(100),
                    ..Default::default()
                }),
                passive_skill: vec![311701433],
                power_infos: vec![PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(4),
                    max: Some(5),
                }],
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

    let result = run_setup_stage(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::RoundStart,
        3,
    )
    .unwrap();

    fn collect(effects: &[sonettobuf::ActEffect], sequence: &mut Vec<&'static str>) {
        for effect in effects {
            if effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Powerchange as i32)
                && effect.effect_num == Some(-2)
            {
                sequence.push("spend");
            }
            if let Some(step) = &effect.fight_step {
                if step.act_id == Some(311701210) {
                    sequence.push("cast");
                }
                collect(&step.act_effect, sequence);
            }
        }
    }

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let mut sequence = Vec::new();
    for step in &steps {
        collect(&step.act_effect, &mut sequence);
    }
    assert_eq!(sequence, ["spend", "cast", "spend", "cast"]);
}

#[test]
fn channel_round_start_casts_once_per_converted_incantation() {
    crate::test_support::init_config();
    // Returns the cards left in hand, the casts, and whether the enemy was hit.
    let run = |channel_duration: i32| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3105),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        attack: Some(100),
                        ..Default::default()
                    }),
                    skill_group1: vec![31050111, 31050112],
                    skill_group2: vec![31050121, 31050122],
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31050131),
                        from_uid: Some(10),
                        duration: Some(channel_duration),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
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
        let card = |skill_id| CardInfo {
            uid: Some(10),
            skill_id: Some(skill_id),
            ..Default::default()
        };
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![card(31050111), card(31050121)],
                draw_pile: Vec::new(),
                deck_num: 0,
            }))
            .unwrap();
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

        let result = run_buff_act_setup_stage_for_owners(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            SetupStage::RoundStart,
            2,
            &[10],
        )
        .unwrap();

        fn casts(effects: &[sonettobuf::ActEffect]) -> usize {
            effects
                .iter()
                .filter_map(|effect| effect.fight_step.as_ref())
                .map(|step| usize::from(step.act_id == Some(31050151)) + casts(&step.act_effect))
                .sum()
        }
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        (
            managers.card.hand().len(),
            steps
                .iter()
                .map(|step| casts(&step.act_effect))
                .sum::<usize>(),
            managers.hp.current(-1) < 100_000,
        )
    };

    assert_eq!(run(2), (0, 2, true));
}

#[test]
fn round_start_settlement_setup_skill_publishes_reactions_as_siblings() {
    crate::test_support::init_config();
    const PASSIVE_OWNER_SKILL: i32 = 31430172;
    const BASTION: i32 = 31430121;
    const TEAM_MITIGATION: i32 = 31430171;
    const REACTION_PASSIVE: i32 = 30864156;
    const ADVANCEMENT: i32 = 30860131;

    let hero = |uid, passive_skill: Vec<i32>, buffs: Vec<BuffInfo>| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        entity_type: Some(1),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        passive_skill,
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                hero(
                    10,
                    vec![REACTION_PASSIVE],
                    vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(ADVANCEMENT),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    }],
                ),
                hero(
                    20,
                    vec![PASSIVE_OWNER_SKILL],
                    vec![BuffInfo {
                        uid: Some(200),
                        buff_id: Some(BASTION),
                        from_uid: Some(20),
                        duration: Some(2),
                        ..Default::default()
                    }],
                ),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };

    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let result = crate::engine::runtime::drain::run_round_start_event_setup(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        &[20],
        &[],
        crate::engine::runtime::FightVersion::V7,
    )
    .unwrap();

    let side = result
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::SetupSide(crate::engine::runtime::record::SetupSide::Attacker)
            )
        })
        .expect("attacker SetupSide frame for round-start settlement");
    let child_skills = side
        .items
        .iter()
        .filter_map(|item| match item {
            crate::engine::runtime::record::FrameItem::Child(child) => match child.owner {
                FrameOwner::Skill { skill_id, .. } => Some((skill_id, child)),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        child_skills
            .iter()
            .map(|(skill_id, _)| *skill_id)
            .collect::<Vec<_>>(),
        vec![PASSIVE_OWNER_SKILL, REACTION_PASSIVE, REACTION_PASSIVE]
    );
    let setup_skill = child_skills[0].1;
    assert!(
        setup_skill
            .items
            .iter()
            .all(|item| !matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::Skill { .. }))),
        "setup skill must not nest triggered sibling skills: {:?}",
        setup_skill.items
    );
    let added_targets = setup_skill
        .items
        .iter()
        .filter_map(|item| match item {
            crate::engine::runtime::record::FrameItem::Change(change) => match change.as_ref() {
                crate::engine::runtime::change::BattleChange::Buff(result) => result
                    .change
                    .added
                    .as_ref()
                    .filter(|added| added.buff.buff_id == Some(TEAM_MITIGATION))
                    .map(|added| added.target_uid),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(added_targets, vec![10, 20]);
}

#[test]
fn round_start_life_less_1102_heals_below_threshold_only() {
    crate::test_support::init_config();
    let entity = |uid, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        passive_skill: vec![2201],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 199), entity(-2, 200)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    assert!(catalog.issues(2201).is_empty());

    run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        SetupStage::RoundStartCondition,
        102,
    )
    .unwrap();
    assert_eq!(managers.hp.current(-1), 359);
    assert_eq!(managers.hp.current(-2), 200);
}
