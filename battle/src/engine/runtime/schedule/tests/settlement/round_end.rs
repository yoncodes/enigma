use super::*;
use crate::engine::fight::versions::FightVersion;
use crate::test_support::{contains_effect, contains_skill, find_step};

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
fn scalding_incantations_settle_current_hp_in_one_round_end_frame() {
    init_config();
    let entity = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1_000), entity(11, 800)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = |owner_uid| CardInfo {
        uid: Some(owner_uid),
        enchants: vec![sonettobuf::CardEnchant {
            enchant_id: Some(crate::engine::manager::card::EnchantedType::Burn.id()),
            duration: Some(-1),
            ..Default::default()
        }],
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.card =
        crate::engine::manager::card::CardManager::new(vec![card(10), card(11), card(10)]);

    let result = run_attacker_round_end(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 800);
    assert_eq!(managers.hp.current(11), 720);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let scalding = steps
        .iter()
        .find(|step| {
            step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Enchantburndamage as i32)
            })
        })
        .unwrap();
    assert_eq!(scalding.act_effect.len(), 2);
    assert_eq!(
        scalding
            .act_effect
            .iter()
            .map(|effect| {
                (
                    effect.target_id,
                    effect.effect_num,
                    effect
                        .hurt_info
                        .as_ref()
                        .and_then(|hurt| hurt.damage_from_type),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            (Some(10), Some(200), Some(0)),
            (Some(11), Some(80), Some(0))
        ]
    );
}

#[test]
fn attacker_round_end_includes_the_assist_boss_passive_owner() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(50),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                team_type: Some(1),
                current_hp: Some(999_999),
                passive_skill: vec![12_410_022],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);

    let result = run_attacker_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 55);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert!(steps.iter().any(|step| contains_skill(step, 12_410_022)));
}

#[test]
fn final_settlement_grants_assist_power_for_each_idle_enemy() {
    init_config();
    let power_id = crate::engine::manager::eureka::PowerType::AssistBoss.id();
    let fight = Fight {
        attacker: Some(FightTeam {
            assist_boss: Some(FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![370002030],
                power_infos: vec![PowerInfo {
                    power_id: Some(power_id),
                    num: Some(20),
                    max: Some(100),
                }],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2]
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(2),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .to_vec(),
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

    assert_eq!(managers.eureka.get(10, power_id).current, 34);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert!(steps.iter().any(|step| contains_skill(step, 370002030)));
}

#[test]
fn defender_after_settlement_runs_its_registered_passive_skill() {
    init_config();
    let entity = |uid, team_type, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-3, 2, vec![22_302_342])],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let subscribers = crate::engine::skill::subscriber::for_compiled_owner_events(
        &pool,
        &managers,
        &catalog,
        [EventKind::RoundEndAfterSettlement],
        &[-3],
    )
    .unwrap();
    assert!(
        subscribers
            .skills
            .iter()
            .any(|subscriber| { subscriber.owner_uid == -3 && subscriber.skill_id == 22_302_342 })
    );
    let result = run_after_ai_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert!(
        steps.iter().any(|step| contains_skill(step, 22_302_342)),
        "frames={:#?}",
        result.frames
    );
    assert!(steps.iter().any(|step| contains_skill(step, 22_302_351)));
}

#[test]
fn defender_entity_settlement_nests_its_periodic_passive() {
    init_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100),
                passive_skill: vec![109380006],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);

    let result = run_entity_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[-1],
        SettlementSide::Defender,
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.output.frames).unwrap();

    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].act_id, Some(0));
    assert!(contains_skill(&steps[0], 109380006));
    assert!(managers.buff.has_buff_id(-1, 109320106));
}

