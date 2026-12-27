use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use crate::engine::{
    event::payload::{BattleEvent, EntityEntry},
    manager::{BattleManagers, fight_progress::LegacyProgressAdd},
    runtime::{
        determinism::RoundDeterminism,
        drain,
        executor::RuleOutcome,
        record::{FrameItem, FrameOwner, SemanticFrame},
    },
    skill::{
        action::{ActionEvent, SkillExecutionMode},
        effect::SkillEffectCatalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain, SetupStage},
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn completed_actions_settle_progress_once_per_acting_holder() {
    let progress_skill = 117333503;
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        passive_skill: vec![progress_skill],
        current_hp: Some(100),
        ..Default::default()
    };
    let mut fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        progress: Some(0),
        progress_max: Some(100),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
    assert!(catalog.issues(progress_skill).is_empty());
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);

    for (source_uid, skill_type, is_attack, mode, expected) in [
        (10, 1, true, SkillExecutionMode::Active, &[4][..]),
        (11, 2, false, SkillExecutionMode::Active, &[4][..]),
        (10, 2, true, SkillExecutionMode::Active, &[4, 4][..]),
        (10, 2, true, SkillExecutionMode::NestedExtra, &[][..]),
    ] {
        let result = drain::run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            BattleEvent::AllyAction(ActionEvent {
                source_uid,
                target_uid: 11,
                skill_id: 31200114,
                skill_type,
                is_attack,
                mode,
                ..Default::default()
            }),
        )
        .unwrap();
        let gains = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::LegacyProgressDelta(change) => Some(change.delta),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(gains, expected);
        let mut owners = Vec::new();
        for frame in &result.frames {
            collect_progress_owners(frame, progress_skill, &mut owners);
        }
        if expected.is_empty() {
            assert!(owners.is_empty());
        } else {
            assert_eq!(owners, [source_uid]);
        }
    }
    managers.fight_progress.sync_fight(&mut fight);
    assert_eq!(fight.progress, Some(16));
}

fn collect_progress_owners(frame: &SemanticFrame, progress_skill: i32, owners: &mut Vec<i64>) {
    if let FrameOwner::Skill {
        source_uid,
        skill_id,
        ..
    } = frame.owner
        && skill_id == progress_skill
    {
        owners.push(source_uid);
    }
    for item in &frame.items {
        if let FrameItem::Child(child) = item {
            collect_progress_owners(child, progress_skill, owners);
        }
    }
}

#[test]
fn legacy_progress_rejects_surplus_action_trigger_arguments() {
    use super::{BehaviorConfigError, BehaviorHandler, ChangeHandler};

    let skill_id = 117333503;
    let db = crate::test_support::game_data();
    let catalog = SkillEffectCatalog::from_roots(db, [skill_id], []);
    let mut slot = catalog.get(skill_id).unwrap().slots[0].clone();
    slot.conditions[0].raw_args.push("7".to_owned());
    assert!(matches!(
        ChangeHandler::validate_slot(&slot, "502212#0#7"),
        Err(BehaviorConfigError::Unsupported)
    ));
}

#[test]
fn legacy_progress_initializes_only_at_opening() {
    let skill_id = 104318544;
    let mut fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                passive_skill: vec![skill_id],
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let db = crate::test_support::game_data();
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    let initializer = &catalog.get(skill_id).unwrap().slots[0];
    assert!(initializer.compiled_subscriptions().unwrap().is_empty());
    let cold = SkillEffectCatalog::from_roots(db, [110500101], []);
    let initializer = &cold.get(110500101).unwrap().slots[0];
    assert_eq!(initializer.setup_keys(SetupStage::BattleStart, 0).len(), 1);
    assert!(initializer.compiled_subscriptions().unwrap().is_empty());
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext::default();
    drain::run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        SetupStage::EnterFight,
        0,
    )
    .unwrap();
    managers
        .fight_progress
        .add_legacy(LegacyProgressAdd {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60107, "ProgressChange"),
            },
            amount: 3,
        })
        .unwrap();
    drain::run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        BattleEvent::EntityEntered {
            target_uid: 10,
            entry: EntityEntry::Summoned,
        },
    )
    .unwrap();
    managers.fight_progress.sync_fight(&mut fight);
    assert_eq!(fight.progress, Some(3));
    assert_eq!(fight.progress_max, Some(4));
}

