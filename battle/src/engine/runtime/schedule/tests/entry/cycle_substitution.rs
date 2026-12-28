use super::*;
use crate::engine::fight::versions::FightVersion;

const PASSIVE: i32 = 116_320_000;

fn entity(uid: i64, position: i32, buffed: bool) -> FightEntityInfo {
    FightEntityInfo {
        uid: Some(uid),
        model_id: Some(116_320_003),
        team_type: Some(2),
        current_hp: Some(100),
        position: Some(position),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        passive_skill: vec![PASSIVE],
        buffs: buffed
            .then(|| BuffInfo {
                uid: Some(uid.unsigned_abs() as i64),
                buff_id: Some(PASSIVE),
                from_uid: Some(uid),
                ..Default::default()
            })
            .into_iter()
            .collect(),
        ..Default::default()
    }
}

fn collect_roster_effects(
    step: &sonettobuf::FightStep,
    effects: &mut Vec<sonettobuf::effect_type_enum::EffectType>,
) {
    for effect in &step.act_effect {
        if let Some(kind) = effect
            .effect_type
            .and_then(|value| sonettobuf::effect_type_enum::EffectType::try_from(value).ok())
            && matches!(
                kind,
                sonettobuf::effect_type_enum::EffectType::Changehero
                    | sonettobuf::effect_type_enum::EffectType::Callmonstertosub
                    | sonettobuf::effect_type_enum::EffectType::Removemonstersub
            )
        {
            effects.push(kind);
        }
        if let Some(child) = &effect.fight_step {
            collect_roster_effects(child, effects);
        }
    }
}

fn collect_cycle_grants(frame: &SemanticFrame, owner: i64, grants: &mut Vec<()>) {
    for item in &frame.items {
        match item {
            FrameItem::Change(change)
                if matches!(change.as_ref(), BattleChange::Buff(change)
                if change.change.added.as_ref().is_some_and(|added|
                    added.source_uid == owner && added.target_uid == owner
                    && added.buff.buff_id == Some(PASSIVE))) =>
            {
                grants.push(())
            }
            FrameItem::Child(child) => collect_cycle_grants(child, owner, grants),
            _ => {}
        }
    }
}

