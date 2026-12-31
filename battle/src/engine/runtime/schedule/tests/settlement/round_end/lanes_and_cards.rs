use super::*;
use crate::engine::fight::versions::FightVersion;
use crate::test_support::{contains_effect, contains_skill};

#[test]
fn side_round_end_schedules_keep_the_proven_lane_order() {
    init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10)],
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
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();

    let attacker = run_attacker_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    assert_eq!(
        attacker
            .events
            .iter()
            .map(BattleEvent::kind)
            .collect::<Vec<_>>(),
        vec![
            EventKind::NoActionRound,
            EventKind::SmallRoundEnd,
            EventKind::RoundEnd,
            EventKind::RoundEnd,
            EventKind::RoundEndEntitySettlement,
            EventKind::RoundEndAfterSettlement,
            EventKind::RoundEndAfterOwnerSettlement,
        ]
    );

    let after_ai = run_after_ai_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    assert_eq!(
        after_ai
            .events
            .iter()
            .map(BattleEvent::kind)
            .collect::<Vec<_>>(),
        vec![
            EventKind::RoundEnd,
            EventKind::SmallRoundEnd,
            EventKind::RoundEndEntitySettlement,
            EventKind::RoundEndAfterSettlement,
            EventKind::RoundEndAfterOwnerSettlement,
            EventKind::RoundEndFinalSettlement,
            EventKind::RoundEndAfterSideFinalExpiry,
        ]
    );
    let entity_settlement = after_ai
        .frames
        .iter()
        .position(|frame| {
            matches!(
                frame.owner,
                FrameOwner::RoundPhase(RoundPhase::EntitySettlement)
            )
        })
        .unwrap();
    let transition_cue = after_ai
        .frames
        .iter()
        .position(|frame| {
            matches!(
                frame.items.as_slice(),
                [FrameItem::Cue(RoundCue::SmallRoundEnd { team_type: 1 })]
            )
        })
        .unwrap();
    assert!(entity_settlement < transition_cue);

    let steps = crate::engine::packet::timeline::project_test(&after_ai.frames).unwrap();
    let transition = steps
        .iter()
        .rev()
        .take(2)
        .map(|step| step.act_effect[0].effect_type.unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        transition,
        vec![
            sonettobuf::effect_type_enum::EffectType::Clearuniversalcard as i32,
            sonettobuf::effect_type_enum::EffectType::Smallroundend as i32,
        ]
    );
}