#[test]
fn special_count_channel_casts_once_then_deletes_its_carrier() {
    init_config();
    let entity = |uid, team_type, model_id, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        model_id: Some(model_id),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(
                10,
                1,
                3107,
                vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31070131),
                    from_uid: Some(10),
                    duration: Some(1),
                    ..Default::default()
                }],
            )],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1000, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.card = crate::engine::manager::card::CardManager::new(vec![
        CardInfo {
            uid: Some(10),
            skill_id: Some(31070111),
            status: Some(0),
            ..Default::default()
        },
        CardInfo {
            uid: Some(10),
            skill_id: Some(31070121),
            status: Some(0),
            ..Default::default()
        },
    ]);
    let mut determinism = RoundDeterminism::default();
    let subscribers = crate::engine::skill::subscriber::for_compiled_owner_events(
        &pool,
        &managers,
        &catalog,
        [EventKind::RoundEndEntitySettlement],
        &[10],
    )
    .unwrap();
    assert!(subscribers.buff_acts.iter().any(|subscriber| {
        subscriber.buff_uid == 20
            && subscriber
                .key
                .definition
                .matches(1002, "SpecialCountCastChannel")
    }));

    let first = run_entity_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        &[10],
        SettlementSide::Attacker,
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(10, 31070131));
    fn collect_steps<'a>(
        step: &'a sonettobuf::FightStep,
        act_id: i32,
        found: &mut Vec<&'a sonettobuf::FightStep>,
    ) {
        if step.act_id == Some(act_id) {
            found.push(step);
        }
        for nested in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            collect_steps(nested, act_id, found);
        }
    }
    let steps = crate::engine::packet::timeline::project_test(&first.output.frames).unwrap();
    let mut channel = Vec::new();
    for step in &steps {
        collect_steps(step, 31070131, &mut channel);
    }
    assert_eq!(channel.len(), 2, "steps={steps:#?}");
    assert!(find_step(channel[0], 31070151).is_some());
    let removed = &channel[1].act_effect[0];
    assert_eq!(
        removed.effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
    );
    assert_eq!(removed.buff.as_ref().and_then(|buff| buff.uid), Some(20));

    let (_, next_round) = run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        1,
    )
    .unwrap();
    let next_round = crate::engine::packet::timeline::project_test(&next_round.frames).unwrap();
    let cards = next_round
        .iter()
        .flat_map(|step| &step.act_effect)
        .flat_map(|effect| &effect.card_info_list)
        .filter(|card| card.uid == Some(10))
        .collect::<Vec<_>>();
    assert_eq!(cards.len(), 2);
    assert!(cards.iter().all(|card| card.status == Some(0)));

    let second = run_entity_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[10],
        SettlementSide::Attacker,
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&second.output.frames).unwrap();
    assert!(!steps.iter().any(|step| find_step(step, 31070151).is_some()));
}

#[test]
fn defender_round_end_settlement_includes_summoned_defenders_and_keeps_held_timed_marker() {
    use crate::engine::manager::entity::{EntityCommand, EntityOperation};

    init_config();
    let fight = Fight {
        version: Some(7),
        battle_id: Some(109_390_001),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100_000),
                passive_skill: vec![109_320_107],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut managers = BattleManagers::seeded(&fight);
    let summon = managers
        .execute_entity(EntityCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60008, "Summon"),
            },
            source_uid: -1,
            target_uid: -1,
            operation: EntityOperation::SummonCombatant {
                model_id: 109_390_002,
                position: 2,
            },
        })
        .unwrap();
    let summoned_uid = summon.entity.uid.expect("summoned defender uid");
    let initial_marker = managers
        .buff
        .add(&managers.hp, summoned_uid, summoned_uid, 109_320_106, 0)
        .unwrap();
    let initial_uid = initial_marker.buff.uid.expect("initial marker uid");

    let settled = run_after_ai_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 109_390_001,
            current_round: 4,
            defender_start_round: Some(5),
            ..Default::default()
        },
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&settled.frames).unwrap();
    let summoned_marker_changes = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter(|effect| {
            effect.target_id == Some(summoned_uid)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(109_320_106)
        })
        .count();
    let following = managers
        .buff
        .add(&managers.hp, -1, -1, 31_340_007, 0)
        .unwrap();

    assert_eq!(
        managers.buff.buff_id_uid(summoned_uid, 109_320_106),
        Some(initial_uid)
    );
    assert_eq!(
        managers
            .buff
            .snapshot(summoned_uid, initial_uid)
            .and_then(|buff| buff.duration),
        Some(1)
    );
    assert_eq!(summoned_marker_changes, 0);
    // Boss -1 adds 109320108 (initial_uid + 2), summoned defender keeps 109320106 (+2 -> initial_uid + 4),
    // so the next normal grant lands at initial_uid + 6.
    assert_eq!(following.buff.uid, Some(initial_uid + 6));
}