#[test]
fn limbo_progress_counts_committed_allied_conduit_energy() {
    use crate::engine::{
        manager::conduit::{ConduitCommand, ConduitPowerChange, ConduitPowerChangeKind},
        skill::action::{SkillActionEvent, SkillExecutionMode, SkillPhase},
    };

    let progress_skill = 120380040;
    let entity = |uid, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(100),
        ..Default::default()
    };
    let ally = |uid, model_id| FightEntityInfo {
        team_type: Some(1),
        passive_skill: vec![progress_skill],
        ..entity(uid, model_id)
    };
    let mut fight = Fight {
        version: Some(7),
        battle_id: Some(120384700),
        attacker: Some(FightTeam {
            entitys: vec![ally(10, 3149), ally(11, 3149)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                team_type: Some(2),
                ..entity(-1, 3149)
            }],
            ..Default::default()
        }),
        progress: Some(74),
        progress_max: Some(100),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
    assert!(catalog.issues(progress_skill).is_empty());
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    for uid in [10, 11, -1] {
        managers
            .conduit
            .execute(ConduitCommand::SelectGroup {
                source_uid: uid,
                group: 2,
            })
            .unwrap();
    }
    for (source_uid, team) in [(10, 1), (-1, 2)] {
        for power_id in [1, 2] {
            managers
                .conduit
                .execute(ConduitCommand::ChangePower(ConduitPowerChange {
                    origin: crate::engine::skill::rule::CommandOrigin {
                        domain: crate::engine::skill::rule::RuleDomain::Behavior,
                        key: crate::engine::skill::rule::DefinitionKey::new(
                            60291,
                            "AddDevicePower",
                        ),
                    },
                    source_uid,
                    team,
                    power_id,
                    delta: 10,
                    kind: ConduitPowerChangeKind::Standard,
                }))
                .unwrap();
        }
    }

    for (source_uid, group, skill_id, expected) in [
        (10, 2, 31490141, &[8][..]),
        (11, 2, 31490141, &[8][..]),
        (-1, 2, 31490141, &[][..]),
        (10, 2, 31490131, &[][..]),
        (11, 1, 31490121, &[10][..]),
    ] {
        managers
            .conduit
            .execute(ConduitCommand::SelectGroup { source_uid, group })
            .unwrap();
        managers
            .conduit
            .execute(ConduitCommand::BeginSkill {
                source_uid,
                skill_id,
                cost_reduction: 0,
            })
            .unwrap();
        managers
            .conduit
            .execute(ConduitCommand::CommitSkillCost {
                source_uid,
                skill_id,
            })
            .unwrap();
        let result = drain::run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            BattleEvent::SkillAction(SkillActionEvent {
                attack_afflatus: Default::default(),
                trigger: Default::default(),
                source_uid,
                card_index: 0,
                skill_id,
                target_uid: -1,
                target_uids: vec![-1],
                attacked_target_uids: Vec::new(),
                phase: SkillPhase::AfterHit,
                skill_slot: 1,
                is_attack: false,
                rank: 1,
                skill_type: 1,
                effect_tag: 0,
                assassinate: false,
                ignore_riposte: false,
                damage_amount: 0,
                kill_count: 0,
                crit_count: 0,
                guard_break_count: 0,
                additional_moxie: 0,
                extra_skill_kind: 0,
                mode: SkillExecutionMode::Device,
                teammate_injury_count: 0,
                teammate_injury_count_not_reset: 0,
                team_injury_count_round: 0,
                card_enchants: Vec::new(),
                buff_additions: Box::default(),
            }),
        )
        .unwrap();
        managers
            .conduit
            .execute(ConduitCommand::CompleteActivation {
                source_uid,
                skill_id,
            })
            .unwrap();
        let gains = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::LegacyProgressDelta(change) => Some(change.delta),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(gains, expected);
    }
    managers.fight_progress.sync_fight(&mut fight);
    assert_eq!(fight.progress, Some(100));
}

