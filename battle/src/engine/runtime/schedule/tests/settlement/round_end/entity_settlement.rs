use super::*;
use crate::engine::fight::versions::FightVersion;
use crate::test_support::{contains_effect, contains_skill, find_step};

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

#[test]
fn small_round_end_life_less_purifies_burn_before_dot_and_grants_shield_after_settlement() {
    crate::test_support::init_config();
    let run_with_hp = |current_hp: i32| {
        let fight = Fight {
            version: Some(7),
            cur_round: Some(1),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3009),
                    entity_type: Some(1),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(10000),
                    attr: Some(HeroAttribute {
                        hp: Some(10000),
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
                    model_id: Some(402316),
                    entity_type: Some(2),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(current_hp),
                    attr: Some(HeroAttribute {
                        hp: Some(10000),
                        attack: Some(1000),
                        ..Default::default()
                    }),
                    passive_skill: vec![2340],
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
        assert!(
            catalog.issues(2340).is_empty(),
            "2340 should parse without unsupported issues: {:?}",
            catalog.issues(2340)
        );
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
        (managers, steps)
    };

    let (below_managers, below_steps) = run_with_hp(3999);
    assert!(
        !below_managers.buff.has_active_buff_id(-5, 4150001),
        "1301#400 must purify Burn at SmallRoundEnd when below 40% HP"
    );
    fn collect_skill_steps<'a>(
        steps: &'a [sonettobuf::FightStep],
        act_id: i32,
        out: &mut Vec<&'a sonettobuf::FightStep>,
    ) {
        for step in steps {
            if step.act_id == Some(act_id) {
                out.push(step);
            }
            for effect in &step.act_effect {
                if let Some(nested) = effect.fight_step.as_ref() {
                    collect_skill_steps(std::slice::from_ref(nested), act_id, out);
                }
            }
        }
    }
    let mut passive_steps = Vec::new();
    collect_skill_steps(&below_steps, 2340, &mut passive_steps);
    assert_eq!(
        passive_steps.len(),
        2,
        "2340 must emit both SmallRoundEnd (1301) and RoundEndAfterSettlement (1304) steps: {below_steps:?}"
    );
    assert!(
        passive_steps
            .iter()
            .all(|step| step.from_id == Some(-5) && step.to_id == Some(-5)),
        "both 2340 round-end steps must target the owner (-5): {passive_steps:?}"
    );
    assert!(
        !below_steps.iter().any(|step| contains_effect(
            step,
            sonettobuf::effect_type_enum::EffectType::Burn as i32,
            -5,
        )),
        "purified Burn must not tick at stage-302 DOT"
    );
    assert!(
        below_managers.buff.has_active_buff_id(-5, 23401),
        "1304#400 must grant Immunity Shield at RoundEndAfterSettlement"
    );

    let (at_threshold_managers, at_threshold_steps) = run_with_hp(4000);
    assert!(
        at_threshold_steps.iter().any(|step| contains_effect(
            step,
            sonettobuf::effect_type_enum::EffectType::Burn as i32,
            -5,
        )),
        "at exactly 40% HP, 1301#400 must not trigger and Burn still ticks"
    );
    assert!(
        at_threshold_managers.hp.current(-5) < 4000
            && at_threshold_managers.buff.has_active_buff_id(-5, 23401),
        "after Burn lowers HP below 40%, 1304#400 still fires at RoundEndAfterSettlement"
    );

    let (above_managers, _) = run_with_hp(5000);
    assert!(
        above_managers.hp.current(-5) >= 4000 && !above_managers.buff.has_active_buff_id(-5, 23401),
        "above 40% HP throughout round end, neither 1301 nor 1304 triggers"
    );
}

#[test]
fn seed_round_end_buffdel_runs_after_same_entity_dot_before_next_entity() {
    use sonettobuf::effect_type_enum::EffectType;

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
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
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(50_000),
                    attr: Some(HeroAttribute {
                        hp: Some(50_000),
                        ..Default::default()
                    }),
                    buffs: vec![
                        BuffInfo {
                            uid: Some(1101),
                            buff_id: Some(30030210),
                            from_uid: Some(1),
                            layer: Some(1),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(1104),
                            buff_id: Some(4150001),
                            from_uid: Some(1),
                            layer: Some(4),
                            count: Some(1),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(50_000),
                    attr: Some(HeroAttribute {
                        hp: Some(50_000),
                        ..Default::default()
                    }),
                    buffs: vec![
                        BuffInfo {
                            uid: Some(1100),
                            buff_id: Some(30030210),
                            from_uid: Some(1),
                            layer: Some(1),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(1102),
                            buff_id: Some(4150001),
                            from_uid: Some(1),
                            layer: Some(4),
                            count: Some(1),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };

    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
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
    let round_end_children = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .map(|step| {
            let first = step.act_effect.first().unwrap();
            (
                step.to_id.unwrap_or_default(),
                step.act_id.unwrap_or_default(),
                first.effect_type.unwrap_or_default(),
            )
        })
        .collect::<Vec<_>>();

    assert_eq!(
        round_end_children,
        vec![
            (-2, 30030210, EffectType::Origindamage as i32),
            (-2, 4150001, EffectType::Burn as i32),
            (-2, 30030210, EffectType::Buffdel as i32),
            (-3, 30030210, EffectType::Origindamage as i32),
            (-3, 4150001, EffectType::Burn as i32),
            (-3, 30030210, EffectType::Buffdel as i32),
        ]
    );
    assert!(
        !managers.buff.has_active_buff_id(-2, 30030210)
            && !managers.buff.has_active_buff_id(-3, 30030210),
        "Seed (Firebud 30030210) must be removed from both defenders after round end"
    );
    assert!(
        managers.buff.has_active_buff_id(1, 30030211),
        "Seed explosion must grant ally buff 30030211 to living attacker"
    );
    assert!(
        managers.hp.current(-2) < 50_000 && managers.hp.current(-3) < 50_000,
        "Seed explosion and Burn must reduce defender HP"
    );
}

#[test]
fn round_end_seed_batches_defeated_defender_dead_effects_into_one_trailing_step() {
    init_config();
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(2_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(100),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(2001),
                        buff_id: Some(30030210),
                        from_uid: Some(1),
                        layer: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    team_type: Some(2),
                    current_hp: Some(100),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(2002),
                        buff_id: Some(30030210),
                        from_uid: Some(1),
                        layer: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };

    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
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
    let round_end_children = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect::<Vec<_>>();
    let dead_steps = round_end_children
        .iter()
        .enumerate()
        .filter_map(|(index, step)| {
            let dead_targets = step
                .act_effect
                .iter()
                .filter(|effect| {
                    effect.effect_type
                        == Some(sonettobuf::effect_type_enum::EffectType::Dead as i32)
                })
                .filter_map(|effect| effect.target_id)
                .collect::<Vec<_>>();
            (!dead_targets.is_empty()).then_some((index, dead_targets))
        })
        .collect::<Vec<_>>();

    assert_eq!(
        dead_steps,
        vec![(round_end_children.len() - 1, vec![-2, -3])],
        "all round-end Seed deaths should flush together in one trailing step"
    );
}

#[test]
fn niuyang_round_end_deals_one_max_hp_tick_per_element_layer() {
    let db = crate::test_support::game_data();
    for status in [7160022, 7160023] {
        for layers in [1, 2] {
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
                            ..Default::default()
                        }),
                        passive_skill: vec![71600085],
                        buffs: vec![sonettobuf::BuffInfo {
                            uid: Some(201),
                            buff_id: Some(status),
                            layer: Some(layers),
                            from_uid: Some(10),
                            duration: Some(-1),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            };
            let pool = TargetPool::from_fight(&fight);
            let catalog = SkillEffectCatalog::from_fight(db, &fight);
            let mut managers = BattleManagers::seeded(&fight);
            crate::engine::runtime::schedule::run_attacker_round_end(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::with_seed(421),
                TargetContext {
                    current_round: 2,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(
                managers.hp.current(10),
                1000 - 80 * layers,
                "status {status} layers {layers}"
            );
        }
    }
}
