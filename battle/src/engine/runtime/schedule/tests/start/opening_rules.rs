use super::*;
use crate::engine::fight::versions::FightVersion;

#[test]
fn start_schedule_finishes_unconditional_setup_before_round_start() {
    init_config();
    let unconditional = START
        .iter()
        .position(|step| *step == (SetupStage::Unconditional, 0))
        .unwrap();
    let first_round_start = START
        .iter()
        .position(|(stage, _)| *stage == SetupStage::RoundStart)
        .unwrap();

    assert!(!START.contains(&(SetupStage::EnterBattleStatic, 0)));
    assert!(unconditional < first_round_start);
    let sync = START
        .iter()
        .position(|step| *step == (SetupStage::BuffSync, 0))
        .unwrap();
    let late = START
        .iter()
        .position(|step| *step == (SetupStage::RoundStartLate, 0))
        .unwrap();
    let settlement = START
        .iter()
        .position(|step| *step == (SetupStage::RoundStart, 3))
        .unwrap();

    assert!(sync < late && late < settlement);
}

#[test]
fn opening_sync_runs_after_round_settlement_and_before_cards() {
    let settlement = START
        .iter()
        .position(|step| *step == (SetupStage::RoundStart, 3))
        .unwrap();
    let sync = START
        .iter()
        .position(|step| *step == (SetupStage::OpeningSync, 0))
        .unwrap();
    let cards = START
        .iter()
        .position(|step| *step == (SetupStage::CardSetup, 0))
        .unwrap();

    assert!(settlement < sync && sync < cards);
}

#[test]
fn opening_sync_runs_marsha_and_isolde_in_position_order() {
    init_config();

    fn run(marsha_position: i32, isolde_position: i32) -> (Vec<i64>, Vec<i64>) {
        let mut attackers = vec![
            FightEntityInfo {
                uid: Some(10),
                model_id: Some(3127),
                position: Some(marsha_position),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![31270145],
                ..Default::default()
            },
            FightEntityInfo {
                uid: Some(20),
                model_id: Some(3081),
                position: Some(isolde_position),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![30810311],
                buffs: vec![BuffInfo {
                    uid: Some(1002),
                    buff_id: Some(30810101),
                    from_uid: Some(20),
                    ..Default::default()
                }],
                ..Default::default()
            },
        ];
        attackers.sort_by_key(|entity| entity.position);
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: attackers,
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: [-1_i64, -2, -3]
                    .into_iter()
                    .enumerate()
                    .map(|(position, uid)| FightEntityInfo {
                        uid: Some(uid),
                        position: Some(position as i32 + 1),
                        team_type: Some(2),
                        current_hp: Some(100),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let (opening, _) = run_start(
            managers.catalog(),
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
            CardSetup {
                hand: Vec::new(),
                draw_pile: Vec::new(),
                deck_num: 0,
            },
            0,
        )
        .unwrap();

        fn collect_owners(frame: &SemanticFrame, owners: &mut Vec<i64>) {
            if let FrameOwner::Skill {
                source_uid,
                skill_id,
                ..
            } = frame.owner
                && [31270145, 30810311].contains(&skill_id)
                && owners.last() != Some(&source_uid)
            {
                owners.push(source_uid);
            }
            for item in &frame.items {
                if let FrameItem::Child(child) = item {
                    collect_owners(child, owners);
                }
            }
        }

        let mut owners = Vec::new();
        collect_owners(
            opening
                .frames
                .iter()
                .find(|frame| frame.owner == FrameOwner::RoundPhase(RoundPhase::RoundStartSync))
                .expect("opening has a synchronization phase"),
            &mut owners,
        );
        let mut preignition_uids = [10_i64, 20]
            .into_iter()
            .flat_map(|owner_uid| {
                managers
                    .buff
                    .active_for(owner_uid)
                    .filter(|buff| buff.buff_id == Some(4150002))
                    .filter_map(|buff| buff.uid)
            })
            .collect::<Vec<_>>();
        preignition_uids.sort_unstable();
        (owners, preignition_uids)
    }

    let marsha_first = run(1, 2);
    let isolde_first = run(2, 1);

    assert_eq!(marsha_first.0, [10, 20]);
    assert_eq!(isolde_first.0, [20, 10]);
    assert_eq!(marsha_first.1, [1016, 1017]);
    assert_eq!(isolde_first.1, [1013, 1014]);
}

fn collect_effects_of_type<'a>(
    effect: &'a sonettobuf::ActEffect,
    effect_type: i32,
    matches: &mut Vec<&'a sonettobuf::ActEffect>,
) {
    if effect.effect_type == Some(effect_type) {
        matches.push(effect);
    }
    if let Some(step) = &effect.fight_step {
        for nested in &step.act_effect {
            collect_effects_of_type(nested, effect_type, matches);
        }
    }
}

fn step_contains_effect(step: &sonettobuf::FightStep, effect_type: i32) -> bool {
    let mut matches = Vec::new();
    for effect in &step.act_effect {
        collect_effects_of_type(effect, effect_type, &mut matches);
    }
    !matches.is_empty()
}

fn step_contains_effect_delta(step: &sonettobuf::FightStep, effect_type: i32, delta: i32) -> bool {
    let mut matches = Vec::new();
    for effect in &step.act_effect {
        collect_effects_of_type(effect, effect_type, &mut matches);
    }
    matches
        .into_iter()
        .any(|effect| effect.effect_num1 == Some(delta))
}

fn step_contains_act(step: &sonettobuf::FightStep, act_id: i32) -> bool {
    step.act_id == Some(act_id)
        || step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .any(|nested| step_contains_act(nested, act_id))
}

fn step_deletes_buff(step: &sonettobuf::FightStep, buff_id: i32) -> bool {
    step.act_effect.iter().any(|effect| {
        (effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
            && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(buff_id))
            || effect
                .fight_step
                .as_ref()
                .is_some_and(|nested| step_deletes_buff(nested, buff_id))
    })
}

fn count_frame_changes(
    frame: &SemanticFrame,
    predicate: impl Copy + Fn(&BattleChange) -> bool,
) -> usize {
    frame
        .items
        .iter()
        .map(|item| match item {
            FrameItem::Change(change) => usize::from(predicate(change)),
            FrameItem::Child(child) => count_frame_changes(child, predicate),
            FrameItem::Cue(_) => 0,
        })
        .sum()
}

#[test]
fn opening_resets_conduit_after_shadow_cloak_before_baby_tooth() {
    use crate::engine::manager::conduit::ConduitChange;
    use crate::engine::skill::buff_act::raspberry::CapacityResult;

    init_config();
    let defender = FightEntityInfo {
        uid: Some(-1),
        team_type: Some(2),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3053),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    passive_skill: vec![30530150, 30530151],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    ..Default::default()
                },
            ],
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    for target in [10, 20] {
        managers
            .buff
            .add(&managers.hp, 20, target, 31250151, 0)
            .unwrap();
    }
    let (opening, _) = run_start(
        managers.catalog(),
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
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();
    let capacities = opening
        .outcomes
        .iter()
        .enumerate()
        .filter_map(|(index, outcome)| {
            matches!(outcome, RuleOutcome::RaspberryCapacity(result)
                if matches!(result.as_ref(), CapacityResult::Applied(_)))
            .then_some(index)
        })
        .collect::<Vec<_>>();
    let resets = opening
        .outcomes
        .iter()
        .enumerate()
        .filter_map(|(index, outcome)| {
            matches!(
                outcome,
                RuleOutcome::Conduit(ConduitChange::PowersReset { team: 1 })
            )
            .then_some(index)
        })
        .collect::<Vec<_>>();
    assert_eq!(capacities.len(), 2);
    assert_eq!(resets.len(), 1);
    assert!(capacities[1] < resets[0]);
    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&opening.frames, FightVersion::V7)
            .unwrap();
    let reset_step = steps
        .iter()
        .position(|step| {
            step_contains_effect(
                step,
                sonettobuf::effect_type_enum::EffectType::Devicepowerclear as i32,
            )
        })
        .unwrap();
    let consume_step = steps
        .iter()
        .position(|step| step_deletes_buff(step, 30530201))
        .unwrap();
    assert!(reset_step < consume_step);
}