#[test]
fn a_cycle_reserve_enters_after_the_action_without_promoting_ordinary_deaths() {
    use crate::engine::{
        fight::rules::ATTACKER_SIDE_UID,
        manager::{
            buff::{BuffCommand, BuffGrant},
            entity::{EntityCommand, EntityOperation},
        },
        skill::action::{SkillInvocation, SkillRequest, SkillTarget},
    };
    use sonettobuf::effect_type_enum::EffectType;

    init_config();
    let limbo_entity = |uid, position, cycle: bool| {
        let mut entity = entity(uid, position, cycle);
        entity.model_id = Some(120384122);
        entity.passive_skill = vec![9260001];
        for buff in &mut entity.buffs {
            buff.buff_id = Some(9260001);
        }
        entity
    };
    let run = |terminal| {
        let mut ordinary = limbo_entity(-1, 1, false);
        ordinary.model_id = Some(120384121);
        let fight = Fight {
            battle_id: Some(120384100).filter(|_| terminal),
            version: Some(7),
            progress: Some(0),
            progress_max: Some(100),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    position: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![ordinary, limbo_entity(-2, 2, true)],
                sub_entitys: vec![limbo_entity(-5, -1, false), limbo_entity(-6, -2, false)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: ATTACKER_SIDE_UID,
                target_uid: ATTACKER_SIDE_UID,
                buff_id: 9260101,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
        let mut catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
        catalog.insert(ParsedSkillEffect {
            skill_id: 900,
            slots: vec![SkillEffectSlot::new(
                ParsedBehavior::new(60015, "Kill", Vec::new()),
                TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            )],
        });
        let mut skill: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 900,
        }
        .into();
        skill.target = SkillTarget::Explicit(-2);

        let result = run_active_action(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                battle_id: fight.battle_id.unwrap_or_default(),
                ..Default::default()
            },
            ActiveActionRequest {
                skill,
                grants_ex_point: false,
                grant_after_action: false,
                composition_rewards: Vec::new(),
                assist_payment: None,
                prelude: Vec::new(),
            },
        )
        .unwrap();

        (fight, managers, result)
    };

    let (mut fight, mut managers, mut result) = run(false);
    let effects = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(managers.hp.current(-2), 0);
    assert_eq!(managers.entity.roster_lane(-1), Some(RosterLane::Main));
    assert_eq!(managers.entity.roster_lane(-2), Some(RosterLane::Inactive));
    assert_eq!(managers.entity.roster_lane(-5), Some(RosterLane::Main));
    assert_eq!(managers.entity_snapshot(-5).unwrap().position, Some(2));
    assert_eq!(managers.entity.roster_lane(-6), Some(RosterLane::Reserve));
    assert!(managers.buff.has_active_buff_id(-5, 9260103));
    assert!(!managers.buff.has_buff_id(-6, 9260103));
    let split = effects.last().unwrap();
    assert_eq!(
        split.act_effect[0].effect_type,
        Some(EffectType::Splitstart as i32)
    );
    assert_eq!(
        split.act_effect.last().unwrap().effect_type,
        Some(EffectType::Splitend as i32)
    );

    managers.hp.lose(-1, 100, 10, None);
    let summoned = managers
        .execute_entity(EntityCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60008, "Summon"),
            },
            source_uid: -5,
            target_uid: -5,
            operation: EntityOperation::SummonCombatant {
                model_id: 30111003,
                position: 1,
            },
        })
        .unwrap()
        .entity
        .uid
        .unwrap();
    assert_eq!(managers.entity.roster_lane(-1), Some(RosterLane::Replaced));

    let mut pool = TargetPool::from_fight(&fight);
    result.frames.clear();
    sync_cycle_roster(&mut fight, &mut managers, &mut pool, &result);
    assert!(pool.defender_main.iter().any(|entity| entity.uid == -5));
    assert!(!pool.defender_main.iter().any(|entity| entity.uid == -2));
    let halo = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: summoned,
            target_uid: summoned,
            buff_id: 109320111,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let recipients = halo
        .fanout
        .iter()
        .flat_map(|fanout| fanout.added.iter().map(|added| added.target_uid))
        .collect::<Vec<_>>();
    assert_eq!(recipients, [-5]);

    let catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
    run_ai_actions(
        &fight,
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [AiSkillChoice {
            source_uid: -2,
            skill_id: 100,
            target_uid: 10,
        }],
        &[],
    )
    .unwrap();
    assert_eq!(managers.ex_point.get(-5), 0);
    assert_eq!(managers.ex_point.get(-2), 0);

    let (_, managers, result) = run(true);
    let effects = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(managers.hp.current(-2), 0);
    assert_eq!(managers.entity.roster_lane(-2), Some(RosterLane::Main));
    assert_eq!(managers.entity.roster_lane(-5), Some(RosterLane::Reserve));
    assert!(
        !effects
            .iter()
            .flat_map(|step| &step.act_effect)
            .any(|effect| effect.effect_type == Some(EffectType::Splitstart as i32))
    );
}

#[test]
fn reaction_cycle_only_promotes_defeats_from_its_group() {
    use crate::engine::manager::hp::{HpCommand, HpKill};

    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-2, 1, true),
                entity(-3, 2, true),
                entity(-4, 3, true),
                entity(-7, 4, false),
            ],
            sub_entitys: vec![entity(-5, -1, false), entity(-6, -2, false)],
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.lose(-2, 100, 10, None);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext::default();
    let mut group = drain::run_command_group(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        [-3, -4].map(|target_uid| {
            RuleOp::Command(BattleCommand::Hp(HpCommand::Kill(HpKill {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60015, "Kill"),
                },
                source_uid: 10,
                target_uid,
                config_effect: 60015,
            })))
        }),
    )
    .unwrap();

    promotion::settle_reaction_cycles(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        &mut group,
    )
    .unwrap();

    let resources = managers.ex_point_info(&fight);
    assert!(
        resources
            .iter()
            .all(|entry| !matches!(entry.uid, Some(-3 | -4)))
    );
    assert_eq!(managers.entity.roster_lane(-2), Some(RosterLane::Main));
    assert_eq!(managers.entity.roster_lane(-3), Some(RosterLane::Inactive));
    assert_eq!(managers.entity.roster_lane(-4), Some(RosterLane::Inactive));
    assert_eq!(managers.entity_snapshot(-5).unwrap().position, Some(2));
    assert_eq!(managers.entity_snapshot(-6).unwrap().position, Some(3));
    assert!(matches!(
        group.frames.last(),
        Some(frame) if frame.owner == FrameOwner::RoundPhase(RoundPhase::ReserveCycle)
    ));
}

