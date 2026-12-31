use super::*;

#[test]
fn next_player_action_index_follows_generated_casts() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3097),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![30970161],
                skill_group1: vec![30970111, 30970112, 30970113],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100_000),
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
                uid: Some(10),
                skill_id: Some(30970113),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let player = run_player_phase(
        &fight,
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [RoundCommand::PlayCard {
            card_index: 0,
            target_uid: Some(-1),
            chosen_skill_id: None,
            recorded_skill: None,
        }],
        &[],
        1,
        99_998,
    )
    .unwrap();
    let [generated] = managers.card.queued_use_cards() else {
        panic!("expected one generated cast");
    };
    assert_eq!(generated.card.skill_id, Some(30970171));
    assert_eq!(generated.card_index, 2);
    assert_eq!(player.next_action_index, 3);
}

#[test]
fn action_queue_commit_selects_everecho_group_for_its_enabling_buff() {
    init_config();
    for (initial_group, buff, expected_group) in [
        (2, None, 1),
        (
            1,
            Some(BuffInfo {
                uid: Some(20),
                buff_id: Some(31450121),
                from_uid: Some(10),
                ..Default::default()
            }),
            2,
        ),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3145),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![31450141],
                    buffs: buff.into_iter().collect(),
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
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 1,
            }))
            .unwrap();
        managers
            .execute_card(CardCommand::Play(CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: 0,
                target_uid: None,
                chosen_skill_id: None,
                choice: None,
                recorded_skill: None,
            }))
            .unwrap();
        managers
            .conduit
            .execute(
                crate::engine::manager::conduit::ConduitCommand::SelectGroup {
                    source_uid: 10,
                    group: initial_group,
                },
            )
            .unwrap();
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let queue = queue_from_played(&managers, 1, 99_998);

        let result = run_action_queue_committed(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            queue,
            &Default::default(),
            &[],
        )
        .unwrap();

        let changes = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::Conduit(
                    crate::engine::manager::conduit::ConduitChange::SkillGroupChanged {
                        origin,
                        source_uid,
                        group,
                        ..
                    },
                ) if origin.key.opcode == 60293 => Some((*source_uid, *group)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(changes, [(10, expected_group)]);
        assert_eq!(managers.conduit.selected_group(10), Some(expected_group));

        fn collect_group_changes<'a>(
            step: &'a sonettobuf::FightStep,
            changes: &mut Vec<&'a sonettobuf::ActEffect>,
        ) {
            for effect in &step.act_effect {
                if effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Deviceskillindex as i32)
                    && effect.config_effect == Some(60293)
                {
                    changes.push(effect);
                }
                if let Some(nested) = effect.fight_step.as_ref() {
                    collect_group_changes(nested, changes);
                }
            }
        }
        let mut projected = Vec::new();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        for step in &steps {
            collect_group_changes(step, &mut projected);
        }
        let [effect] = projected.as_slice() else {
            panic!("expected one configured conduit group change")
        };
        assert_eq!(effect.target_id, Some(10));
        assert_eq!(effect.effect_num, Some(expected_group));
        assert_eq!(effect.team_type, Some(1));
    }
}

#[test]
fn action_queue_commit_records_cards_in_an_independent_buff_act_frame() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(33),
                    buff_id: Some(31130101),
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
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(100),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();
    managers
        .execute_card(CardCommand::Play(CardPlay {
            origin: CARD_PLAY_ORIGIN,
            hand_index: 0,
            target_uid: None,
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }))
        .unwrap();

    let queue = queue_from_played(&managers, 1, 99_998);
    let result = run_action_queue_committed(
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        queue,
        &Default::default(),
        &[],
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();

    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].act_effect.len(), 3);
    let marker = &steps[1].act_effect[0];
    assert_eq!(
        marker.effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Fightstep as i32)
    );
    let nested = marker.fight_step.as_ref().unwrap();
    assert_eq!(nested.act_id, Some(31130101));
    assert_eq!(nested.from_id, Some(10));
    assert_eq!(nested.to_id, Some(10));
    assert_eq!(nested.act_effect[0].buff.as_ref().unwrap().uid, Some(33));
}