#[test]
fn round_end_entity_settlement_runs_buff_acts_before_skills_regardless_of_owner_order() {
    init_config();
    let entity = |uid, team_type, model_id, passive_skill, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        model_id: Some(model_id),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        passive_skill,
        buffs,
        ..Default::default()
    };
    // Enigma (condition 303 skill 31430152) is in an earlier slot than Ulrich (effectTime 303 buff act 1002 on 31070131).
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 1, 3143, vec![31430152], Vec::new()),
                entity(
                    20,
                    1,
                    3107,
                    Vec::new(),
                    vec![BuffInfo {
                        uid: Some(200),
                        buff_id: Some(31070131),
                        from_uid: Some(20),
                        duration: Some(1),
                        ..Default::default()
                    }],
                ),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1000, Vec::new(), Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

    let settled = run_entity_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        &[10, 20],
        SettlementSide::Attacker,
    )
    .unwrap();

    assert_eq!(
        settled
            .output
            .events
            .iter()
            .filter(|event| event.kind() == EventKind::RoundEndEntitySettlement)
            .count(),
        1
    );
    assert!(!managers.buff.has_buff_id(20, 31070131));
    assert!(managers.buff.has_buff_id(10, 31430155));

    let steps = crate::engine::packet::timeline::project_test(&settled.output.frames).unwrap();
    assert_eq!(steps.len(), 1, "steps={steps:#?}");
    let children = &steps[0].act_effect;
    let ulrich_cast = children
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_id == Some(31070131) && find_step(step, 31070151).is_some()
            })
        })
        .expect("Ulrich channel cast step");
    let ulrich_remove = children
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_id == Some(31070131)
                    && step.act_effect.iter().any(|inner| {
                        inner.effect_type
                            == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                            && inner.buff.as_ref().and_then(|buff| buff.uid) == Some(200)
                    })
            })
        })
        .expect("Ulrich channel buff removal step");
    let enigma_skill = children
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| find_step(step, 31430152).is_some())
        })
        .expect("Enigma 303 passive step");
    assert!(
        ulrich_cast < ulrich_remove && ulrich_remove < enigma_skill,
        "expected BuffActs ({ulrich_cast}, {ulrich_remove}) before Skills ({enigma_skill}): {children:#?}"
    );
}

#[test]
fn defender_summoned_during_round_end_participates_in_entity_settlement() {
    crate::test_support::init_config();
    let boss_round_end = 900_001;
    let boss_settlement = 900_003;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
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
                position: Some(3),
                current_hp: Some(1_000),
                passive_skill: vec![boss_round_end, boss_settlement],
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
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog_fight = fight.clone();
    catalog_fight
        .defender
        .as_mut()
        .unwrap()
        .entitys
        .push(crate::engine::fight::defender::Defender::test_monster(109400003, -2, 1, 2).unwrap());
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &catalog_fight);

    let mut summon_slot = SkillEffectSlot::new(
        ParsedBehavior::new(60008, "Summon", vec![109400003, 1]),
        TargetRequest::self_only(),
    );
    summon_slot.conditions = vec![ParsedCondition {
        opcode: 302,
        type_name: "None".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(302, "None", &[]).unwrap(),
        raw_args: Vec::new(),
    }];
    summon_slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &summon_slot.conditions,
        Default::default(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: boss_round_end,
        slots: vec![summon_slot],
    });

    let mut boss_slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![109320106]),
        TargetRequest::self_only(),
    );
    boss_slot.conditions = vec![ParsedCondition {
        opcode: 303,
        type_name: "None".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(303, "None", &[]).unwrap(),
        raw_args: Vec::new(),
    }];
    boss_slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &boss_slot.conditions,
        Default::default(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: boss_settlement,
        slots: vec![boss_slot],
    });

    let result = run_after_ai_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 18,
            defender_start_round: Some(18),
            ..Default::default()
        },
    )
    .unwrap();

    let summoned_uid = managers
        .entity
        .ordered_uids()
        .find(|uid| *uid != 10 && *uid != -1 && managers.entity.team_type(*uid) == Some(2))
        .expect("RoundEnd summoned a defender");
    assert_eq!(managers.entity.defender_round(summoned_uid), Some(0));
    assert!(managers.buff.has_buff_id(-1, 109320106));
    assert!(managers.buff.has_buff_id(summoned_uid, 109320108));
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let settlement_skills = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter_map(|effect| effect.fight_step.as_ref())
        .flat_map(|step| &step.act_effect)
        .filter_map(|effect| effect.fight_step.as_ref())
        .filter_map(|step| step.act_id)
        .filter(|act_id| *act_id == 109320245 || *act_id == boss_settlement)
        .collect::<Vec<_>>();
    assert_eq!(
        settlement_skills,
        vec![109320245, 109320245, boss_settlement]
    );

    managers.entity.advance_defender_rounds(&managers.hp);
    assert_eq!(managers.entity.defender_round(summoned_uid), Some(1));
    managers.entity.advance_defender_rounds(&managers.hp);
    assert_eq!(managers.entity.defender_round(summoned_uid), Some(2));
}