#[test]
fn cycle_to_sub_repeats_through_entering_reserves_in_capture_order() {
    init_config();
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                entity(-2, 1, true),
                entity(-3, 2, true),
                entity(-4, 3, true),
            ],
            sub_entitys: vec![entity(-5, -1, false), entity(-6, -2, false)],
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    let battle_catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
    let mut managers = BattleManagers::seeded_with_catalog(
        battle_catalog,
        &fight,
        FightVersion::declared(fight.version).unwrap_or_default(),
    )
    .unwrap();
    managers.battle_rule.enable_immediate_reserve_promotion(
        crate::engine::manager::battle_rule::ImmediateReservePromotionCommand { team_type: 2 },
    );
    let mut determinism = RoundDeterminism::default();
    let mut frames = Vec::new();

    for batch_index in 0..4 {
        let defeated = managers.entity.alive_combatants(2, &managers.hp);
        for &uid in &defeated {
            managers.hp.lose(uid, 100, 0, None);
        }
        assert!(
            managers.promote_immediate_reserves().is_empty(),
            "40020 ImmediatelyMonster promotes in ReserveCycle after action, not ActionDrain"
        );
        let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);
        let mut result = run_cycles(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        )
        .unwrap();
        let entered: Vec<_> = result
            .events
            .iter()
            .filter_map(|event| {
                if let BattleEvent::EntityEntered {
                    target_uid,
                    entry: EntityEntry::Reserve,
                } = event
                {
                    Some(*target_uid)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(entered.len(), 3);
        let first_entry = entered[0];
        if batch_index == 0 {
            let frame = &result.frames[0];
            assert!(matches!(
                frame.items.first(),
                Some(FrameItem::Cue(RoundCue::ReserveSplitStart { team_type: 2 }))
            ));
            assert!(matches!(
                frame.items.last(),
                Some(FrameItem::Cue(RoundCue::ReserveSplitEnd { team_type: 2 }))
            ));
            let promotion = frame
                .items
                .iter()
                .position(|item| {
                    matches!(item, FrameItem::Change(change)
                    if matches!(change.as_ref(), BattleChange::EntityPromotion(record)
                        if record.entering_uid == first_entry))
                })
                .unwrap();
            let mut grants = Vec::new();
            for item in &frame.items[promotion + 1..] {
                if let FrameItem::Child(setup) = item {
                    collect_cycle_grants(setup, first_entry, &mut grants);
                }
            }
            assert_eq!(grants.len(), 1);
        }
        for uid in defeated {
            assert_eq!(managers.entity.roster_lane(uid), Some(RosterLane::Inactive));
        }
        frames.append(&mut result.frames);
        for uid in managers.entity.alive_combatants(2, &managers.hp) {
            assert!(managers.buff.has_buff_act_kind(
                uid,
                crate::engine::skill::buff_act::registry::BuffActKind::CycleToSub,
            ));
        }
        managers.sync_entities(&mut fight);
        assert_eq!(
            fight
                .defender
                .as_ref()
                .unwrap()
                .sub_entitys
                .iter()
                .map(|entity| entity.position)
                .collect::<Vec<_>>(),
            [Some(-1), Some(-2)]
        );
    }

    let mut effects = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&frames).unwrap() {
        collect_roster_effects(&step, &mut effects);
    }
    let one_batch = [
        sonettobuf::effect_type_enum::EffectType::Changehero,
        sonettobuf::effect_type_enum::EffectType::Callmonstertosub,
        sonettobuf::effect_type_enum::EffectType::Changehero,
        sonettobuf::effect_type_enum::EffectType::Callmonstertosub,
        sonettobuf::effect_type_enum::EffectType::Changehero,
        sonettobuf::effect_type_enum::EffectType::Callmonstertosub,
        sonettobuf::effect_type_enum::EffectType::Removemonstersub,
        sonettobuf::effect_type_enum::EffectType::Removemonstersub,
        sonettobuf::effect_type_enum::EffectType::Removemonstersub,
    ];
    assert_eq!(effects, one_batch.repeat(4));
}

