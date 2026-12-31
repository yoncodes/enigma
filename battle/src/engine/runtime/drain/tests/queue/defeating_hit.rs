use super::*;
use sonettobuf::effect_type_enum::EffectType;

const ATTACK: i32 = 31050112;

fn defeat_charged_target(
    another_enemy: bool,
) -> (DrainResult, BattleManagers, TargetPool, SkillEffectCatalog) {
    crate::test_support::init_config();
    let entity = |uid, position, hp, atk| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(atk),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut fight = Fight {
        battle_id: Some(1),
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1_000, 1_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                buffs: vec![
                    BuffInfo {
                        uid: Some(40),
                        buff_id: Some(312451011),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(41),
                        buff_id: Some(302),
                        from_uid: Some(-1),
                        count: Some(2),
                        ..Default::default()
                    },
                ],
                ..entity(-1, 1, 100, 0)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    if another_enemy {
        fight
            .defender
            .as_mut()
            .unwrap()
            .entitys
            .push(entity(-2, 2, 10_000, 0));
    }
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [ATTACK], []);
    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                battle_id: 1,
                ..Default::default()
            },
        ),
        [],
        None,
        SkillInvocation {
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id: ATTACK,
            }
            .into()
        },
    )
    .unwrap();
    (result, managers, pool, catalog)
}

#[test]
fn gash_reports_the_hit_that_defeats_the_last_enemy() {
    let (result, mut managers, pool, catalog) = defeat_charged_target(false);
    assert!(managers.terminal_outcome().is_some());
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let action = steps
        .iter()
        .find(|step| step.act_id == Some(ATTACK))
        .unwrap();
    let defeat = action
        .act_effect
        .iter()
        .position(|effect| effect.effect_type == Some(EffectType::Dead as i32))
        .unwrap();
    assert_one_sturdiness_charge_before_defeat(action);
    let mut receipts = action
        .act_effect
        .iter()
        .enumerate()
        .filter_map(|(index, effect)| {
            let child = effect.fight_step.as_ref()?;
            (child.act_id == Some(312451011)).then_some((index, child))
        });
    let (receipt, gash) = receipts.next().expect("the settled hit reports Gash");
    assert!(receipts.next().is_none());
    assert!(defeat < receipt);
    assert_eq!(gash.from_id, Some(10));
    assert_eq!(gash.to_id, Some(-1));
    let [marker] = gash.act_effect.as_slice() else {
        panic!("Gash emitted more than its receipt");
    };
    assert_eq!(marker.effect_type, Some(EffectType::Dot as i32));
    assert_eq!(marker.buff_act_id, Some(721));

    let hit = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::Hit(hit) if hit.target_uid == -1 => Some(hit.clone()),
            _ => None,
        })
        .unwrap();
    assert!(hit.defeat.is_some());
    assert_terminal_receipt_scope(&mut managers, &pool, &catalog, hit);
}

#[test]
fn a_lethal_hit_spends_one_sturdiness_charge_when_another_enemy_survives() {
    let (result, managers, _, _) = defeat_charged_target(true);
    assert!(managers.hp.current(-2) > 0);
    assert!(managers.terminal_outcome().is_none());
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let action = steps
        .iter()
        .find(|step| step.act_id == Some(ATTACK))
        .unwrap();
    assert_one_sturdiness_charge_before_defeat(action);
}

fn assert_one_sturdiness_charge_before_defeat(action: &sonettobuf::FightStep) {
    let defeat = action
        .act_effect
        .iter()
        .position(|effect| effect.effect_type == Some(EffectType::Dead as i32))
        .unwrap();
    let mut charges = action
        .act_effect
        .iter()
        .enumerate()
        .filter_map(|(index, effect)| {
            let child = effect.fight_step.as_ref()?;
            (child.act_id == Some(302)).then_some((index, child))
        });
    let (charge, sturdiness) = charges.next().expect("the lethal hit consumes Sturdiness");
    let duplicate = charges.next();
    assert!(
        duplicate.is_none(),
        "unexpected second charge: {duplicate:?}"
    );
    assert!(charge < defeat);
    let [update] = sturdiness.act_effect.as_slice() else {
        panic!("the lethal hit must spend exactly one charge");
    };
    assert_eq!(update.effect_type, Some(EffectType::Buffupdate as i32));
    assert_eq!(update.buff.as_ref().and_then(|buff| buff.count), Some(1));
}

fn assert_terminal_receipt_scope(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    hit: crate::engine::event::payload::HitEvent,
) {
    use crate::engine::{
        event::payload::HitEvent,
        manager::hp::{HpCommand, HpLoss},
    };
    use sonettobuf::effect_type_enum::EffectType;
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    let key = DefinitionKey::new(721, "DotNoLimit");
    let owner = FrameOwner::BuffAct {
        owner_uid: -1,
        source_uid: 10,
        buff_uid: 40,
        buff_id: 312451011,
        key,
    };
    let marker = RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult::new(
        -1,
        EffectType::Dot as i32,
        312451011,
        721,
    ));
    let sibling = RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key,
        },
        source_uid: 10,
        target_uid: 10,
        amount: 20,
        config_effect: 0,
        hurt: None,
    })));
    for (candidate, expected_receipt) in [
        (
            HitEvent {
                defeat: None,
                ..hit.clone()
            },
            false,
        ),
        (hit, true),
    ] {
        let frame_group = Rc::new(RefCell::new(None));
        let mut queue: VecDeque<_> = [marker.clone(), sibling.clone()]
            .into_iter()
            .map(|op| QueuedOp {
                op,
                trigger: SkillOpTrigger::Event(BattleEvent::Hit(candidate.clone())),
                skill_execution: None,
                frame_path: None,
                parent_path: None,
                frame_group: Some(frame_group.clone()),
                independent_parent_group: None,
                frame_owner: Some(owner.clone()),
                subscriber: Some(SubscriberContext::new(-1)),
                caster_frame: None,
            })
            .collect();
        let result = drain_queue(
            BattleAccess::new(
                managers,
                pool,
                catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            &mut queue,
            Vec::new(),
            DefenderCardCleanupOwner::DeathAction,
        )
        .unwrap();
        assert_eq!(
            result
                .outcomes
                .iter()
                .any(|outcome| matches!(outcome, RuleOutcome::BuffFeatureMarker(_))),
            expected_receipt
        );
        assert_eq!(managers.hp.current(10), 1_000);
    }
}

