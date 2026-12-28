use super::*;

fn scheduled_enemy_turn() -> AiTurnPlan {
    AiTurnPlan::new(
        ActionRound::Standard,
        Some(vec![
            AiSkillChoice {
                source_uid: -7,
                skill_id: 251401,
                target_uid: 10,
            },
            AiSkillChoice {
                source_uid: -7,
                skill_id: 251402,
                target_uid: 10,
            },
            AiSkillChoice {
                source_uid: -8,
                skill_id: 251403,
                target_uid: 10,
            },
        ]),
        &[],
    )
    .unwrap()
}

#[test]
fn captured_enemy_actions_in_an_allied_extra_round_fail_loudly() {
    let choice = AiSkillChoice {
        source_uid: -7,
        skill_id: 251401,
        target_uid: 10,
    };
    let round = ActionRound::AlliedExtra(
        crate::engine::mechanic::extra_round::ExtraRoundGrant::for_skill(
            crate::engine::skill::action::SkillRequest {
                source_uid: 10,
                skill_id: 31460181,
            },
        ),
    );
    assert!(AiTurnPlan::new(round, Some(vec![choice]), &[]).is_err());
    assert!(
        AiTurnPlan::new(round, Some(Vec::new()), &[])
            .unwrap()
            .into_choices()
            .is_none()
    );
}

fn managers_with_scheduled_enemy_card() -> BattleManagers {
    init_config();
    let entity = crate::engine::fight::defender::Defender::test_monster(251417, -7, 1, 2).unwrap();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "AiTurnPlanTest"),
                },
                cards: vec![CardInfo {
                    uid: Some(-7),
                    skill_id: Some(251401),
                    target_uid: Some(10),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();
    managers
}

#[test]
fn card_invalidation_cancels_only_the_matching_scheduled_enemy() {
    let mut managers = managers_with_scheduled_enemy_card();
    let changes = managers
        .execute_card(CardCommand::InvalidateAiOwner(
            crate::engine::manager::card::CardInvalidateAiOwner {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "AiTurnPlanTest"),
                },
                owner_uid: -7,
                team_type: 2,
            },
        ))
        .unwrap();
    let mut plan = scheduled_enemy_turn();
    plan.observe(&DrainResult {
        outcomes: vec![RuleOutcome::Card(Box::new(changes))],
        ..Default::default()
    });

    assert_eq!(
        plan.into_choices(),
        Some(vec![AiSkillChoice {
            source_uid: -8,
            skill_id: 251403,
            target_uid: 10,
        }])
    );
}

#[test]
fn monster_change_invalidation_cancels_only_the_matching_scheduled_enemy() {
    let mut managers = managers_with_scheduled_enemy_card();
    let changes = crate::engine::mechanic::monster_change::execute(
        &mut managers,
        crate::engine::mechanic::monster_change::MonsterChangeCommand {
            cleanup: crate::engine::mechanic::monster_change::TransformCleanup::OnStateReset,
            entity: crate::engine::manager::entity::EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(40006, "MonsterChange"),
                },
                source_uid: -7,
                target_uid: -7,
                operation: crate::engine::manager::entity::EntityOperation::Transform {
                    model_id: 251407,
                    parameters: [1_000, 1],
                },
            },
        },
    )
    .unwrap();
    let mut plan = scheduled_enemy_turn();
    plan.observe(&DrainResult {
        outcomes: vec![RuleOutcome::MonsterChange(Box::new(changes))],
        ..Default::default()
    });

    assert_eq!(
        plan.into_choices(),
        Some(vec![AiSkillChoice {
            source_uid: -8,
            skill_id: 251403,
            target_uid: 10,
        }])
    );
}