#[test]
fn opening_health_lane_requires_authored_effect_time() {
    use crate::engine::event::subscription::ReactionTiming;

    let before_clear = drain::ReactionLane::Opening(drain::OpeningRoundStartLane::HealthSettlement);
    let after_clear = drain::ReactionLane::Opening(drain::OpeningRoundStartLane::BeforeSettlement);
    let admits = |lane: drain::ReactionLane, effect_time| {
        lane.accepts_buff_act(
            1042,
            "Raspberry",
            Some(effect_time),
            ReactionTiming::Immediate,
        )
    };
    assert!(admits(before_clear, 103));
    assert!(!admits(before_clear, 104));
    assert!(!admits(after_clear, 103));
    assert!(admits(after_clear, 104));
}

#[test]
fn version_seven_opening_health_settles_before_round_start_battle_rule_and_conduit_clear() {
    use crate::engine::fight::rules::{ATTACKER_SIDE_UID, OwnedBattleSkill};

    init_config();
    let battle_rule = 116385000;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3125),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(10000),
                attr: Some(HeroAttribute {
                    hp: Some(10000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    buff_id: Some(31250151),
                    from_uid: Some(10),
                    uid: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(10000),
                attr: Some(HeroAttribute {
                    hp: Some(10000),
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
    managers.battle_rule.extend_owned_skills([OwnedBattleSkill {
        owner_uid: ATTACKER_SIDE_UID,
        skill_id: battle_rule,
    }]);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [battle_rule], [31250151]);
    let (start, _) = run_start(
        managers.catalog(),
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
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let loss_idx = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Hp(exec) if exec.changes.hp.is_some() && exec.changes.max_hp.is_none()
            )
        })
        .expect("opening Shadow Friend (1042) must emit opening HP loss");
    let capacity_idx = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::RaspberryCapacity(result)
                    if matches!(
                        result.as_ref(),
                        crate::engine::skill::buff_act::raspberry::CapacityResult::Applied(_)
                    )
            )
        })
        .expect("opening Shadow Friend (1042) must emit capacity MaxHp change");
    let rule_buff_idx = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Buff(change)
                    if change.change.added.as_ref().is_some_and(|grant| grant.buff.buff_id == Some(31440113))
            )
        })
        .expect("Conduit Environment (116385000) must grant Conduit Calibration I (31440113)");
    let conduit_clear_idx = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Conduit(
                    crate::engine::manager::conduit::ConduitChange::PowersReset { team: 1 }
                )
            )
        })
        .expect("attacker action phase start must emit DEVICEPOWERCLEAR");

    assert!(
        loss_idx < capacity_idx
            && capacity_idx < rule_buff_idx
            && rule_buff_idx < conduit_clear_idx,
        "expected opening health loss < capacity < battle rule 116385000 < DEVICEPOWERCLEAR, got {loss_idx}, {capacity_idx}, {rule_buff_idx}, {conduit_clear_idx}"
    );

    let is_opening_loss = |change: &BattleChange| {
        matches!(
            change,
            BattleChange::Hp(changes) if changes.hp.is_some() && changes.max_hp.is_none()
        )
    };
    let is_capacity = |change: &BattleChange| matches!(change, BattleChange::RaspberryCapacity(_));
    let is_rule_buff = |change: &BattleChange| {
        matches!(
            change,
            BattleChange::Buff(result)
                if result
                    .change
                    .added
                    .as_ref()
                    .is_some_and(|grant| grant.buff.buff_id == Some(31440113))
        )
    };
    let is_conduit_clear = |change: &BattleChange| {
        matches!(
            change,
            BattleChange::Conduit(
                crate::engine::manager::conduit::ConduitChange::PowersReset { team: 1 }
            )
        )
    };

    let loss_frame_idx = start
        .frames
        .iter()
        .position(|frame| count_frame_changes(frame, is_opening_loss) > 0)
        .expect("opening HP loss must belong to a root frame");
    let settlement_frame_idx = start
        .frames
        .iter()
        .position(|frame| {
            frame.owner == FrameOwner::RoundPhase(RoundPhase::RoundStartSettlement)
                && count_frame_changes(frame, is_capacity) > 0
                && count_frame_changes(frame, is_rule_buff) > 0
                && count_frame_changes(frame, is_conduit_clear) > 0
        })
        .expect(
            "capacity, battle rule 116385000, and DEVICEPOWERCLEAR must share one RoundStartSettlement frame",
        );
    assert!(
        loss_frame_idx < settlement_frame_idx,
        "expected opening health loss frame ({loss_frame_idx}) before shared RoundStartSettlement frame ({settlement_frame_idx})"
    );
}