#[test]
fn round_end_entity_settlement_runs_303_buff_acts_before_duration_expiry() {
    init_config();
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(1),
                    num: Some(5),
                    max: Some(5),
                    ..Default::default()
                }],
                buffs: vec![
                    sonettobuf::BuffInfo {
                        uid: Some(1),
                        buff_id: Some(30530205),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    sonettobuf::BuffInfo {
                        uid: Some(2),
                        buff_id: Some(30530302),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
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
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();

    managers
        .eureka
        .execute_command(crate::engine::manager::eureka::EurekaCommand::Change(
            crate::engine::manager::eureka::EurekaChange {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(20025, "ChangePower"),
                },
                source_uid: 10,
                target_uid: 10,
                power_id: 1,
                delta: -5,
                effect_type: 0,
            },
        ))
        .unwrap();

    let result = run_attacker_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    let settlement = steps
        .iter()
        .find(|step| {
            step.act_effect
                .iter()
                .any(|effect| effect.buff.as_ref().and_then(|b| b.buff_id) == Some(30530201))
        })
        .expect("entity settlement step emits 1085 Baby Tooth grant");
    let add_index = settlement
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffadd as i32)
                && effect.buff.as_ref().and_then(|b| b.buff_id) == Some(30530201)
        })
        .expect("BUFFADD 30530201 in settlement step");
    let del_index = settlement
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                && effect.buff.as_ref().and_then(|b| b.buff_id) == Some(30530302)
        })
        .expect("BUFFDEL 30530302 in the same settlement step");
    assert!(
        add_index < del_index,
        "303 buff-act grant must precede 303 duration expiry: add={add_index}, del={del_index}"
    );
}

#[test]
fn v7_defender_small_round_end_teammate_count_summon_precedes_round_end_burn() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1000),
                attr: Some(HeroAttribute {
                    hp: Some(1000),
                    attack: Some(1000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-5),
                model_id: Some(900043101),
                entity_type: Some(2),
                team_type: Some(2),
                position: Some(4),
                current_hp: Some(50000),
                attr: Some(HeroAttribute {
                    hp: Some(50000),
                    attack: Some(1000),
                    ..Default::default()
                }),
                passive_skill: vec![6302143],
                buffs: vec![BuffInfo {
                    uid: Some(1100),
                    buff_id: Some(4150001),
                    from_uid: Some(10),
                    layer: Some(5),
                    count: Some(1),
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
    let mut determinism = RoundDeterminism::default();

    let result = run_after_ai_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    let summon_step = steps
        .iter()
        .position(|step| contains_skill(step, 6302143))
        .expect("6302143 summon step runs during defender round end");
    let burn_step = steps
        .iter()
        .position(|step| {
            contains_effect(
                step,
                sonettobuf::effect_type_enum::EffectType::Burn as i32,
                -5,
            )
        })
        .expect("stage-302 Burn DOT step runs during defender round end");
    assert!(
        summon_step < burn_step,
        "73301 SmallRoundEnd summon (6302143) must precede stage-302 Burn DOT: summon={summon_step}, burn={burn_step}"
    );
}