#[test]
fn v7_settles_cycle_to_sub_reaction_cycles_on_non_wave_round_start_kill() {
    init_config();
    let buff = |uid, buff_id| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(10),
        ..Default::default()
    };
    let run_for_version = |version: i32| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3120),
                    team_type: Some(1),
                    current_hp: Some(30_000),
                    position: Some(1),
                    attr: Some(HeroAttribute {
                        hp: Some(30_000),
                        ..Default::default()
                    }),
                    buffs: vec![
                        buff(101, 6270501),
                        buff(102, 31200184),
                        buff(103, 31200124),
                        buff(104, 31250151),
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-2, 1, true), entity(-3, 2, true)],
                sub_entitys: vec![entity(-5, -1, false)],
                ..Default::default()
            }),
            version: Some(version),
            ..Default::default()
        };
        let battle_catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
        catalog.insert(crate::engine::skill::effect::ParsedSkillEffect {
            skill_id: 31200192,
            slots: vec![crate::engine::skill::effect::SkillEffectSlot::new(
                crate::engine::skill::effect::ParsedBehavior::from_spec(
                    crate::engine::skill::behavior::classify::BehaviorSpec::new(60015, "Kill"),
                    Vec::new(),
                    Vec::new(),
                ),
                crate::engine::skill::target::TargetRequest {
                    code: 202,
                    raw: Vec::new(),
                },
            )],
        });
        let mut managers = BattleManagers::seeded_with_catalog(
            battle_catalog,
            &fight,
            FightVersion::declared(fight.version).unwrap_or_default(),
        )
        .unwrap();
        managers
            .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
                CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(953, "BloodPoolTag"),
                },
                crate::engine::mechanic::bloodtithe::rule::key(1),
                crate::engine::manager::gauge::GaugeOperation::Enable { max: Some(100) },
            ))
            .unwrap();
        assert_eq!(
            managers.advance_rule_progress(
                10,
                102,
                DefinitionKey::new(1009, "BloodValueUseSkill"),
                6000,
                5000
            ),
            0
        );
        let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);
        let mut determinism = RoundDeterminism::default();
        let started = settle_round_start(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            &[],
        )
        .unwrap();
        let has_cycle_phase = started.steps.frames.iter().any(|frame| {
            frame.owner == FrameOwner::RoundPhase(RoundPhase::RoundStartSettlement)
                && frame.items.iter().any(|item| {
                    matches!(
                        item,
                        FrameItem::Child(cast)
                            if cast.items.iter().any(|nested| matches!(
                                nested,
                                FrameItem::Child(child)
                                    if child.owner == FrameOwner::RoundPhase(RoundPhase::ReserveCycle)
                            ))
                    )
                })
        });
        (
            has_cycle_phase,
            managers.entity.roster_lane(-2),
            managers.entity.roster_lane(-5),
        )
    };

    assert_eq!(
        run_for_version(7),
        (true, Some(RosterLane::Inactive), Some(RosterLane::Main))
    );
    assert_eq!(
        run_for_version(6),
        (false, Some(RosterLane::Main), Some(RosterLane::Reserve))
    );
}

#[test]
fn cycle_to_sub_defers_card_cleanup_when_defeated_exceed_initial_reserves() {
    crate::test_support::init_config();
    let battle_catalog = crate::engine::runtime::BattleCatalog::new(config::configs::get());
    let cycle_buff = |uid, owner_uid| sonettobuf::BuffInfo {
        uid: Some(uid),
        buff_id: Some(9260001),
        from_uid: Some(owner_uid),
        ..Default::default()
    };
    let defender = |uid, pos, current_hp| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(120393512),
        position: Some(pos),
        team_type: Some(2),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        buffs: if current_hp == 0 {
            vec![cycle_buff(1000 - uid, uid)]
        } else {
            Vec::new()
        },
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender(-2, 2, 0), defender(-3, 3, 0), defender(-4, 4, 0)],
            sub_entitys: vec![defender(-5, 5, 100), defender(-6, 6, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers =
        BattleManagers::seeded_with_catalog(battle_catalog, &fight, FightVersion::V7).unwrap();
    assert!(
        managers
            .entity
            .has_pending_reserve_promotion(-2, &managers.hp)
    );
    assert!(
        managers
            .entity
            .has_pending_reserve_promotion(-3, &managers.hp)
    );
    assert!(
        !managers
            .entity
            .has_pending_reserve_promotion(-4, &managers.hp)
    );
    assert!(crate::engine::mechanic::reserve_cycle::has_pending_promotion(&managers, -4, 2));
}

#[test]
fn v7_immediate_reserve_promotion_settles_cycle_to_sub_in_event_rule_cast() {
    crate::test_support::init_config();
    let battle_catalog = crate::engine::runtime::BattleCatalog::new(config::configs::get());
    let defender = |uid, pos, current_hp| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(120393512),
        position: Some(pos),
        team_type: Some(2),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        buffs: if current_hp == 0 {
            vec![sonettobuf::BuffInfo {
                uid: Some(1000 - uid),
                buff_id: Some(9260001),
                from_uid: Some(uid),
                ..Default::default()
            }]
        } else {
            Vec::new()
        },
        ..Default::default()
    };
    let run_for_version = |version| {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![defender(-1, 1, 100), defender(-2, 2, 0)],
                sub_entitys: vec![defender(-5, 5, 100)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded_with_catalog(
            battle_catalog,
            &fight,
            FightVersion::declared(fight.version).unwrap_or_default(),
        )
        .unwrap();
        let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);
        let drained = drain::run_command_group(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::ImmediateReservePromotion],
        )
        .unwrap();
        let has_cycle = drained.frames.iter().any(|frame| {
            frame.items.iter().any(|item| {
                matches!(
                    item,
                    FrameItem::Child(child)
                        if child.owner == FrameOwner::RoundPhase(RoundPhase::ReserveCycle)
                )
            })
        });
        (
            has_cycle,
            managers.entity.roster_lane(-2),
            managers.entity.roster_lane(-5),
        )
    };
    assert_eq!(
        run_for_version(7),
        (true, Some(RosterLane::Inactive), Some(RosterLane::Main))
    );
    assert_eq!(
        run_for_version(6),
        (false, Some(RosterLane::Main), Some(RosterLane::Reserve))
    );
}