#[test]
fn round_end_array_presence_grants_one_stack_to_each_eligible_owner() {
    init_config();
    let owner = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        passive_skill: vec![1252007],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner(10), owner(11)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![owner(-1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [1252007], []);
    for (field, expected) in [
        (None, 0),
        (Some((1, 1211001)), 0),
        (Some((2, 1251001)), 0),
        (Some((1, 1251001)), 1),
    ] {
        let mut managers = BattleManagers::seeded(&fight);
        if let Some((team, field_id)) = field {
            managers
                .field
                .execute_command(FieldCommand {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(50019, "AddMagicCircle"),
                    },
                    team,
                    operation: FieldOperation::DeployIfAbsent {
                        definition: FieldDefinition {
                            field_id,
                            duration: 2,
                        },
                        create_uid: if team == 1 { 10 } else { -1 },
                        initial_level: 0,
                        thresholds: Vec::new(),
                    },
                })
                .unwrap();
        }
        let result = run_attacker_round_end(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        )
        .unwrap();
        let settlement = result
            .events
            .iter()
            .position(|event| event.kind() == EventKind::RoundEndAfterSettlement)
            .unwrap();
        let owner_settlement = result
            .events
            .iter()
            .position(|event| event.kind() == EventKind::RoundEndAfterOwnerSettlement)
            .unwrap();
        let grants = result
            .events
            .iter()
            .enumerate()
            .filter_map(|(index, event)| match event {
                BattleEvent::BuffAdded(change) if change.buff_id == 303072010 => {
                    assert!(((settlement + 1)..owner_settlement).contains(&index));
                    assert_eq!(change.source_uid, change.target_uid);
                    Some(change.target_uid)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(grants, if expected == 1 { &[10, 11][..] } else { &[] });
        for (uid, stacks) in [(10, expected), (11, expected), (-1, 0)] {
            assert_eq!(managers.buff.buff_id_amount(uid, 303072010), stacks);
        }
    }
}

#[test]
fn conduit_roster_refreshes_at_the_matching_round_end_boundary() {
    init_config();
    let entity = |uid, model_id, team_type| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team_type),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 3144, 1), entity(11, 3156, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1001, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut uncommitted = BattleManagers::seeded(&fight);
    uncommitted.hp.lose(10, 100, -1, None);
    run_after_ai_round_end(
        &mut uncommitted,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();
    assert_eq!(uncommitted.conduit.selected_group(10), Some(1));

    let commit_death = |managers: &mut BattleManagers| {
        use crate::engine::manager::hp::{HpCommand, HpKill};

        drain::run(
            managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Kill(
                HpKill {
                    origin: CommandOrigin {
                        domain: RuleDomain::Lifecycle,
                        key: DefinitionKey::new(0, "TestDeath"),
                    },
                    source_uid: -1,
                    target_uid: 10,
                    config_effect: 1,
                },
            )))],
        )
        .unwrap();
    };
    let mut managers = BattleManagers::seeded(&fight);
    commit_death(&mut managers);
    assert_eq!(managers.conduit.selected_group(10), Some(1));

    let result = run_after_ai_round_end(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(managers.conduit.selected_group(10), None);
    assert_eq!(managers.conduit.selected_group(11), Some(1));
    use crate::engine::manager::conduit::{ConduitCommand, ConduitError};
    assert_eq!(
        managers.conduit.execute(ConduitCommand::SelectGroup {
            source_uid: 10,
            group: 2,
        }),
        Err(ConduitError::MissingDevice(10))
    );
    assert!(result.frames.iter().any(|frame| {
        frame.owner == FrameOwner::RoundPhase(RoundPhase::PostSettlementConduitRosterRefresh)
    }));
    assert!(!result.frames.iter().any(|frame| {
        frame.owner == FrameOwner::RoundPhase(RoundPhase::TerminalConduitRosterRefresh)
    }));
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let effects = steps
        .iter()
        .map(|step| &step.act_effect[0])
        .collect::<Vec<_>>();
    let clear = effects
        .iter()
        .position(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Clearuniversalcard as i32)
        })
        .unwrap();
    let refresh = effects
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Initdevice as i32)
        })
        .unwrap();
    assert!(clear < refresh);
    assert_eq!(
        effects[refresh]
            .device_area_info
            .as_ref()
            .unwrap()
            .devices
            .iter()
            .map(|device| device.uid)
            .collect::<Vec<_>>(),
        vec![Some(11)]
    );

    let mut terminal_managers = BattleManagers::seeded(&fight);
    commit_death(&mut terminal_managers);
    assert!(
        terminal_managers.commit_terminal(crate::engine::round::outcome::BattleOutcome::Defeat)
    );
    let terminal = run_after_ai_round_end(
        &mut terminal_managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();
    let terminal_steps = crate::engine::packet::timeline::project_test(&terminal.frames).unwrap();
    assert!(terminal.frames.iter().any(|frame| {
        frame.owner == FrameOwner::RoundPhase(RoundPhase::TerminalConduitRosterRefresh)
    }));
    assert!(!terminal.frames.iter().any(|frame| {
        frame.owner == FrameOwner::RoundPhase(RoundPhase::PostSettlementConduitRosterRefresh)
    }));
    let terminal_types = terminal_steps
        .iter()
        .map(|step| step.act_effect[0].effect_type.unwrap())
        .collect::<Vec<_>>();
    let small_round_end = terminal_types
        .iter()
        .position(|effect| {
            *effect == sonettobuf::effect_type_enum::EffectType::Smallroundend as i32
        })
        .unwrap();
    let refresh = terminal_types
        .iter()
        .position(|effect| *effect == sonettobuf::effect_type_enum::EffectType::Initdevice as i32)
        .unwrap();
    let clear = terminal_types
        .iter()
        .position(|effect| {
            *effect == sonettobuf::effect_type_enum::EffectType::Clearuniversalcard as i32
        })
        .unwrap();
    assert!(small_round_end < refresh && refresh < clear);
    assert!(
        terminal_managers
            .conduit
            .roster_refresh_commands(&terminal_managers.hp)
            .is_empty()
    );

    let mut revived = BattleManagers::seeded(&fight);
    commit_death(&mut revived);
    revived.hp.heal(10, 100, 0);
    revived.hp.lose(10, 100, 0, None);
    run_after_ai_round_end(
        &mut revived,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();
    assert_eq!(revived.conduit.selected_group(10), Some(1));
}

#[test]
fn round_end_removes_unready_dealt_ultimate_and_keeps_ready_or_temporary() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    ex_point: Some(4),
                    ex_point_max: Some(5),
                    ex_skill: Some(31570131),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    ex_point: Some(5),
                    ex_point_max: Some(5),
                    ex_skill: Some(31460131),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    managers
        .execute_card(CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![
                    CardInfo {
                        uid: Some(10),
                        skill_id: Some(31570131),
                        temp_card: Some(true),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(10),
                        skill_id: Some(31570131),
                        temp_card: Some(false),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(11),
                        skill_id: Some(31460131),
                        temp_card: Some(false),
                        ..Default::default()
                    },
                ],
                draw_pile: Vec::new(),
                deck_num: 0,
            },
        ))
        .unwrap();

    let result = run_after_ai_round_end(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(managers.card.hand().len(), 2);
    assert_eq!(managers.card.hand()[0].temp_card, Some(true));
    assert_eq!(managers.card.hand()[1].uid, Some(11));
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let mut removed = Vec::new();
    let mut stack: Vec<&sonettobuf::FightStep> = steps.iter().collect();
    while let Some(step) = stack.pop() {
        for effect in &step.act_effect {
            if effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Cardremove2 as i32)
            {
                removed.push(effect);
            }
            if let Some(nested) = effect.fight_step.as_ref() {
                stack.push(nested);
            }
        }
    }
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].target_id, Some(10));
    assert_eq!(removed[0].reserve_str.as_deref(), Some("2"));
    assert_eq!(removed[0].team_type, Some(1));
}