#[test]
fn v7_opening_health_loss_precedes_stage_102_and_capacity_precedes_stage_103() {
    init_config();
    let life_shield_skill = 119391091;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3125),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(10000),
                attr: Some(HeroAttribute {
                    hp: Some(10000),
                    ..Default::default()
                }),
                passive_skill: vec![life_shield_skill],
                buffs: vec![sonettobuf::BuffInfo {
                    buff_id: Some(31250151),
                    from_uid: Some(10),
                    uid: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(10000),
                attr: Some(HeroAttribute {
                    hp: Some(10000),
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
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [life_shield_skill], [31250151]);
    let (start, _) = run_start(
        managers.catalog(),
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
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    // Committed state: Life Shield calculated from pre-capacity Max HP (10000 * 15% = 1500),
    // duration ticked from 3 to 2 during stage-103 RoundStartSettlement, and capacity raised Max HP.
    assert!(
        managers.hp.max(10) > 10000,
        "expected opening 1042 capacity to raise Max HP above 10000, got {}",
        managers.hp.max(10)
    );
    let shield_buff = managers
        .buff
        .active_for(10)
        .find(|buff| buff.buff_id == Some(life_shield_skill))
        .expect("Life Shield (119391091) must remain active after opening");
    assert_eq!(shield_buff.duration, Some(2));
    assert_eq!(managers.hp.shield(10), 1500);

    let loss_idx = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Hp(exec) if exec.changes.hp.is_some() && exec.changes.max_hp.is_none()
            )
        })
        .expect("opening Shadow Friend (1042) must emit opening HP loss");
    let shield_add_idx = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Shield(change)
                    if change.buff.as_ref().is_some_and(|buff| {
                        buff.change
                            .added
                            .as_ref()
                            .is_some_and(|grant| grant.buff.buff_id == Some(life_shield_skill))
                    })
            )
        })
        .expect("stage-102 Life Shield (119391091) must grant Shield buff");
    let capacity_idx = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::RaspberryCapacity(result)
                    if matches!(
                        result.as_ref(),
                        crate::engine::skill::buff_act::raspberry::CapacityResult::Applied(_)
                    )
            )
        })
        .expect("opening Shadow Friend (1042) must emit capacity MaxHp change");
    let shield_tick_idx = start
        .outcomes
        .iter()
        .position(|outcome| match outcome {
            RuleOutcome::Buff(change) => change.change.refreshed.iter().any(|entry| {
                entry.after.buff_id == Some(life_shield_skill) && entry.after.duration == Some(2)
            }),
            RuleOutcome::BuffBatch(changes) => changes.iter().any(|change| {
                change.change.refreshed.iter().any(|entry| {
                    entry.after.buff_id == Some(life_shield_skill)
                        && entry.after.duration == Some(2)
                })
            }),
            _ => false,
        })
        .expect("stage-103 duration settlement must tick Life Shield (119391091) to duration 2");
    let conduit_clear_idx = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Conduit(
                    crate::engine::manager::conduit::ConduitChange::PowersReset { team: 1 }
                )
            )
        })
        .expect("attacker action phase start must emit DEVICEPOWERCLEAR");

    assert!(
        loss_idx < shield_add_idx
            && shield_add_idx < capacity_idx
            && capacity_idx < shield_tick_idx
            && shield_tick_idx < conduit_clear_idx,
        "expected loss < stage-102 shield < capacity < stage-103 duration tick < DEVICEPOWERCLEAR, got {loss_idx}, {shield_add_idx}, {capacity_idx}, {shield_tick_idx}, {conduit_clear_idx}"
    );

    let is_opening_loss = |change: &BattleChange| {
        matches!(
            change,
            BattleChange::Hp(changes) if changes.hp.is_some() && changes.max_hp.is_none()
        )
    };
    let is_shield_add = |change: &BattleChange| {
        matches!(
            change,
            BattleChange::Shield(result)
                if result.buff.as_ref().is_some_and(|buff| {
                    buff.change
                        .added
                        .as_ref()
                        .is_some_and(|grant| grant.buff.buff_id == Some(life_shield_skill))
                })
        )
    };
    let is_capacity = |change: &BattleChange| matches!(change, BattleChange::RaspberryCapacity(_));
    let is_shield_tick = |change: &BattleChange| {
        matches!(
            change,
            BattleChange::Buff(result)
                if result.change.refreshed.iter().any(|entry| {
                    entry.after.buff_id == Some(life_shield_skill)
                        && entry.after.duration == Some(2)
                })
        )
    };
    let is_conduit_clear = |change: &BattleChange| {
        matches!(
            change,
            BattleChange::Conduit(
                crate::engine::manager::conduit::ConduitChange::PowersReset { team: 1 }
            )
        )
    };

    let loss_frame_idx = start
        .frames
        .iter()
        .position(|frame| {
            count_frame_changes(frame, is_opening_loss) > 0
                && count_frame_changes(frame, is_shield_add) > 0
        })
        .expect("opening HP loss and stage-102 Life Shield must share one opening loss frame");
    let settlement_frame_idx = start
        .frames
        .iter()
        .position(|frame| {
            frame.owner == FrameOwner::RoundPhase(RoundPhase::RoundStartSettlement)
                && count_frame_changes(frame, is_capacity) > 0
                && count_frame_changes(frame, is_shield_tick) > 0
                && count_frame_changes(frame, is_conduit_clear) > 0
        })
        .expect(
            "1042 capacity, stage-103 duration tick, and DEVICEPOWERCLEAR must share one RoundStartSettlement frame",
        );
    assert!(
        loss_frame_idx < settlement_frame_idx,
        "expected opening loss frame ({loss_frame_idx}) before shared RoundStartSettlement frame ({settlement_frame_idx})"
    );
}