#[test]
fn wave_wipe_card_cleanup_runs_inside_reserve_cycle_in_v7_without_dead_merges() {
    use sonettobuf::effect_type_enum::EffectType;

    init_config();
    let battle_catalog = crate::catalog::BattleCatalog::new(config::configs::get());
    let defender = |uid, position, skill_group1, has_cycle_to_sub| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(100),
        ex_point: Some(0),
        ex_point_max: Some(5),
        skill_group1,
        buffs: if has_cycle_to_sub {
            vec![sonettobuf::BuffInfo {
                buff_id: Some(9260001),
                uid: Some(1_000 + uid.abs()),
                from_uid: Some(uid),
                ..Default::default()
            }]
        } else {
            Vec::new()
        },
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let build = |version, reserves: Vec<FightEntityInfo>, kill_uids: &[i64], has_cycle_to_sub| {
        let fight = Fight {
            version: Some(version),
            battle_id: Some(120393600),
            cur_wave: Some(1),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    defender(-1, 1, vec![102, 103], false),
                    defender(-2, 2, vec![101, 104], has_cycle_to_sub),
                ],
                sub_entitys: reserves,
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded_with_catalog(
            battle_catalog,
            &fight,
            FightVersion::declared(fight.version).unwrap_or_default(),
        )
        .unwrap();
        let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);
        for &uid in kill_uids {
            managers
                .execute_rule_hp(crate::engine::manager::hp::HpCommand::Lose(
                    crate::engine::manager::hp::HpLoss {
                        origin: CommandOrigin {
                            domain: RuleDomain::Behavior,
                            key: DefinitionKey::new(0, "TestKill"),
                        },
                        source_uid: 10,
                        target_uid: uid,
                        amount: 100,
                        config_effect: 0,
                        hurt: None,
                    },
                ))
                .unwrap();
        }
        managers
            .execute_card(CardCommand::SetAiQueue(
                crate::engine::manager::card::CardSetAiQueue {
                    origin: CommandOrigin {
                        domain: RuleDomain::Lifecycle,
                        key: DefinitionKey::new(0, "TestAiQueue"),
                    },
                    cards: vec![
                        CardInfo {
                            uid: Some(-2),
                            skill_id: Some(101),
                            ..Default::default()
                        },
                        CardInfo {
                            uid: Some(-1),
                            skill_id: Some(102),
                            ..Default::default()
                        },
                        CardInfo {
                            uid: Some(-2),
                            skill_id: Some(101),
                            ..Default::default()
                        },
                    ],
                },
            ))
            .unwrap();
        (managers, pool)
    };
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();

    let (mut managers, pool) = build(7, Vec::new(), &[-1, -2], true);
    let first = run_cycles(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&first.frames).unwrap();
    assert_eq!(steps.len(), 1);
    let effects = &steps[0].act_effect;
    assert_eq!(
        effects.first().and_then(|e| e.effect_type),
        Some(EffectType::Splitstart as i32)
    );
    assert_eq!(
        effects.last().and_then(|e| e.effect_type),
        Some(EffectType::Splitend as i32)
    );
    let removed_owners = effects
        .iter()
        .filter_map(|e| e.fight_step.as_ref())
        .flat_map(|step| &step.act_effect)
        .filter(|e| e.effect_type == Some(EffectType::Removeentitycards as i32))
        .filter_map(|e| e.target_id)
        .collect::<Vec<_>>();
    assert_eq!(removed_owners, vec![-1, -2]);
    assert!(
        !first
            .events
            .iter()
            .any(|event| matches!(event, BattleEvent::ExPointChanged(_))),
        "defeated defenders must not gain composition moxie during wave-wipe cleanup"
    );

    let second = run_cycles(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    assert!(second.frames.is_empty());

    // Contrast 1: living non-CycleToSub defender reserve pending promotion (wave not wiped).
    let (mut with_reserve, reserve_pool) = build(
        7,
        vec![defender(-5, 5, Vec::new(), false)],
        &[-1, -2],
        false,
    );
    let reserve_result = run_cycles(
        &mut with_reserve,
        &reserve_pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    assert!(reserve_result.frames.is_empty());

    // Contrast 2: partial defender kill (wave not wiped).
    let (mut partial, partial_pool) = build(7, Vec::new(), &[-1], true);
    let partial_result = run_cycles(
        &mut partial,
        &partial_pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    assert!(partial_result.frames.is_empty());

    // Contrast 3: FightVersion::V6 does not run V7 wave-wipe ReserveCycle cleanup.
    let (mut v6, v6_pool) = build(6, Vec::new(), &[-1, -2], true);
    let v6_result = run_cycles(
        &mut v6,
        &v6_pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    assert!(v6_result.frames.is_empty());

    // Contrast 4: V7 wave wipe without CycleToSub defers cleanup to normal EntityCardCleanup.
    let (mut ordinary, ordinary_pool) = build(7, Vec::new(), &[-1, -2], false);
    let ordinary_result = run_cycles(
        &mut ordinary,
        &ordinary_pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
    )
    .unwrap();
    assert!(ordinary_result.frames.is_empty());
}

#[test]
fn v7_immediate_monster_promotes_in_reserve_cycle_without_cycle_to_sub() {
    init_config();
    let battle_catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let defender = |uid, pos, current_hp| FightEntityInfo {
        uid: Some(uid),
        position: Some(pos),
        team_type: Some(2),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender(-1, 1, 100), defender(-2, 2, 0)],
            sub_entitys: vec![defender(-5, 5, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded_with_catalog(
        battle_catalog,
        &fight,
        FightVersion::declared(fight.version).unwrap_or_default(),
    )
    .unwrap();
    managers.battle_rule.enable_immediate_reserve_promotion(
        crate::engine::manager::battle_rule::ImmediateReservePromotionCommand { team_type: 2 },
    );
    assert!(
        managers.promote_immediate_reserves().is_empty(),
        "40020 ImmediatelyMonster must not promote during ActionDrain"
    );
    let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);
    let drained = drain::run_command_group(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::ImmediateReservePromotion],
    )
    .unwrap();
    let cycle_frame = drained
        .frames
        .iter()
        .flat_map(|frame| &frame.items)
        .find_map(|item| match item {
            FrameItem::Child(child)
                if child.owner == FrameOwner::RoundPhase(RoundPhase::ReserveCycle) =>
            {
                Some(child.as_ref())
            }
            _ => None,
        })
        .expect("40020 ImmediatelyMonster should emit a ReserveCycle frame");
    assert!(matches!(
        cycle_frame.items.first(),
        Some(FrameItem::Cue(RoundCue::ReserveSplitStart { team_type: 2 }))
    ));
    assert!(matches!(
        cycle_frame.items.last(),
        Some(FrameItem::Cue(RoundCue::ReserveSplitEnd { team_type: 2 }))
    ));
    assert_eq!(managers.entity.roster_lane(-2), Some(RosterLane::Reserve));
    assert_eq!(managers.entity.roster_lane(-5), Some(RosterLane::Main));
}

#[test]
fn v7_immediate_monster_defers_reserve_cycle_until_outer_active_action_completes() {
    init_config();
    let battle_catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let entity = |uid, team_type, pos, hp, attack| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(pos),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 100, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 1, 1), entity(-2, 2, 2, 1_000, 1)],
            sub_entitys: vec![entity(-5, 2, -1, 1_000, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded_with_catalog(
        battle_catalog,
        &fight,
        FightVersion::declared(fight.version).unwrap_or_default(),
    )
    .unwrap();
    managers.battle_rule.enable_immediate_reserve_promotion(
        crate::engine::manager::battle_rule::ImmediateReservePromotionCommand { team_type: 2 },
    );
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 500,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(50008, "DirectUseSkill", vec![501]),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert_logic_target(500, 1);
    catalog.insert_damage_rate(500, 1_000);
    catalog.insert(ParsedSkillEffect {
        skill_id: 501,
        slots: Vec::new(),
    });
    catalog.insert_logic_target(501, 1);
    catalog.insert_damage_rate(501, 10);

    let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);
    let drained = drain::run_command_group(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            card_selected_target_uid: -1,
            ..Default::default()
        },
        [RuleOp::Skill(
            crate::engine::skill::action::SkillInvocation {
                mode: crate::engine::skill::action::SkillExecutionMode::Active,
                ..crate::engine::skill::action::SkillRequest {
                    source_uid: 10,
                    skill_id: 500,
                }
                .into()
            },
        )],
    )
    .unwrap();

    fn contains_reserve_cycle(frame: &SemanticFrame) -> bool {
        frame.owner == FrameOwner::RoundPhase(RoundPhase::ReserveCycle)
            || frame.items.iter().any(|item| match item {
                FrameItem::Child(child) => contains_reserve_cycle(child),
                _ => false,
            })
    }

    let root = &drained.frames[0];
    let child_owners = root
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(child) => Some(child.as_ref()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let outer_skill = child_owners
        .iter()
        .find(|frame| matches!(frame.owner, FrameOwner::Skill { skill_id: 500, .. }))
        .expect("outer skill 500 frame should be a direct child of the command root");
    assert!(
        !contains_reserve_cycle(outer_skill),
        "nested active action 501 inside outer active action 500 must not fire ReserveCycle early"
    );
    let cycle_frame = child_owners
        .iter()
        .find(|frame| frame.owner == FrameOwner::RoundPhase(RoundPhase::ReserveCycle))
        .expect("ReserveCycle should attach as a sibling of outer skill 500 under cycle_parent");
    assert!(matches!(
        cycle_frame.items.first(),
        Some(FrameItem::Cue(RoundCue::ReserveSplitStart { team_type: 2 }))
    ));
    assert!(matches!(
        cycle_frame.items.last(),
        Some(FrameItem::Cue(RoundCue::ReserveSplitEnd { team_type: 2 }))
    ));
    assert_eq!(managers.entity.roster_lane(-1), Some(RosterLane::Reserve));
    assert_eq!(managers.entity.roster_lane(-5), Some(RosterLane::Main));
}

#[test]
fn v7_round_phase_rooted_action_runs_reserve_cycle_at_cycle_parent() {
    init_config();
    let battle_catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let entity = |uid, team_type, pos, hp, attack| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(pos),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 100, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 1, 1), entity(-2, 2, 2, 1_000, 1)],
            sub_entitys: vec![entity(-5, 2, -1, 1_000, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded_with_catalog(
        battle_catalog,
        &fight,
        FightVersion::declared(fight.version).unwrap_or_default(),
    )
    .unwrap();
    managers.battle_rule.enable_immediate_reserve_promotion(
        crate::engine::manager::battle_rule::ImmediateReservePromotionCommand { team_type: 2 },
    );
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 500,
        slots: Vec::new(),
    });
    catalog.insert_logic_target(500, 1);
    catalog.insert_damage_rate(500, 1_000);

    let pool = TargetPool::from_fight_with_catalog(battle_catalog, &fight);
    let mut determinism = RoundDeterminism::default();
    let drained = drain::run_settlement_tail_with_cleanup(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                card_selected_target_uid: -1,
                ..Default::default()
            },
        ),
        &[10],
        [(
            FrameOwner::EventRule,
            RuleOp::Skill(crate::engine::skill::action::SkillInvocation {
                mode: crate::engine::skill::action::SkillExecutionMode::Active,
                ..crate::engine::skill::action::SkillRequest {
                    source_uid: 10,
                    skill_id: 500,
                }
                .into()
            }),
        )],
        drain::DefenderCardCleanupOwner::ScheduledRoundPhase,
    )
    .unwrap();

    let root = &drained.frames[0];
    assert_eq!(
        root.owner,
        FrameOwner::RoundPhase(RoundPhase::AfterOwnerSettlement)
    );
    let cycle_frame = root
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(child) => Some(child.as_ref()),
            _ => None,
        })
        .find(|frame| frame.owner == FrameOwner::RoundPhase(RoundPhase::ReserveCycle))
        .expect("RoundPhase-rooted V7 action should emit ReserveCycle at cycle_parent");
    assert!(matches!(
        cycle_frame.items.first(),
        Some(FrameItem::Cue(RoundCue::ReserveSplitStart { team_type: 2 }))
    ));
    assert!(matches!(
        cycle_frame.items.last(),
        Some(FrameItem::Cue(RoundCue::ReserveSplitEnd { team_type: 2 }))
    ));
    assert_eq!(managers.entity.roster_lane(-1), Some(RosterLane::Reserve));
    assert_eq!(managers.entity.roster_lane(-5), Some(RosterLane::Main));
}