#[test]
fn action_queue_prepares_card_ranks_before_expiring_the_committed_teams_buffs() {
    use crate::engine::manager::eureka::EUREKA_RESOURCE_ID;

    init_config();
    let entity = |uid, team_type, buff_uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        buffs: vec![BuffInfo {
            uid: Some(buff_uid),
            buff_id: Some(31390190),
            from_uid: Some(uid),
            duration: Some(1),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    skill_group2: vec![31340121, 31340122, 31340123],
                    ..entity(10, 1, 31)
                },
                FightEntityInfo {
                    model_id: Some(3039),
                    passive_skill: vec![303901441],
                    skill_group1: vec![303901111, 303901121, 303901131],
                    power_infos: vec![PowerInfo {
                        power_id: Some(EUREKA_RESOURCE_ID),
                        num: Some(1),
                        max: Some(10),
                    }],
                    ..entity(20, 1, 32)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                current_hp: Some(100_000),
                ..entity(-1, 2, 33)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: [(10, 31340168), (20, 303901121), (10, 31340121)]
                .into_iter()
                .map(|(uid, skill_id)| CardInfo {
                    uid: Some(uid),
                    skill_id: Some(skill_id),
                    ..Default::default()
                })
                .collect(),
            draw_pile: Vec::new(),
            deck_num: 3,
        }))
        .unwrap();

    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31340168, 31340122, 303901131, 303901441],
        [],
    );
    let result = run_player_action_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        (0..3).map(|_| CardPlay {
            origin: CARD_PLAY_ORIGIN,
            hand_index: 0,
            target_uid: Some(-1),
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }),
        1,
        99_998,
    )
    .unwrap();

    assert!(managers.buff.snapshot(10, 31).is_none());
    assert!(managers.buff.snapshot(20, 32).is_none());
    assert!(managers.buff.snapshot(-1, 33).is_some());
    let rank_changes = result
        .outcomes
        .iter()
        .enumerate()
        .filter_map(|(index, outcome)| match outcome {
            RuleOutcome::Card(cards) if !cards.rank_results.is_empty() => {
                Some((index, cards.origin.unwrap().key.opcode))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let (expired, removed) = result
        .outcomes
        .iter()
        .enumerate()
        .find_map(|(index, outcome)| match outcome {
            RuleOutcome::Buff(changes) if changes.origin.key.opcode == 107 => Some((
                index,
                changes
                    .change
                    .removed
                    .iter()
                    .map(|removed| (removed.target_uid, removed.buff.uid))
                    .collect::<Vec<_>>(),
            )),
            _ => None,
        })
        .unwrap();
    assert_eq!(removed, vec![(10, Some(31)), (20, Some(32))]);
    assert_eq!(managers.eureka.get(20, EUREKA_RESOURCE_ID).current, 0);
    assert_eq!(managers.card.played()[1].skill_id, 303901131);
    assert_eq!(managers.card.played()[2].skill_id, 31340122);
    assert!(
        matches!(rank_changes.as_slice(), [(eureka, 60265), (prepared, 60247)] if eureka < prepared && *prepared < expired)
    );
}

#[test]
fn active_temporary_card_publishes_moxie_before_its_card_indexed_skill() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ex_point: Some(0),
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
                uid: Some(10),
                skill_id: Some(100),
                temp_card: Some(true),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 30,
        }))
        .unwrap();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        )],
    });
    let result = run_player_action_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [CardPlay {
            origin: crate::engine::manager::card::CARD_PLAY_ORIGIN,
            hand_index: 0,
            target_uid: None,
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }],
        1,
        0,
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();

    assert_eq!(steps.len(), 3);
    assert_eq!(steps[0].act_effect.len(), 3);
    assert_eq!(steps[1].act_id, Some(0));
    assert_eq!(steps[1].act_effect[0].target_id, Some(10));
    assert_eq!(
        steps[1].act_effect[0].effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32)
    );
    assert_eq!(steps[2].act_id, Some(100));
    assert_eq!(steps[2].card_index, Some(1));
    assert_eq!(managers.ex_point.get(10), 2);
}