#[test]
fn version_seven_opening_checks_round_start_skills_before_reset_and_buff_acts() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3053),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![30530150, 30530151],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3039),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![303901431],
                    ..Default::default()
                },
            ],
            device_area: Some(Default::default()),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let (start, _) = run_start(
        managers.catalog(),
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
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();
    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&start.frames, FightVersion::V7)
            .unwrap();
    let call = steps
        .iter()
        .position(|step| step_contains_act(step, 305301511))
        .unwrap();
    let reset = steps
        .iter()
        .position(|step| {
            step_contains_effect(
                step,
                sonettobuf::effect_type_enum::EffectType::Devicepowerclear as i32,
            )
        })
        .unwrap();
    let consume = steps
        .iter()
        .position(|step| step_deletes_buff(step, 30530201))
        .unwrap();
    let late_energy = steps
        .iter()
        .position(|step| {
            step_contains_effect_delta(
                step,
                sonettobuf::effect_type_enum::EffectType::Teamenergychange as i32,
                1,
            )
        })
        .unwrap();
    let removes_baby_tooth = |change: &BattleChange| {
        matches!(
            change,
            BattleChange::Buff(result)
                if result
                    .change
                    .removed
                    .iter()
                    .any(|removed| removed.buff.buff_id == Some(30530201))
        )
    };
    let adds_team_energy = |change: &BattleChange| {
        matches!(
            change,
            BattleChange::Gauge(change)
                if change.key.kind == crate::engine::manager::gauge::GaugeKind::TeamEnergy
                    && change.applied_delta == 1
                    && change.origin.domain == RuleDomain::Behavior
                    && change.origin.key
                        == DefinitionKey::new(60264, "PerTypeBuffAddEnergyToTeam")
        )
    };
    let reaction = start
        .frames
        .iter()
        .find(|frame| count_frame_changes(frame, removes_baby_tooth) == 1)
        .expect("opening reaction consumes Baby Tooth");
    assert_eq!(
        start
            .frames
            .iter()
            .map(|frame| count_frame_changes(frame, adds_team_energy))
            .sum::<usize>(),
        1,
        "An-an Lee contributes exactly one team energy change"
    );
    assert_eq!(
        count_frame_changes(reaction, adds_team_energy),
        1,
        "An-an Lee's late setup remains nested in the Baby Tooth reaction"
    );
    let call_before_reset = call < reset
        || (call == reset
            && steps[call].act_effect.iter().position(|effect| {
                effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|step| step_contains_act(step, 305301511))
            }) < steps[reset].act_effect.iter().position(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Devicepowerclear as i32)
            }));

    assert!(
        call_before_reset && reset < consume && consume == late_energy,
        "call={call} reset={reset} consume={consume} late_energy={late_energy}"
    );
}

