use super::*;
use crate::engine::manager::card::{CardInsertSovereign, CardSetup};

mod timing;

fn setup(
    hand: &[i32],
    moxie: i32,
    enemy_hp: i32,
) -> (BattleManagers, TargetPool, SkillEffectCatalog) {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3147),
                team_type: Some(1),
                current_hp: Some(1000),
                ex_point: Some(moxie),
                ex_point_max: Some(5),
                ex_skill: Some(31473141),
                passive_skill: vec![999900001],
                skill_group1: vec![31470111, 31470112, 31470113],
                skill_group2: vec![31473121, 31473122, 31473123],
                attr: Some(HeroAttribute {
                    hp: Some(1000),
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
                team_type: Some(2),
                current_hp: Some(enemy_hp),
                attr: Some(HeroAttribute {
                    hp: Some(enemy_hp),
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
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: hand
                .iter()
                .map(|id| CardInfo {
                    uid: Some(10),
                    skill_id: Some(*id),
                    ..Default::default()
                })
                .collect(),
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31473141, 31472131, 31470111, 31473121],
        [],
    );
    let mut observer = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![205]),
        TargetRequest::self_only(),
    );
    observer.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "40#0&526203#0");
    observer.compiled_route = ConditionRoute::compile(&observer.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 999900001,
        slots: vec![observer],
    });
    (managers, pool, catalog)
}

fn play(card_index: usize, target_uid: i64) -> RoundCommand {
    RoundCommand::PlayCard {
        card_index,
        target_uid: Some(target_uid),
        chosen_skill_id: None,
        recorded_skill: None,
    }
}

#[test]
fn played_composition_reward_survives_ultimate_payment_at_cap() {
    let (mut managers, pool, catalog) = setup(&[31470111, 31473141, 31470111], 5, 1000);
    let result = run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [play(1, 10)],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    assert_eq!(managers.card.hand()[0].skill_id, Some(31470112));
    assert_eq!(managers.ex_point.get(10), 1);
    assert!(managers.buff.has_active_buff_id(10, 205));
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let ultimate = steps
        .iter()
        .find(|step| step.act_id == Some(31473141))
        .unwrap();
    let deltas = ultimate
        .act_effect
        .iter()
        .filter(|effect| effect.effect_type == Some(111))
        .map(|effect| effect.effect_num.unwrap())
        .collect::<Vec<_>>();
    assert_eq!(deltas, [-5, 1]);
}

#[test]
fn invalidated_card_keeps_composition_and_play_rewards_separate() {
    let (mut managers, pool, catalog) = setup(&[31473121, 31470111, 31473121, 31470111], 3, 100);
    managers
        .execute_card(CardCommand::InsertSovereign(CardInsertSovereign {
            origin: CARD_PLAY_ORIGIN,
            target_uid: 10,
            skill_id: 31472131,
            hero_id: 3147,
            max_position: 1,
            team_type: 1,
        }))
        .unwrap();
    managers
        .execute_card(CardCommand::UnlockSovereign {
            origin: CARD_PLAY_ORIGIN,
            owner_uid: 10,
            team_type: 1,
        })
        .unwrap();
    let result = run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [play(0, -1), play(1, -1)],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(managers.ex_point.get(10), 5);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let rewards = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter_map(|effect| match effect.effect_type {
            Some(111) if effect.target_id == Some(10) => Some((111, effect.effect_num.unwrap())),
            Some(160) => Some((160, effect.effect_num.unwrap())),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(rewards, [(111, 1), (160, 2), (111, 1)]);
}

#[test]
fn side_owned_temporary_card_executes_without_entity_hp() {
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
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(crate::engine::fight::rules::ATTACKER_SIDE_UID),
                skill_id: Some(100),
                temp_card: Some(true),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });

    let result = run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [play(0, -1)],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();

    assert!(result.outcomes.iter().any(|outcome| matches!(
        outcome,
        RuleOutcome::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action)
        ) if action.skill_id == 100
    )));
    assert!(
        steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .all(|effect| {
                effect.effect_type
                    != Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32)
            })
    );
}