#[test]
fn v7_defender_card_action_cleans_defeated_cycle_defender_cards_before_reserve_cycle() {
    crate::test_support::init_config();
    let battle_catalog = crate::engine::runtime::BattleCatalog::new(config::configs::get());
    const SELF_KILL: i32 = 90510;
    const PLAYER_KILL: i32 = 90511;

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: SELF_KILL,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(60015, "Kill", Vec::new()),
            TargetRequest::self_only(),
        )],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: PLAYER_KILL,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(60015, "Kill", Vec::new()),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });

    let defender = |uid, pos| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(120393512),
        position: Some(pos),
        team_type: Some(2),
        career: Some(1),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        buffs: vec![sonettobuf::BuffInfo {
            uid: Some(1000 - uid),
            buff_id: Some(9260001),
            from_uid: Some(uid),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                career: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender(-1, 1)],
            sub_entitys: vec![defender(-5, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let remove_type = sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32;
    let split_start_type = sonettobuf::effect_type_enum::EffectType::Splitstart as i32;

    fn count_effect(step: &sonettobuf::FightStep, target_type: i32) -> usize {
        step.act_effect
            .iter()
            .map(|effect| {
                usize::from(effect.effect_type == Some(target_type))
                    + effect
                        .fight_step
                        .as_ref()
                        .map_or(0, |child| count_effect(child, target_type))
            })
            .sum()
    }

    let run_case = |source_uid, skill_id, target_uid| {
        let mut managers =
            BattleManagers::seeded_with_catalog(battle_catalog.clone(), &fight, FightVersion::V7)
                .unwrap();
        managers
            .execute_card(CardCommand::DealAiHand(
                crate::engine::manager::card::CardDealAiHand {
                    origin: CommandOrigin {
                        domain: RuleDomain::Lifecycle,
                        key: DefinitionKey::new(0, "TestAiHand"),
                    },
                    cards: vec![CardInfo {
                        uid: Some(-1),
                        skill_id: Some(SELF_KILL),
                        ..Default::default()
                    }],
                },
            ))
            .unwrap();
        let mut invocation = crate::engine::skill::action::SkillInvocation::from(
            crate::engine::skill::action::SkillRequest {
                source_uid,
                skill_id,
            },
        );
        invocation.card_index = 1;
        invocation.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
        let drained = drain::run_round_action(
            BattleAccess::new(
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
        let cleaned_during_action = !managers.card.has_uncleaned_ai_cards(-1);
        let cycled = crate::engine::runtime::schedule::run_cycles(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        )
        .unwrap();
        assert!(!managers.card.has_uncleaned_ai_cards(-1));
        assert_ne!(managers.entity.roster_lane(-1), Some(RosterLane::Main));
        assert_eq!(managers.entity.roster_lane(-5), Some(RosterLane::Main));
        let action_steps = crate::engine::packet::timeline::project_wire_fixture(
            &drained.frames,
            FightVersion::V7,
        )
        .unwrap();
        let cycle_steps =
            crate::engine::packet::timeline::project_wire_fixture(&cycled.frames, FightVersion::V7)
                .unwrap();
        let action_step = action_steps
            .iter()
            .find(|step| step.act_id == Some(skill_id))
            .expect("action step");
        let split_step = cycle_steps
            .iter()
            .find(|step| count_effect(step, split_start_type) > 0)
            .expect("ReserveCycle SPLITSTART step");
        (
            cleaned_during_action,
            count_effect(action_step, remove_type),
            count_effect(split_step, remove_type),
        )
    };

    // V7 defender card action cleans defeated CycleToSub defender cards during the action, not in SPLITSTART.
    assert_eq!(run_case(-1, SELF_KILL, -1), (true, 1, 0));
    // Contrasting control: V7 player card action defers defeated CycleToSub defender cards into SPLITSTART.
    assert_eq!(run_case(10, PLAYER_KILL, -1), (false, 0, 1));
}