#[test]
fn anjo_contract_is_offered_once_during_opening_and_not_on_later_rounds() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3100),
                    position: Some(1),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![31000141],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3086),
                    position: Some(2),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let subscribers = crate::engine::event::dispatcher::dispatch_compiled_setup(
        &pool,
        &managers,
        &catalog,
        SetupStage::EnterBattleStatic,
        0,
        None,
    )
    .unwrap();
    assert_eq!(subscribers.len(), 1);
    assert_eq!(subscribers[0].0.owner_uid, 10);
    assert_eq!(subscribers[0].0.skill_id, 31000141);
    let mut determinism = RoundDeterminism::default();
    let (opening, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let contract_type = sonettobuf::effect_type_enum::EffectType::Notifiyherocontract as i32;
    let opening_steps =
        crate::engine::packet::timeline::project_wire_fixture(&opening.frames, FightVersion::V7)
            .unwrap();
    let mut opening_contracts = Vec::new();
    for effect in opening_steps.iter().flat_map(|step| &step.act_effect) {
        collect_effects_of_type(effect, contract_type, &mut opening_contracts);
    }
    assert_eq!(opening_contracts.len(), 1);
    assert_eq!(opening_contracts[0].target_id, Some(10));
    assert_eq!(opening_contracts[0].config_effect, Some(60092));
    assert_eq!(opening_contracts[0].reserve_str.as_deref(), Some("20"));
    assert!(managers.contract.selection_origin(10, 20).is_some());
    let enter_fight_deal = sonettobuf::effect_type_enum::EffectType::Enterfightdeal as i32;
    let deck_count = sonettobuf::effect_type_enum::EffectType::Carddecknum as i32;
    let enter_fight_deal = opening_steps
        .iter()
        .position(|step| step_contains_effect(step, enter_fight_deal))
        .unwrap();
    let deck_counts = opening_steps
        .iter()
        .enumerate()
        .filter(|(_, step)| step_contains_effect(step, deck_count))
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    let contract = opening_steps
        .iter()
        .position(|step| step_contains_effect(step, contract_type))
        .unwrap();
    assert_eq!(deck_counts.len(), 2);
    assert_eq!(
        opening_steps[deck_counts[0]]
            .act_effect
            .iter()
            .filter(|effect| effect.effect_type == Some(deck_count))
            .count(),
        1
    );
    assert_eq!(
        opening_steps[deck_counts[1]]
            .act_effect
            .iter()
            .filter(|effect| effect.effect_type == Some(deck_count))
            .count(),
        1
    );
    assert!(enter_fight_deal < deck_counts[0]);
    assert!(deck_counts[0] < contract && contract < deck_counts[1]);

    for round in [2, 3] {
        let (transition, _) = run_round_start_split(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: round,
                ..Default::default()
            },
            1,
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_wire_fixture(
            &transition.frames,
            FightVersion::V7,
        )
        .unwrap();
        let mut contracts = Vec::new();
        for effect in steps.iter().flat_map(|step| &step.act_effect) {
            collect_effects_of_type(effect, contract_type, &mut contracts);
        }
        assert!(
            contracts.is_empty(),
            "round {round} repeated the entry-only Contract offer"
        );
        assert!(managers.contract.selection_origin(10, 20).is_some());
    }
}