#[test]
fn final_settlement_runs_side_expiry_reactions_before_entity_expiry() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                ex_point_type: Some(4),
                ex_point_max: Some(100),
                passive_skill: vec![302501432],
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(435621),
                        from_uid: Some(10),
                        layer: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(8011),
                        from_uid: Some(10),
                        layer: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(22),
                        buff_id: Some(109320112),
                        duration: Some(1),
                        from_uid: Some(-1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .buff
        .execute(
            &managers.hp,
            crate::engine::manager::buff::BuffCommand::Grant(
                crate::engine::manager::buff::BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(1, "AddBuff"),
                    },
                    source_uid: -1,
                    target_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
                    buff_id: 109320001,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
            ),
        )
        .unwrap();
    managers
        .execute_buff(
            crate::engine::manager::buff::BuffCommand::AccumulateActValue(
                crate::engine::manager::buff::BuffAccumulateActValue {
                    origin: CommandOrigin {
                        domain: RuleDomain::BuffAct,
                        key: DefinitionKey::new(1019, "LostHpCountAddBuff"),
                    },
                    target_uid: 10,
                    buff_uid: 20,
                    act_id: 1019,
                    delta: 1,
                },
            ),
        )
        .unwrap();

    let result = run_round_end_final_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        Vec::new(),
    )
    .unwrap();
    fn has_output(frame: &crate::engine::runtime::record::SemanticFrame) -> bool {
        frame.items.iter().any(|item| match item {
            FrameItem::Change(_) | FrameItem::Cue(_) => true,
            FrameItem::Child(child) => has_output(child),
        })
    }
    assert_eq!(result.frames.len(), 2);
    assert_eq!(
        result.frames[0].owner,
        FrameOwner::RoundPhase(RoundPhase::RoundEndFinalSettlement)
    );
    assert!(has_output(&result.frames[0]));
    assert_eq!(
        result.frames[1].owner,
        FrameOwner::RoundPhase(RoundPhase::RoundEndAfterFinalSettlement)
    );
    assert!(has_output(&result.frames[1]));
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();

    assert_eq!(steps.len(), 2);
    assert!(contains_effect(
        &steps[0],
        sonettobuf::effect_type_enum::EffectType::Buffadd as i32,
        10,
    ));
    assert!(contains_effect(&steps[0], 111, 10));
    assert!(!contains_skill(&steps[0], 302501432));
    assert!(contains_effect(
        &steps[1],
        sonettobuf::effect_type_enum::EffectType::Buffdel as i32,
        10,
    ));
    assert_eq!(managers.ex_point.get(10), 15);
    assert!(managers.buff.snapshot(10, 22).is_none());
    assert!(
        !managers
            .buff
            .has_active_buff_id(crate::engine::fight::rules::ATTACKER_SIDE_UID, 109320001)
    );

    fn effect_types(step: &sonettobuf::FightStep, output: &mut Vec<i32>) {
        for effect in &step.act_effect {
            if let Some(effect_type) = effect.effect_type {
                output.push(effect_type);
            }
            if let Some(child) = effect.fight_step.as_ref() {
                effect_types(child, output);
            }
        }
    }
    let mut first_effects = Vec::new();
    effect_types(&steps[0], &mut first_effects);
    let mut second_effects = Vec::new();
    effect_types(&steps[1], &mut second_effects);
    assert_eq!(
        first_effects
            .iter()
            .filter(|effect| {
                **effect == sonettobuf::effect_type_enum::EffectType::Buffdel as i32
            })
            .count(),
        1
    );
    assert!(first_effects.contains(&111));
    assert_eq!(
        second_effects
            .iter()
            .filter(|effect| {
                **effect == sonettobuf::effect_type_enum::EffectType::Buffdel as i32
            })
            .count(),
        1
    );
}