#[test]
fn run_ai_actions_keeps_remaining_ai_queue_for_mid_turn_40008_invalidation() {
    init_config();
    let mut attacker =
        crate::engine::fight::defender::Defender::test_monster(900043102, 10, 1, 1).unwrap();
    attacker.current_hp = Some(1_000_000);
    if let Some(attr) = attacker.attr.as_mut() {
        attr.hp = Some(1_000_000);
    }
    attacker.passive_skill.clear();
    let mut boss =
        crate::engine::fight::defender::Defender::test_monster(900043101, -5, 1, 2).unwrap();
    boss.passive_skill = vec![6302143];
    let mut ally_a =
        crate::engine::fight::defender::Defender::test_monster(900043102, -6, 2, 2).unwrap();
    ally_a.passive_skill.clear();
    let mut ally_b =
        crate::engine::fight::defender::Defender::test_monster(900043102, -7, 3, 2).unwrap();
    ally_b.passive_skill.clear();
    let mut ally_c =
        crate::engine::fight::defender::Defender::test_monster(900043102, -8, 4, 2).unwrap();
    ally_c.passive_skill.clear();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![boss, ally_a, ally_b, ally_c],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let choices = vec![
        AiSkillChoice {
            source_uid: -5,
            skill_id: 6302111,
            target_uid: 10,
        },
        AiSkillChoice {
            source_uid: -7,
            skill_id: 40211111,
            target_uid: 10,
        },
        AiSkillChoice {
            source_uid: -6,
            skill_id: 40211111,
            target_uid: 10,
        },
        AiSkillChoice {
            source_uid: -8,
            skill_id: 40211111,
            target_uid: 10,
        },
    ];
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: choices
                    .iter()
                    .map(|choice| CardInfo {
                        uid: Some(choice.source_uid),
                        skill_id: Some(choice.skill_id),
                        target_uid: Some(choice.target_uid),
                        ..Default::default()
                    })
                    .collect(),
            },
        ))
        .unwrap();
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [6302111, 40211111, 6302143], []);
    let mut determinism = RoundDeterminism::default();

    let result = run_ai_actions(
        &fight,
        BattleAccess {
            managers: &mut managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            context: TargetContext::default(),
        },
        choices,
        &[],
    )
    .unwrap();

    assert!(managers.card.ai_queue().is_empty());
    let invalidations: Vec<(i32, i32, i32)> = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::MonsterChange(changes) => changes.cards.as_ref(),
            RuleOutcome::MonsterChangeCleanup(changes) => changes.cards.as_ref(),
            RuleOutcome::Card(changes) => Some(changes.as_ref()),
            _ => None,
        })
        .flat_map(|changes| &changes.ai_invalidations)
        .map(|inv| (inv.card_index, inv.config_effect, inv.team_type))
        .collect();
    assert_eq!(
        invalidations,
        vec![(2, 40008, 2), (1, 40008, 2), (1, 40008, 2)]
    );
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let skill_steps: Vec<_> = steps
        .iter()
        .filter(|step| step.act_type == Some(1))
        .filter_map(|step| step.act_id)
        .collect();
    assert_eq!(skill_steps, vec![6302111]);
    assert!(!steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32)
                && effect.config_effect != Some(40008)
        })
    }));
}

#[test]
fn allied_extra_round_settles_defeated_invalidation_and_alive_moxie_without_casting() {
    init_config();
    let mut attacker =
        crate::engine::fight::defender::Defender::test_monster(900043102, 10, 1, 1).unwrap();
    attacker.passive_skill.clear();
    let mut defeated =
        crate::engine::fight::defender::Defender::test_monster(900043102, -6, 1, 2).unwrap();
    defeated.passive_skill.clear();
    defeated.current_hp = Some(0);
    defeated.ex_point = Some(0);
    let mut alive =
        crate::engine::fight::defender::Defender::test_monster(900043101, -5, 2, 2).unwrap();
    alive.passive_skill.clear();
    alive.ex_point = Some(1);
    let mut alive_ultimate =
        crate::engine::fight::defender::Defender::test_monster(900043101, -7, 3, 2).unwrap();
    alive_ultimate.passive_skill.clear();
    alive_ultimate.ex_point = Some(5);
    let ultimate_skill_id = alive_ultimate.ex_skill.unwrap();

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defeated, alive, alive_ultimate],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let cards = vec![
        CardInfo {
            uid: Some(-6),
            skill_id: Some(40211111),
            target_uid: Some(10),
            ..Default::default()
        },
        CardInfo {
            uid: Some(-5),
            skill_id: Some(6302111),
            target_uid: Some(10),
            ..Default::default()
        },
        CardInfo {
            uid: Some(-7),
            skill_id: Some(ultimate_skill_id),
            target_uid: Some(10),
            ..Default::default()
        },
    ];
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "AlliedExtraAiQueue"),
                },
                cards: cards.clone(),
            },
        ))
        .unwrap();

    let round = ActionRound::AlliedExtra(
        crate::engine::mechanic::extra_round::ExtraRoundGrant::for_skill(
            crate::engine::skill::action::SkillRequest {
                source_uid: 10,
                skill_id: 31460181,
            },
        ),
    );
    let choices = AiTurnPlan::new(round, Some(Vec::new()), &cards)
        .unwrap()
        .into_choices()
        .expect("allied extra round schedules queued defender cards for settlement");
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [40211111, 6302111, ultimate_skill_id],
        [],
    );
    let mut determinism = RoundDeterminism::default();

    let result = run_ai_actions_for_round(
        &fight,
        BattleAccess {
            managers: &mut managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            context: TargetContext::default(),
        },
        round,
        choices,
        &[],
    )
    .unwrap();

    assert!(managers.card.ai_queue().is_empty());
    assert_eq!(managers.ex_point.get(-6), 1);
    assert_eq!(managers.ex_point.get(-5), 2);
    assert_eq!(managers.ex_point.get(-7), 5);

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert!(
        !steps.iter().any(|step| step.act_type == Some(1)),
        "allied extra round must not cast defender skills"
    );
    let card_invalids: Vec<(Option<i64>, Option<i32>, Option<i32>)> = steps
        .iter()
        .flat_map(|step| {
            step.act_effect.iter().filter_map(move |effect| {
                (effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32))
                .then_some((step.from_id, effect.effect_num, effect.team_type))
            })
        })
        .collect();
    assert_eq!(card_invalids, vec![(Some(-6), Some(1), Some(2))]);
    let moxie_changes: Vec<(Option<i64>, Option<i32>)> = steps
        .iter()
        .flat_map(|step| {
            step.act_effect.iter().filter_map(|effect| {
                (effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32))
                .then_some((effect.target_id, effect.effect_num))
            })
        })
        .collect();
    assert_eq!(
        moxie_changes,
        vec![(Some(-6), Some(1)), (Some(-5), Some(1))]
    );
}