#[test]
fn composition_rewards_emit_separate_effect_steps_per_owner() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point: Some(0),
                    ex_point_max: Some(5),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ex_point: Some(0),
                    ex_point_max: Some(5),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let result = crate::engine::runtime::schedule::player::run_card_composition_rewards(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        CARD_PLAY_ORIGIN,
        [(10, 1), (10, 1), (20, 1)],
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let ex_change = sonettobuf::effect_type_enum::EffectType::Expointchange as i32;
    let grouped: Vec<Vec<(Option<i64>, Option<i32>)>> = steps
        .iter()
        .map(|step| {
            step.act_effect
                .iter()
                .filter(|effect| effect.effect_type == Some(ex_change))
                .map(|effect| (effect.target_id, effect.effect_num))
                .collect()
        })
        .collect();
    assert_eq!(managers.ex_point.get(10), 2);
    assert_eq!(managers.ex_point.get(20), 1);
    assert_eq!(
        grouped,
        vec![vec![(Some(10), Some(2))], vec![(Some(20), Some(1))]]
    );
}

#[test]
fn refill_cascading_composition_emits_one_ex_point_change_per_merge() {
    let (mut managers, pool, catalog) = setup(&[31470112, 31470111], 0, 1000);
    let result = crate::engine::runtime::schedule::refill::run_opening_hand_refill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        3,
        crate::engine::runtime::schedule::refill::OpeningRefillSeed {
            draws: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(31470111),
                ..Default::default()
            }],
        },
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let ex_change = sonettobuf::effect_type_enum::EffectType::Expointchange as i32;
    let cards_compose = sonettobuf::effect_type_enum::EffectType::Cardscompose as i32;
    let sequence: Vec<(Option<i32>, Option<i64>, Option<i32>)> = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter(|effect| {
            matches!(
                effect.effect_type,
                Some(kind) if kind == ex_change || kind == cards_compose
            )
        })
        .map(|effect| (effect.effect_type, effect.target_id, effect.effect_num))
        .collect();
    assert_eq!(managers.ex_point.get(10), 2);
    assert_eq!(
        sequence,
        vec![
            (Some(ex_change), Some(10), Some(1)),
            (Some(ex_change), Some(10), Some(1)),
            (Some(cards_compose), Some(0), Some(0)),
        ]
    );
}

#[test]
fn side_owned_ultimate_card_keeps_its_submitted_target() {
    init_config();
    let entity = |uid, model_id, ex_point, ex_skill, team_type| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        ex_point: Some(ex_point),
        ex_skill: Some(ex_skill),
        current_hp: Some(100),
        team_type: Some(team_type),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    ex_point_max: Some(7),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31140141),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..entity(10, 3114, 5, 31140131, 1)
                },
                entity(11, 3147, 4, 31473141, 1),
                entity(12, 3146, 1, 31460131, 1),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 103370111, 0, 0, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [311401511, 31473141], []);
    for (selected, anchor) in [(-1, -1), (12, 12), (99, 11)] {
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![crate::engine::manager::card::precast_card(
                    crate::engine::fight::rules::ATTACKER_SIDE_UID,
                    311401511,
                )],
                draw_pile: Vec::new(),
                deck_num: 1,
            }))
            .unwrap();
        let result = run_player_commands(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [play(0, selected)],
            1,
            crate::engine::manager::emitter::UID,
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let parent = steps
            .iter()
            .find(|step| step.act_id == Some(311401511))
            .unwrap();
        assert_eq!(parent.to_id, Some(anchor));
        use crate::engine::runtime::{
            change::BattleChange,
            record::{FrameItem, FrameOwner},
        };
        let flood = result
            .frames
            .iter()
            .find(|frame| {
                matches!(
                    frame.owner,
                    FrameOwner::Skill {
                        skill_id: 311401511,
                        ..
                    }
                )
            })
            .unwrap();
        assert!(flood.items.windows(2).any(|items| matches!(
            items,
            [FrameItem::Change(marker), FrameItem::Child(cast)]
                if matches!(
                    marker.as_ref(),
                    BattleChange::UltimateDelegated { caster_uid: 11 }
                ) && matches!(cast.owner, FrameOwner::Skill {
                    source_uid: 11,
                    skill_id: 31473141,
                    target_uid: Some(10),
                    ..
                })
        )));
        let has_new_life = |uid| {
            managers
                .buff
                .active_for(uid)
                .any(|buff| buff.buff_id == Some(31472003))
        };
        assert!(has_new_life(11));
        assert!(!has_new_life(10));
        assert_eq!(managers.ex_point.get(11), 4);
        let moxie = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::ExPoint(crate::engine::manager::ex_point::ExPointChanges::Value {
                    change,
                    ..
                }) if change.applied_delta != 0 => Some((change.target_uid, change.applied_delta)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(moxie, [(11, -4), (11, 4), (10, 1)]);
    }
}