#[test]
fn wangqi_return_uses_its_lifecycle_frame_after_final_settlement() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31410409),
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
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31411151, 31411152, 31411153],
        std::iter::empty(),
    );
    managers
        .field
        .execute_command(FieldCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 42004,
                    duration: 1,
                },
                create_uid: 10,
                initial_level: 4,
                thresholds: Vec::new(),
            },
        })
        .unwrap();
    for buff_id in [31410601, 31412602, 31410603] {
        managers
            .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
                crate::engine::manager::buff::BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(50019, "AddMagicCircle"),
                    },
                    source_uid: 10,
                    target_uid: crate::engine::manager::emitter::UID,
                    buff_id,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
            ))
            .unwrap();
    }
    managers.field.begin_round();

    let result = run_round_end_final_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        Vec::new(),
    )
    .unwrap();

    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    let parent = steps
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.fight_step.as_ref().is_some_and(|nested| {
                    nested.act_effect.iter().any(|effect| {
                        effect.effect_type
                            == Some(
                                sonettobuf::effect_type_enum::EffectType::Magiccircledelete as i32,
                            )
                    })
                })
            })
        })
        .unwrap();
    let nested = parent.act_effect[0].fight_step.as_ref().unwrap();
    assert_eq!(
        (nested.from_id, nested.to_id, nested.act_id),
        (Some(0), Some(0), Some(0))
    );
    assert_eq!(
        nested
            .act_effect
            .iter()
            .filter(|effect| {
                effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
            })
            .count(),
        3
    );
    assert!(nested.act_effect.iter().any(|effect| {
        effect.effect_type
            == Some(sonettobuf::effect_type_enum::EffectType::Magiccircledelete as i32)
    }));
    let parent_effects = parent
        .act_effect
        .iter()
        .filter_map(|effect| effect.effect_type)
        .collect::<Vec<_>>();
    assert_eq!(
        parent_effects
            .iter()
            .filter(|effect| {
                **effect == sonettobuf::effect_type_enum::EffectType::Buffadd as i32
            })
            .count(),
        3
    );
    assert!(
        parent_effects.contains(&(sonettobuf::effect_type_enum::EffectType::Magiccircleadd as i32))
    );
    assert!(
        !parent_effects
            .contains(&(sonettobuf::effect_type_enum::EffectType::Magiccircledelete as i32))
    );
    let returned = parent
        .act_effect
        .iter()
        .find(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Magiccircleadd as i32)
        })
        .unwrap();
    assert_eq!(
        returned.magic_circle.as_ref().unwrap().electric_level,
        Some(0)
    );
}