#[test]
fn early_round_start_precedes_condition_priorities() {
    assert_eq!(
        ROUND_START_BEFORE_DURATION_SETUP,
        &[
            (SetupStage::RoundStart, -1),
            (SetupStage::RoundStartCondition, 101),
            (SetupStage::RoundStartCondition, 102),
        ]
    );
    assert!(
        START
            .iter()
            .position(|step| *step == (SetupStage::RoundStart, -1))
            < START
                .iter()
                .position(|step| *step == (SetupStage::RoundStartCondition, 102))
    );
}

#[test]
fn configured_special_temp_card_runs_during_the_opening_round_start_card_event() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3114),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(12),
                    buff_id: Some(31140143),
                    from_uid: Some(10),
                    layer: Some(1),
                    duration: Some(1),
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
    let catalog = SkillEffectCatalog::default();
    let (start, _) = run_start(
        managers.catalog(),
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
        CardSetup {
            hand: (0..7)
                .map(|index| CardInfo {
                    uid: Some(10),
                    skill_id: Some(100 + index),
                    ..Default::default()
                })
                .collect(),
            draw_pile: Vec::new(),
            deck_num: 48,
        },
        7,
    )
    .unwrap();

    assert!(
        managers.card.hand().iter().any(|card| {
            card.skill_id == Some(31140151) && card.uid == Some(0) && card.temp_card == Some(true)
        }),
        "hand={:?} active_features={:?}",
        managers.card.hand(),
        managers.buff.active_features(&managers.hp),
    );
    assert!(!managers.buff.has_buff_id(10, 31140143));
    let steps = crate::engine::packet::timeline::project_test(&start.frames).unwrap();
    let temp = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .find_map(|effect| effect.fight_step.as_ref())
        .unwrap();
    assert_eq!(
        temp.act_effect
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(sonettobuf::effect_type_enum::EffectType::Spcardadd as i32),
            Some(sonettobuf::effect_type_enum::EffectType::Changetotempcard as i32),
        ]
    );
    assert_eq!(temp.act_effect[1].reserve_str.as_deref(), Some("8"));
    assert!(steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                && effect.target_id == Some(10)
                && effect.config_effect == Some(0)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31140143)
                && effect.buff.as_ref().and_then(|buff| buff.layer) == Some(1)
        })
    }));
}

#[test]
fn buff_gated_skill_rule_runs_during_the_opening_round_start_card_event() {
    init_config();
    let (fight, catalog) = buff_gated_generic_temp_card_fixture();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let (start, _) = run_start(
        managers.catalog(),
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
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        1,
    )
    .unwrap();

    assert_buff_gated_generic_temp_card(&managers, &start);
}

#[test]
fn configured_hero_temp_card_uses_the_live_group_rank_and_projection() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3070),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![307001172, 307001182, 307001192],
                buffs: vec![BuffInfo {
                    uid: Some(1444),
                    buff_id: Some(307002612),
                    from_uid: Some(10),
                    duration: Some(0),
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
    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 4,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 48,
        },
        7,
    )
    .unwrap();

    assert!(managers.card.hand().iter().any(|card| {
        card.skill_id == Some(307001182)
            && card.uid == Some(10)
            && card.temp_card == Some(true)
            && card.card_type == Some(0)
    }));
    assert!(!managers.buff.has_buff_id(10, 307002612));

    fn collect_card_effects<'a>(
        effect: &'a sonettobuf::ActEffect,
        effects: &mut Vec<&'a sonettobuf::ActEffect>,
    ) {
        if matches!(
            effect.effect_type,
            Some(
                value
            ) if value == sonettobuf::effect_type_enum::EffectType::Addhandcard as i32
                || value
                    == sonettobuf::effect_type_enum::EffectType::Changetotempcard as i32
        ) {
            effects.push(effect);
        }
        if let Some(step) = &effect.fight_step {
            for nested in &step.act_effect {
                collect_card_effects(nested, effects);
            }
        }
    }
    let steps = crate::engine::packet::timeline::project_test(&start.frames).unwrap();
    let mut effects = Vec::new();
    for effect in steps.iter().flat_map(|step| &step.act_effect) {
        collect_card_effects(effect, &mut effects);
    }
    assert_eq!(effects.len(), 1);
    let effect = effects[0];
    assert_eq!(
        effect.effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32)
    );
    assert_eq!(effect.target_id, Some(10));
    assert_eq!(effect.team_type, Some(1));
    assert!(effect.card_info.as_ref().is_some_and(|card| {
        card.skill_id == Some(307001182)
            && card.temp_card == Some(true)
            && card.hero_id == Some(3070)
            && card.card_type == Some(0)
    }));
}

