use super::*;
use crate::test_support::frame_contains_skill;

#[test]
fn twins_device_cast_consumes_chirp_signal_through_the_captured_passive() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(if uid == 10 { 3149 } else { 3001 }),
        team_type: Some(1),
        current_hp: Some(100),
        passive_skill: (uid == 10).then_some(116385685).into_iter().collect(),
        buffs: vec![BuffInfo {
            uid: Some(uid + 100),
            buff_id: Some(116385671),
            from_uid: Some(10),
            layer: Some(3),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Skill(SkillInvocation {
            mode: SkillExecutionMode::Device,
            ..SkillRequest {
                source_uid: 10,
                skill_id: 31490111,
            }
            .into()
        })],
    )
    .unwrap();

    assert_eq!(
        managers.buff.snapshot(10, 110).and_then(|buff| buff.layer),
        Some(1)
    );
    assert_eq!(
        managers.buff.snapshot(11, 111).and_then(|buff| buff.layer),
        Some(1)
    );
    assert!(
        result
            .frames
            .iter()
            .any(|frame| frame_contains_skill(frame, 116385685))
    );
}

#[test]
fn allied_conduit_activation_keeps_each_behavior_frame_owner() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3144),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![31440141],
                    buffs: vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(31440112),
                        from_uid: Some(10),
                        layer: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3149),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(12),
                    model_id: Some(3156),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point_type: Some(4),
                    ex_point: Some(0),
                    ex_point_max: Some(100),
                    passive_skill: vec![31560172],
                    ..Default::default()
                },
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    managers
        .conduit
        .execute(
            crate::engine::manager::conduit::ConduitCommand::ChangePower(
                crate::engine::manager::conduit::ConduitPowerChange {
                    origin: crate::engine::skill::rule::CommandOrigin {
                        domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                        key: crate::engine::skill::rule::DefinitionKey::new(0, "TestPower"),
                    },
                    source_uid: 11,
                    team: 1,
                    power_id: 1,
                    delta: 3,
                    kind: crate::engine::manager::conduit::ConduitPowerChangeKind::Standard,
                },
            ),
        )
        .unwrap();
    managers
        .conduit
        .execute(
            crate::engine::manager::conduit::ConduitCommand::BeginSkill {
                source_uid: 11,
                skill_id: 31490121,
                cost_reduction: 0,
            },
        )
        .unwrap();
    managers
        .conduit
        .execute(
            crate::engine::manager::conduit::ConduitCommand::CommitSkillCost {
                source_uid: 11,
                skill_id: 31490121,
            },
        )
        .unwrap();
    let event = BattleEvent::AllyAction(crate::engine::skill::action::ActionEvent {
        source_uid: 11,
        target_uid: -1,
        target_uids: vec![-1],
        skill_id: 31490121,
        mode: crate::engine::skill::action::SkillExecutionMode::Device,
        ..Default::default()
    });
    let dispatched = dispatcher::dispatch_owner_event(
        &pool,
        &managers,
        &catalog,
        &mut RoundDeterminism::default(),
        &event,
        &[10, 12],
    )
    .unwrap();
    let queued = queued_reactions(
        &pool,
        &catalog,
        dispatched,
        ReactionFrame {
            event: &event,
            parent_path: Some(&[0]),
            reuse_path: Some(&[0]),
            action_path: None,
            reentry_skill: None,
            current_skill_target: None,
            ancestor_reactive_skills: &[],
        },
        None,
    )
    .unwrap();
    let reaction = |skill_id| {
        queued
            .iter()
            .find(|queued| {
                queued
                    .subscriber
                    .as_ref()
                    .is_some_and(|subscriber| subscriber.skill_id == Some(skill_id))
            })
            .unwrap()
    };
    assert_eq!(
        reaction(31560172).frame_path.as_deref(),
        Some([0].as_slice())
    );
    assert!(reaction(31440141).frame_path.is_none());
    assert_eq!(
        reaction(31440141).parent_path.as_deref(),
        Some([0].as_slice())
    );

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        event,
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(10, 31440112), 13);
    assert_eq!(managers.ex_point.get(12), 3);
}

#[test]
fn contract_psychube_buffs_the_owner_then_the_selected_bound_ally() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3100),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![433611],
                    buffs: vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(31000221),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(30),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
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
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60092, "NotifyHeroContract"),
    };
    managers
        .contract
        .execute(crate::engine::manager::contract::ContractCommand::Offer {
            origin,
            owner_uid: 10,
            candidates: vec![20, 30],
        })
        .unwrap();
    managers
        .contract
        .execute(
            crate::engine::manager::contract::ContractCommand::SelectOwner {
                owner_uid: 10,
                bound_uid: 20,
            },
        )
        .unwrap();
    managers
        .contract
        .execute(
            crate::engine::manager::contract::ContractCommand::SelectBound {
                owner_uid: 10,
                bound_uid: 20,
            },
        )
        .unwrap();
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    let result = run_event(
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
            skill_id: 31000451,
            target_uid: -1,
            target_uids: vec![-1],
            attacked_target_uids: vec![-1],
            phase: crate::engine::skill::action::SkillPhase::AfterHit,
            skill_slot: 1,
            is_attack: true,
            rank: 1,
            skill_type: 0,
            effect_tag: 1,
            assassinate: false,
            ignore_riposte: false,
            damage_amount: 0,
            kill_count: 0,
            crit_count: 0,
            guard_break_count: 0,
            additional_moxie: 0,
            extra_skill_kind: 0,
            mode: crate::engine::skill::action::SkillExecutionMode::Active,
            teammate_injury_count: 0,
            teammate_injury_count_not_reset: 0,
            team_injury_count_round: 0,
            card_enchants: Vec::new(),
            buff_additions: Default::default(),
        }),
    )
    .unwrap();

    assert!(managers.buff.has_buff_id(10, 433621));
    assert!(managers.buff.has_buff_id(20, 433621));
    assert!(!managers.buff.has_buff_id(30, 433621));

    fn collect_targets(effect: &sonettobuf::ActEffect, targets: &mut Vec<i64>) {
        if effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffadd as i32)
            && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(433621)
        {
            targets.push(effect.target_id.unwrap());
        }
        if let Some(step) = &effect.fight_step {
            for nested in &step.act_effect {
                collect_targets(nested, targets);
            }
        }
    }
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let mut targets = Vec::new();
    for effect in steps.iter().flat_map(|step| &step.act_effect) {
        collect_targets(effect, &mut targets);
    }
    assert_eq!(targets, vec![10, 20]);
}