#[test]
fn limbo_progress_gains_after_ally_ultimate() {
    use crate::engine::skill::action::{SkillActionEvent, SkillPhase};

    let progress_skill = 120390032;
    let ultimate_skill = 31200131;
    let basic_skill = 31200114;
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        ex_skill: Some(ultimate_skill),
        current_hp: Some(100),
        ..Default::default()
    };
    let ally = |uid| FightEntityInfo {
        team_type: Some(1),
        passive_skill: vec![progress_skill],
        ..entity(uid)
    };
    let mut fight = Fight {
        version: Some(7),
        battle_id: Some(120393400),
        attacker: Some(FightTeam {
            entitys: vec![ally(10), ally(11)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                team_type: Some(2),
                ..entity(-1)
            }],
            ..Default::default()
        }),
        progress: Some(0),
        progress_max: Some(100),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
    assert!(catalog.issues(progress_skill).is_empty());
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    for (source_uid, skill_id, skill_slot, expected) in [
        (10, ultimate_skill, 3, &[20][..]),
        (10, basic_skill, 1, &[][..]),
        (-1, ultimate_skill, 3, &[][..]),
        (11, ultimate_skill, 3, &[20][..]),
    ] {
        let result = drain::run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            BattleEvent::SkillAction(SkillActionEvent {
                attack_afflatus: Default::default(),
                trigger: Default::default(),
                source_uid,
                card_index: 0,
                skill_id,
                target_uid: -1,
                target_uids: vec![-1],
                attacked_target_uids: Vec::new(),
                phase: SkillPhase::AfterHit,
                skill_slot,
                is_attack: false,
                rank: 1,
                skill_type: 1,
                effect_tag: 0,
                assassinate: false,
                ignore_riposte: false,
                damage_amount: 0,
                kill_count: 0,
                crit_count: 0,
                guard_break_count: 0,
                additional_moxie: 0,
                extra_skill_kind: 0,
                mode: SkillExecutionMode::Active,
                teammate_injury_count: 0,
                teammate_injury_count_not_reset: 0,
                team_injury_count_round: 0,
                card_enchants: Vec::new(),
                buff_additions: Box::default(),
            }),
        )
        .unwrap();
        let gains = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::LegacyProgressDelta(change) => Some(change.delta),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(gains, expected);
        if !expected.is_empty() {
            let mut owners = Vec::new();
            for frame in &result.frames {
                collect_progress_owners(frame, progress_skill, &mut owners);
            }
            assert_eq!(owners, [source_uid]);
        }
    }
    managers.fight_progress.sync_fight(&mut fight);
    assert_eq!(fight.progress, Some(40));
}

#[test]
fn healed_progress_change_grants_progress_up_to_round_limit() {
    crate::test_support::init_config();
    let progress_skill = 9280205;
    let mut fight = Fight {
        progress: Some(0),
        progress_max: Some(100),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![progress_skill],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![progress_skill],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [progress_skill], []);
    assert!(catalog.get(progress_skill).is_some());
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    for (amount, expected) in [
        (100, &[6][..]),
        (0, &[6][..]),
        (0, &[6][..]),
        (100, &[][..]),
    ] {
        let result = drain::run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            BattleEvent::HealResolved(crate::engine::event::payload::HealResolvedEvent {
                source_uid: 11,
                target_uid: 10,
                amount,
                cast: None,
                from_buff: false,
            }),
        )
        .unwrap();
        let gains = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::LegacyProgressDelta(change) => Some(change.delta),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(gains, expected);
        if !expected.is_empty() {
            let mut owners = Vec::new();
            for frame in &result.frames {
                collect_progress_owners(frame, progress_skill, &mut owners);
            }
            assert_eq!(owners, [10]);
        }
    }
    managers.fight_progress.sync_fight(&mut fight);
    assert_eq!(fight.progress, Some(18));
}