#[test]
fn defeated_defender_promoted_to_reserve_does_not_gain_moxie_on_cardinvalid() {
    init_config();
    let attacker =
        crate::engine::fight::defender::Defender::test_monster(251417, 10, 1, 1).unwrap();
    let mut defeated =
        crate::engine::fight::defender::Defender::test_monster(251417, -2, 1, 2).unwrap();
    defeated.current_hp = Some(0);
    defeated.ex_point = Some(3);
    let mut reserve =
        crate::engine::fight::defender::Defender::test_monster(251417, -4, -1, 2).unwrap();
    reserve.ex_point = Some(0);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defeated],
            sub_entitys: vec![reserve],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let promoted = managers.entity.promote_reserves(&managers.hp);
    assert_eq!(promoted.len(), 1);
    assert_eq!(
        managers.entity.roster_lane(-2),
        Some(crate::engine::manager::entity::RosterLane::Reserve)
    );
    let cards = vec![CardInfo {
        uid: Some(-2),
        skill_id: Some(251401),
        target_uid: Some(10),
        ..Default::default()
    }];
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "DefeatedReserveCardInvalidTest"),
                },
                cards: cards.clone(),
            },
        ))
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [251401], []);
    let mut determinism = RoundDeterminism::default();

    let result = run_ai_actions(
        &fight,
        BattleAccess {
            managers: &mut managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            context: TargetContext::default(),
        },
        vec![AiSkillChoice {
            source_uid: -2,
            skill_id: 251401,
            target_uid: 10,
        }],
        &[],
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-2), 3);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let card_invalids = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32)
        })
        .count();
    let moxie_changes = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
        })
        .count();
    assert_eq!(card_invalids, 1);
    assert_eq!(moxie_changes, 0);
}

#[test]
fn defeated_final_wave_ai_cards_still_emit_card_invalid_and_moxie() {
    init_config();
    let fight = Fight {
        version: Some(7),
        cur_wave: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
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
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(0),
                    ex_point: Some(0),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(0),
                    ex_point: Some(1),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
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
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "DefeatedFinalWaveCardInvalidTest"),
                },
                cards: vec![
                    CardInfo {
                        uid: Some(-1),
                        skill_id: Some(251401),
                        target_uid: Some(10),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(-2),
                        skill_id: Some(251401),
                        target_uid: Some(10),
                        ..Default::default()
                    },
                ],
            },
        ))
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [251401], []);
    let mut determinism = RoundDeterminism::default();

    let result = run_ai_actions(
        &fight,
        BattleAccess {
            managers: &mut managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            context: TargetContext::default(),
        },
        vec![
            AiSkillChoice {
                source_uid: -1,
                skill_id: 251401,
                target_uid: 10,
            },
            AiSkillChoice {
                source_uid: -2,
                skill_id: 251401,
                target_uid: 10,
            },
        ],
        &[],
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-1), 1);
    assert_eq!(managers.ex_point.get(-2), 2);
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let card_invalids = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Cardinvalid as i32)
        })
        .count();
    let moxie_changes = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .filter(|effect| {
            effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
        })
        .count();
    assert_eq!(card_invalids, 2);
    assert_eq!(moxie_changes, 2);
}