#[test]
fn received_skill_rank_applies_only_its_configured_extra_burn() {
    crate::test_support::init_config();
    let burn_layers = |skill_id| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3002),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    skill_group1: vec![30020111, 30020112, 30020113],
                    attr: Some(HeroAttribute {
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
                    model_id: Some(161301),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    passive_skill: vec![1173002],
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
        run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            BattleEvent::Hit(crate::engine::event::payload::HitEvent {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(10005, "Damage"),
                },
                source_uid: 10,
                target_uid: -1,
                skill_id,
                amount: 100,
                resolved_damage: 100,
                shield_absorbed: 0,
                is_crit: false,
                career_restraint: false,
                damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
                typed_attack: None,
                share_count: 0,
                received_share_count: 0,
                action_receipts: Vec::new(),
                defeat: None,
                assassinate: false,
                ignore_riposte: false,
            }),
        )
        .unwrap();
        (
            managers.buff.buff_id_amount(-1, 4150001),
            managers.buff.buff_id_amount(10, 4150001),
        )
    };

    assert_eq!(burn_layers(30020111), (3, 3));
    assert_eq!(burn_layers(30020112), (8, 3));
    assert_eq!(burn_layers(30020113), (8, 3));
}

#[test]
fn moxie_readiness_survives_another_owners_skill_rewrite() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point: Some(5),
                    ex_skill: Some(900),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(2),
                    team_type: Some(1),
                    current_hp: Some(100),
                    skill_group1: vec![101],
                    skill_group2: vec![102],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(900),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(11),
                    skill_id: Some(101),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "UltimateAvailabilityTest"),
    };

    let rewrite = run(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::ReplaceOwnerSkills(CardReplaceOwnerSkills {
                origin,
                owner_uid: 11,
                base_group1: vec![101],
                base_group2: vec![102],
                replacement_group1: vec![201],
                replacement_group2: vec![202],
            }),
        ))],
    )
    .unwrap();

    let cards = rewrite
        .outcomes
        .iter()
        .find_map(|outcome| match outcome {
            RuleOutcome::Card(changes) => Some(&changes.after),
            _ => None,
        })
        .unwrap();
    assert!(
        cards
            .iter()
            .any(|card| card.uid == Some(10) && card.skill_id == Some(900))
    );
    assert!(
        cards
            .iter()
            .any(|card| card.uid == Some(11) && card.skill_id == Some(201))
    );

    run(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::ExPoint(
            ExPointCommand::Change(ExPointChange {
                origin,
                source_uid: 10,
                target_uid: 10,
                delta: -1,
                config_effect: 0,
                effect_type: 0,
            }),
        ))],
    )
    .unwrap();

    assert!(
        managers
            .card
            .hand()
            .iter()
            .all(|card| card.uid != Some(10) || card.skill_id != Some(900))
    );
    assert!(
        managers
            .card
            .refilled()
            .iter()
            .all(|card| card.uid != Some(10) || card.skill_id != Some(900))
    );
}

#[test]
fn same_id_bendith_replacement_omits_incoming_buff_from_removal_heroupgrade_snapshot() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3146),
                team_type: Some(1),
                current_hp: Some(1000),
                skill_group1: vec![31460211, 31460212, 31460213],
                skill_group2: vec![31460221, 31460222, 31460223],
                buffs: vec![BuffInfo {
                    uid: Some(1505),
                    buff_id: Some(31460133),
                    from_uid: Some(10),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(db, [31460133], [31460133]);
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 4,
            ..Default::default()
        },
        [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            BuffGrant {
                origin,
                source_uid: 10,
                target_uid: 10,
                buff_id: 31460133,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
        )))],
    )
    .unwrap();

    let added_uid = managers
        .buff
        .active_for(10)
        .into_iter()
        .find_map(|buff| (buff.buff_id == Some(31460133)).then_some(buff.uid?))
        .expect("replacement Bendith buff is active after drain");
    assert_ne!(added_uid, 1505);

    let snapshots: Vec<Vec<i64>> = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Card(changes) => changes.entity.as_ref().map(|entity| {
                entity
                    .buffs
                    .iter()
                    .filter_map(|buff| buff.uid)
                    .collect::<Vec<_>>()
            }),
            _ => None,
        })
        .collect();
    assert_eq!(
        snapshots.len(),
        2,
        "expected removal then addition HEROUPGRADE snapshots"
    );
    assert!(
        !snapshots[0].contains(&1505) && !snapshots[0].contains(&added_uid),
        "removal BeforePublish HEROUPGRADE must omit both removed (1505) and incoming ({added_uid}) buff UIDs: {:?}",
        snapshots[0]
    );
    assert!(
        !snapshots[1].contains(&1505) && snapshots[1].contains(&added_uid),
        "addition BeforePublish HEROUPGRADE must include incoming ({added_uid}) buff UID: {:?}",
        snapshots[1]
    );
}