#[test]
fn extra_action_progress_change_grants_lucidness_after_ally_extra_action() {
    use super::{BehaviorConfigError, BehaviorHandler, ChangeHandler};
    use crate::engine::{
        event::{kind::EventKind, subscription::SubscriptionKey},
        skill::{
            action::{SkillActionEvent, SkillPhase},
            condition::{
                ParsedCondition, ParsedConditionKind,
                extra::{ExtraActionConditionMode, ExtraSkillKind},
                registry::AFTER_DAMAGE_EXTRA_ACTION_KEY,
            },
            effect::{ParsedBehavior, SkillEffectSlot},
            target::TargetRequest,
        },
    };

    crate::test_support::init_config();
    let progress_skill = 106320102;
    let entity = |uid, team_type, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        passive_skill,
        ..Default::default()
    };
    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 1, vec![progress_skill]),
                entity(11, 1, vec![progress_skill]),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, Vec::new())],
            ..Default::default()
        }),
        progress: Some(0),
        progress_max: Some(100),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
    assert!(catalog.issues(progress_skill).is_empty());
    let slot = &catalog.get(progress_skill).unwrap().slots[0];
    assert_eq!(
        slot.compiled_subscriptions().unwrap(),
        vec![SubscriptionKey::at_phase(
            EventKind::SkillAction,
            AFTER_DAMAGE_EXTRA_ACTION_KEY,
            Some(SkillPhase::AfterDamage),
        )]
    );

    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    for (source_uid, phase, extra_skill_kind, expected) in [
        (
            10,
            SkillPhase::AfterDamage,
            ExtraSkillKind::ExtraAction.id(),
            &[8][..],
        ),
        (
            10,
            SkillPhase::AfterDamage,
            ExtraSkillKind::FollowUp.id(),
            &[8][..],
        ),
        (10, SkillPhase::AfterDamage, 0, &[][..]),
        (
            -1,
            SkillPhase::AfterDamage,
            ExtraSkillKind::ExtraAction.id(),
            &[][..],
        ),
        (
            11,
            SkillPhase::AfterDamage,
            ExtraSkillKind::Riposte.id(),
            &[8][..],
        ),
        (
            10,
            SkillPhase::AfterHit,
            ExtraSkillKind::ExtraAction.id(),
            &[][..],
        ),
    ] {
        let result = drain::run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            BattleEvent::SkillAction(SkillActionEvent {
                attack_afflatus: Default::default(),
                trigger: Default::default(),
                source_uid,
                card_index: 0,
                skill_id: 30040151,
                target_uid: -1,
                target_uids: vec![-1],
                attacked_target_uids: Vec::new(),
                phase,
                skill_slot: 1,
                is_attack: true,
                rank: 1,
                skill_type: 1,
                effect_tag: 1,
                assassinate: false,
                ignore_riposte: false,
                damage_amount: 0,
                kill_count: 0,
                crit_count: 0,
                guard_break_count: 0,
                additional_moxie: 0,
                extra_skill_kind,
                mode: SkillExecutionMode::Active,
                teammate_injury_count: 0,
                teammate_injury_count_not_reset: 0,
                team_injury_count_round: 0,
                card_enchants: Vec::new(),
                buff_additions: Box::default(),
            }),
        )
        .unwrap();
        let gains = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::LegacyProgressDelta(change) => Some(change.delta),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(gains, expected);
        if !expected.is_empty() {
            let mut owners = Vec::new();
            for frame in &result.frames {
                collect_progress_owners(frame, progress_skill, &mut owners);
            }
            assert_eq!(owners, [source_uid]);
        }
    }
    managers.fight_progress.sync_fight(&mut fight);
    assert_eq!(fight.progress, Some(24));

    for (raw, args, kinds, behavior_args) in [
        ("403208#3", vec!["3".into()], vec![3], vec![0, 8]),
        ("403208#1,2", vec!["1,2".into()], vec![1, 2], vec![0, 8]),
        (
            "403208#1#2",
            vec!["1".into(), "2".into()],
            vec![1],
            vec![0, 8],
        ),
        ("403208#1", vec!["1".into()], vec![1], vec![1, 0]),
    ] {
        let mut rejected = SkillEffectSlot::new(
            ParsedBehavior::new(60107, "ProgressChange", behavior_args),
            TargetRequest::self_only(),
        );
        rejected.conditions = vec![ParsedCondition {
            opcode: AFTER_DAMAGE_EXTRA_ACTION_KEY.opcode,
            type_name: AFTER_DAMAGE_EXTRA_ACTION_KEY.type_name.to_owned(),
            kind: ParsedConditionKind::ExtraAction {
                mode: ExtraActionConditionMode::ActiveAction,
                kinds,
            },
            raw_args: args,
        }];
        assert_eq!(
            ChangeHandler::validate_slot(&rejected, raw),
            Err(BehaviorConfigError::Unsupported)
        );
    }
}