#[test]
fn add_to_attacker_completes_on_the_hit_that_defeats_the_last_enemy() {
    crate::test_support::init_config();
    for had_corrode in [false, true] {
        let entity = |uid, position, hp, atk| FightEntityInfo {
            uid: Some(uid),
            position: Some(position),
            current_hp: Some(hp),
            attr: Some(HeroAttribute {
                hp: Some(hp),
                attack: Some(atk),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut attacker = entity(10, 1, 1_000, 1_000);
        if had_corrode {
            attacker.buffs.push(BuffInfo {
                uid: Some(39),
                buff_id: Some(500107),
                from_uid: Some(-1),
                duration: Some(1),
                ..Default::default()
            });
        }
        let fight = Fight {
            battle_id: Some(1),
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![attacker],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    buffs: vec![BuffInfo {
                        uid: Some(40),
                        buff_id: Some(119401052),
                        from_uid: Some(-1),
                        ..Default::default()
                    }],
                    ..entity(-1, 1, 100, 0)
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [ATTACK], [119401052]);
        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext {
                    battle_id: 1,
                    ..Default::default()
                },
            ),
            [],
            None,
            SkillInvocation {
                mode: SkillExecutionMode::Active,
                target: SkillTarget::Explicit(-1),
                ..SkillRequest {
                    source_uid: 10,
                    skill_id: ATTACK,
                }
                .into()
            },
        )
        .unwrap();
        assert!(managers.terminal_outcome().is_some());
        assert!(managers.buff.has_buff_id(10, 500107));
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let action = steps
            .iter()
            .find(|step| step.act_id == Some(ATTACK))
            .unwrap();
        let defeat = action
            .act_effect
            .iter()
            .position(|effect| effect.effect_type == Some(EffectType::Dead as i32))
            .unwrap();
        let mut receipts = action
            .act_effect
            .iter()
            .enumerate()
            .filter_map(|(index, effect)| {
                let child = effect.fight_step.as_ref()?;
                (child.act_id == Some(119401052)).then_some((index, child))
            });
        let (receipt_index, gangrene) = receipts
            .next()
            .expect("the defeating hit emits Gangrene receipt");
        assert!(
            receipts.next().is_none(),
            "Gangrene receipt must not split across multiple frames"
        );
        assert!(defeat < receipt_index);
        assert_eq!(gangrene.from_id, Some(-1));
        assert_eq!(gangrene.to_id, Some(-1));
        let effect_types = gangrene
            .act_effect
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>();
        let expected = if had_corrode {
            vec![
                EffectType::Addtoattacker as i32,
                EffectType::Buffdel as i32,
                EffectType::Buffadd as i32,
                EffectType::Dot as i32,
            ]
        } else {
            vec![
                EffectType::Addtoattacker as i32,
                EffectType::Buffadd as i32,
                EffectType::Dot as i32,
            ]
        };
        assert_eq!(effect_types, expected);
    }
}

#[test]
fn defeating_action_still_runs_immediate_inline_nested_buff_subskill() {
    crate::test_support::init_config();
    const ATTACK: i32 = 990_520;
    const SUB_SKILL: i32 = 31210133;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(10_000),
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
                current_hp: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(1),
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
    let mut catalog = SkillEffectCatalog::from_roots(config::configs::get(), [SUB_SKILL], []);
    let mut sub_slot = SkillEffectSlot::new(
        ParsedBehavior::new(50012, "DirectUseSkillNoAct", vec![SUB_SKILL]),
        TargetRequest::self_only(),
    );
    sub_slot.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "210");
    sub_slot.compiled_route = ConditionRoute::compile(&sub_slot.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: ATTACK,
        slots: vec![sub_slot],
    });
    catalog.insert_damage_rate(ATTACK, 1000);
    catalog.insert_logic_target(ATTACK, 202);

    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                battle_id: 1,
                ..Default::default()
            },
        ),
        [],
        None,
        SkillInvocation {
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id: ATTACK,
            }
            .into()
        },
    )
    .unwrap();

    assert!(managers.terminal_outcome().is_some());
    assert_eq!(managers.buff.max_id_or_type_layer(10, SUB_SKILL), 1);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let action = steps
        .iter()
        .find(|step| step.act_id == Some(ATTACK))
        .unwrap();
    assert!(action.act_effect.iter().any(|effect| {
        effect
            .fight_step
            .as_ref()
            .is_some_and(|child| child.act_id == Some(SUB_SKILL))
    }));
}