#[test]
fn hero_temp_card_buff_with_round_duration_stays_active_after_generating() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3155),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![31552111, 31552112, 31552113],
                buffs: vec![BuffInfo {
                    uid: Some(1226),
                    buff_id: Some(31550010),
                    from_uid: Some(10),
                    duration: Some(2),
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
    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 3,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 52,
        },
        7,
    )
    .unwrap();

    assert!(managers.card.hand().iter().any(|card| {
        card.skill_id == Some(31552113)
            && card.uid == Some(10)
            && card.temp_card == Some(true)
            && card.card_type == Some(0)
    }));
    assert!(managers.buff.has_buff_id(10, 31550010));
    let steps = crate::engine::packet::timeline::project_test(&start.frames).unwrap();
    assert!(steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.fight_step.as_ref().is_some_and(|nested| {
                nested.act_effect.iter().any(|inner| {
                    inner.effect_type
                        == Some(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32)
                        && inner.card_info.as_ref().is_some_and(|card| {
                            card.skill_id == Some(31552113)
                                && card.temp_card == Some(true)
                                && card.card_type == Some(0)
                        })
                })
            })
        })
    }));
}

#[test]
fn configured_skill3_buff_adds_the_captured_card_and_removes_its_carrier() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3124),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(1622),
                    buff_id: Some(312451467),
                    from_uid: Some(10),
                    duration: Some(1),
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
    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 48,
        },
        7,
    )
    .unwrap();

    let card = managers
        .card
        .hand()
        .iter()
        .find(|card| card.skill_id == Some(312451036))
        .expect("configured Skill 3 card is added to the hand");
    assert_eq!(card.uid, Some(10));
    assert_eq!(card.hero_id, Some(3124));
    assert_eq!(card.temp_card, Some(true));
    assert_eq!(
        card.card_type,
        Some(sonettobuf::card_info::CardType::Skill3 as i32)
    );
    assert!(!managers.buff.has_buff_id(10, 312451467));

    fn captured_step(effect: &sonettobuf::ActEffect) -> Option<&sonettobuf::FightStep> {
        let step = effect.fight_step.as_ref()?;
        if step.act_id == Some(312451467)
            && step.from_id == Some(10)
            && step.to_id == Some(10)
            && step.act_effect.iter().any(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32)
            })
        {
            return Some(step);
        }
        step.act_effect.iter().find_map(captured_step)
    }
    let steps = crate::engine::packet::timeline::project_test(&start.frames).unwrap();
    let nested = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .find_map(captured_step)
        .expect("configured Skill 3 uses the carrier-owned nested frame");
    let card_effect = nested
        .act_effect
        .iter()
        .find(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32)
        })
        .unwrap();
    assert_eq!(card_effect.target_id, Some(10));
    assert_eq!(card_effect.effect_num, Some(0));
    assert_eq!(card_effect.reserve_id, Some(0));
    assert_eq!(card_effect.team_type, Some(1));
    assert!(card_effect.card_info_list.is_empty());
    assert!(card_effect.card_info.as_ref().is_some_and(|card| {
        card.uid == Some(10)
            && card.skill_id == Some(312451036)
            && card.hero_id == Some(3124)
            && card.temp_card == Some(true)
            && card.card_type == Some(sonettobuf::card_info::CardType::Skill3 as i32)
    }));
    assert!(steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                && effect.target_id == Some(10)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(312451467)
                && effect.buff.as_ref().and_then(|buff| buff.uid) == Some(1622)
        })
    }));
}

#[test]
fn twins_round_start_passive_adds_the_captured_precast_card() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![116385685],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [116385685], []);
    assert!(catalog.get(116385685).is_some());
    assert!(
        !crate::engine::event::dispatcher::dispatch_compiled_setup(
            &pool,
            &managers,
            &catalog,
            SetupStage::RoundStartCondition,
            101,
            None,
        )
        .unwrap()
        .is_empty()
    );
    let start = crate::engine::runtime::drain::run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        SetupStage::RoundStartCondition,
        101,
    )
    .unwrap();

    assert!(managers.card.hand().iter().any(|card| {
        card.skill_id == Some(31446013) && card.uid == Some(0) && card.temp_card == Some(true)
    }));
    fn has_precast(effect: &sonettobuf::ActEffect) -> bool {
        (effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Addsphandcard as i32)
            && effect.target_id == Some(10)
            && effect.effect_num == Some(31446013)
            && effect.config_effect == Some(60300)
            && effect.effect_num1 == Some(116385685)
            && effect.reserve_id == Some(3149)
            && effect.card_info.as_ref().is_some_and(|card| {
                card.skill_id == Some(31446013) && card.temp_card == Some(true)
            }))
            || effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_effect.iter().any(has_precast))
    }
    let steps = crate::engine::packet::timeline::project_test(&start.frames).unwrap();
    assert!(
        steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .any(has_precast)
    );
}