#[test]
fn after_ai_round_end_summary_excludes_defenders_defeated_before_small_round_end() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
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
                    entity_type: Some(2),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(1),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(4150001),
                        layer: Some(10),
                        count: Some(1),
                        uid: Some(1),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    entity_type: Some(2),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    run_after_ai_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();
    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(managers.hp.current(-2), 1_000);
    assert_eq!(managers.card.next_round_defender_action_floor(), 1);
}

#[test]
fn v7_stage_307_entity_buff_expiry_runs_before_final_settlement_skills_in_same_frame() {
    init_config();
    let power_id = crate::engine::manager::eureka::PowerType::AssistBoss.id();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(1077),
                    buff_id: Some(31160122),
                    duration: Some(1),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![370002030],
                power_infos: vec![PowerInfo {
                    power_id: Some(power_id),
                    num: Some(0),
                    max: Some(100),
                }],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(1328),
                    buff_id: Some(31160131),
                    duration: Some(1),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run_round_end_final_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        Vec::new(),
    )
    .unwrap();
    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    assert_eq!(
        steps.len(),
        2,
        "attacker 31160122 + 370002030 must project into step 0 and defender 31160131 into step 1: {steps:?}"
    );
    let effects = &steps[0].act_effect;
    assert_eq!(
        effects[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
    );
    assert_eq!(
        effects[0].buff.as_ref().and_then(|buff| buff.buff_id),
        Some(31160122)
    );
    assert!(
        contains_skill(&steps[0], 370002030),
        "370002030 must fire in step 0 after attacker 31160122 BUFFDEL"
    );
    assert_eq!(
        steps[1].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
    );
    assert_eq!(
        steps[1].act_effect[0]
            .buff
            .as_ref()
            .and_then(|buff| buff.buff_id),
        Some(31160131)
    );
    assert!(
        !managers.buff.has_active_buff_id(10, 31160122)
            && !managers.buff.has_active_buff_id(-2, 31160131),
        "both 31160122 and 31160131 must be removed from committed manager state"
    );
    assert_eq!(
        managers.eureka.get(-1, power_id).current,
        7,
        "370002030 must grant +7 power (id=4) for the enemy that took no action"
    );
}

#[test]
fn v7_defender_final_settlement_buff_act_runs_after_side_expiry_before_defender_expiry() {
    use sonettobuf::HeroAttribute;

    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        uid: Some(200),
                        buff_id: Some(31420009),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(201),
                        buff_id: Some(109320112),
                        duration: Some(1),
                        from_uid: Some(-1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .buff
        .execute(
            &managers.hp,
            crate::engine::manager::buff::BuffCommand::Grant(
                crate::engine::manager::buff::BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(1, "AddBuff"),
                    },
                    source_uid: -1,
                    target_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
                    buff_id: 109320002,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
            ),
        )
        .unwrap();
    let settled = vec![crate::engine::event::payload::BuffChangeEvent {
        source_uid: 10,
        target_uid: -1,
        buff_uid: 199,
        buff_id: 31420003,
        before_amount: 1,
        after_amount: 0,
        added_totals: None,
        act_id: 1105,
        act_value: 2,
        replaced_fixed_max_hp: None,
        replaced_buff_id: None,
        depleted_by: None,
        expiry: crate::engine::event::payload::BuffExpiry::Duration(303),
    }];

    let result = run_round_end_final_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        settled,
    )
    .unwrap();
    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    assert_eq!(
        steps.len(),
        2,
        "expected side expiry step then defender step: {steps:?}"
    );
    assert_eq!(
        steps[0].act_effect[0]
            .buff
            .as_ref()
            .and_then(|buff| buff.buff_id),
        Some(109320002)
    );
    assert_eq!(
        steps[1].act_effect[0]
            .fight_step
            .as_ref()
            .and_then(|step| step.act_id),
        Some(31420009),
        "defender 31420009 (1108) must fire first in RoundEndAfterFinalSettlement"
    );
    assert_eq!(
        steps[1].act_effect[1]
            .buff
            .as_ref()
            .and_then(|buff| buff.buff_id),
        Some(109320112),
        "defender 109320112 BUFFDEL must follow 31420009 in RoundEndAfterFinalSettlement"
    );
}