fn harmonization_after_rouge2_chance(mode_data: &str, roll: i32) -> i32 {
    init_config();
    let fight = Fight {
        version: Some(7),
        custom_data: vec![sonettobuf::CustomData {
            r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
            data: Some(mode_data.to_owned()),
        }],
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                team_type: Some(1),
                current_hp: Some(100),
                ex_point: Some(70),
                ex_point_max: Some(100),
                passive_skill: vec![103377010],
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
        crate::engine::runtime::determinism::ConditionRandomChoice {
            skill_id: 103377010,
            source_uid: 10,
            opcode: 1022101,
            roll,
        },
    ]);

    crate::engine::runtime::drain::run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        SetupStage::RoundStartCondition,
        101,
    )
    .unwrap();

    managers.ex_point.get(10)
}

#[test]
fn rouge2_chance_scales_with_the_careers_recommended_attributes() {
    // Recommended attributes 101..=105 sum to 49; multiplier 12 gives a 588 threshold.
    const MODE_DATA: &str =
        r#"{"career":4,"attrFinalVal":{"101":6,"102":16,"103":12,"104":4,"105":11,"106":4}}"#;

    assert_eq!(harmonization_after_rouge2_chance(MODE_DATA, 500), 100);
    assert_eq!(harmonization_after_rouge2_chance(MODE_DATA, 600), 70);
}

#[test]
fn rouge2_chance_fails_closed_without_a_known_career() {
    const ATTRIBUTES: &str = r#""attrFinalVal":{"101":6,"102":16,"103":12,"104":4,"105":11}"#;

    for mode_data in [
        format!("{{{ATTRIBUTES}}}"),
        format!(r#"{{"career":99,{ATTRIBUTES}}}"#),
    ] {
        assert_eq!(harmonization_after_rouge2_chance(&mode_data, 0), 70);
    }
}

#[test]
fn side_owned_round_start_skill_only_runs_for_the_scheduled_side() {
    init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        position: Some(1),
        team_type: Some(team_type),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.battle_rule.extend_owned_skills([
        crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
            skill_id: 40,
        },
        crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid: crate::engine::fight::rules::DEFENDER_SIDE_UID,
            skill_id: 41,
        },
    ]);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![31490001]),
        TargetRequest {
            code: 124,
            raw: Vec::new(),
        },
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 101,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    for skill_id in [40, 41] {
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: vec![slot.clone()],
        });
    }

    run_start(
        managers.catalog(),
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
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    assert!(managers.buff.has_buff_id(10, 31490001));
    assert!(!managers.buff.has_buff_id(-1, 31490001));
}

#[test]
fn twins_battle_rule_unlocks_the_precast_card_after_two_round_starts() {
    init_config();
    let fight = Fight {
        battle_id: Some(116385108),
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(200),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(1000),
                    buff_id: Some(116385679),
                    from_uid: Some(-1),
                    layer: Some(1),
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
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    assert!(
        managers
            .battle_rule
            .owned_skills()
            .any(|owned| owned == (crate::engine::fight::rules::ATTACKER_SIDE_UID, 116385684))
    );

    run_start(
        managers.catalog(),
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
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    assert!(managers.buff.has_buff_id(10, 116385669));
    assert!(
        !managers
            .card
            .hand()
            .iter()
            .any(|card| { card.skill_id == Some(31446013) && card.temp_card == Some(true) })
    );

    managers.begin_round();
    run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        1,
    )
    .unwrap();

    assert!(managers.buff.has_buff_id(10, 116385670));
    assert!(managers.card.hand().iter().any(|card| {
        card.skill_id == Some(31446013) && card.uid == Some(0) && card.temp_card == Some(true)
    }));
}

#[test]
fn opening_round_start_card_precedes_card_setup() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3116),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                skill_group1: vec![31160111, 31160112, 31160113],
                skill_group2: vec![31160121, 31160122, 31160123],
                passive_skill: vec![31160141, 370002010],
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
    determinism.enqueue_hand_rank_choices([crate::engine::runtime::determinism::HandRankChoice {
        opcode: 50011,
        owner_uid: 10,
        hand_index: 0,
    }]);

    let result = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                hero_id: Some(3116),
                skill_id: Some(31160121),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        },
        1,
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.0.frames).unwrap();
    let mut flat = Vec::new();
    fn collect(step: &sonettobuf::FightStep, out: &mut Vec<i32>) {
        for effect in &step.act_effect {
            if let Some(effect_type) = effect.effect_type {
                out.push(effect_type);
            }
            if let Some(child) = &effect.fight_step {
                collect(child, out);
            }
        }
    }
    for step in &steps {
        collect(step, &mut flat);
    }
    let add_hand = flat
        .iter()
        .position(|&effect_type| {
            effect_type == sonettobuf::effect_type_enum::EffectType::Addhandcard as i32
        })
        .expect("950 adds rank-1 Hiss! at RoundStartCard");
    let level_change = flat
        .iter()
        .position(|&effect_type| {
            effect_type == sonettobuf::effect_type_enum::EffectType::Cardlevelchange as i32
        })
        .unwrap_or_else(|| panic!("370002010 upgrades a hand card at CardSetup; flat={flat:?}"));
    assert!(add_hand < level_change);
}
