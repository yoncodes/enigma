use super::*;

#[test]
fn player_and_marked_monster_reserves_promote_after_the_action() {
    init_config();
    let entity = |uid, team_type, position, hp, attack| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(hp),
        position: Some(position),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 100, 100), entity(12, 1, 2, 100, 1)],
            sub_entitys: vec![entity(11, 1, -1, 100, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 1, 1)],
            sub_entitys: vec![entity(-2, 2, -1, 1_000, 1)],
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::new(40020, "ImmediatelyMonster", Vec::new());
    let ops = crate::engine::skill::behavior::rule_ops(
        crate::engine::skill::behavior::BehaviorOpContext {
            source_uid: -1,
            source_team: 2,
            target_uid: -1,
            active_skill_id: 116362012,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    drain::run_command_group(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
        ops,
    )
    .unwrap();
    managers.hp.lose(12, 100, -1, None);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(200),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 2,
        }))
        .unwrap();
    let mut catalog = SkillEffectCatalog::default();
    for skill_id in [100, 200] {
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: Vec::new(),
        });
        catalog.insert_logic_target(skill_id, 1);
        catalog.insert_damage_rate(skill_id, 1_000);
    }

    let result = run_player_phase(
        &fight,
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        [
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        &[],
        1,
        0,
    )
    .unwrap();
    let result = result.drain;

    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(
        managers.entity.roster_lane(-2),
        Some(crate::engine::manager::entity::RosterLane::Main)
    );
    assert_eq!(
        managers.entity.roster_lane(11),
        Some(crate::engine::manager::entity::RosterLane::Main)
    );

    fn collect(step: &sonettobuf::FightStep, order: &mut Vec<&'static str>) {
        if step.act_id == Some(200) {
            order.push("next action");
        }
        for effect in &step.act_effect {
            match effect.effect_type {
                Some(value) if value == sonettobuf::effect_type_enum::EffectType::Dead as i32 => {
                    order.push("death");
                }
                Some(value)
                    if value == sonettobuf::effect_type_enum::EffectType::Changehero as i32 =>
                {
                    order.push("promotion");
                }
                _ => {}
            }
            if let Some(child) = &effect.fight_step {
                collect(child, order);
            }
        }
    }
    let mut order = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
        collect(&step, &mut order);
    }
    assert_eq!(order, ["death", "promotion", "promotion", "next action"]);
}

#[test]
fn reserve_promotion_records_roster_change_and_removes_the_old_ai_cards() {
    init_config();
    let entity = |uid, hp, position| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        position: Some(position),
        ..Default::default()
    };
    let mut fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 100, 1)],
            sub_entitys: vec![entity(-2, 100, -1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.lose(-1, 100, 10, None);
    let promotions = managers.promote_reserves(&mut fight);
    let pool = TargetPool::from_fight(&fight);
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestAiQueue"),
                },
                cards: vec![CardInfo {
                    uid: Some(-1),
                    skill_id: Some(100),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();

    let result = run_promotions(
        &pool,
        &mut managers,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &promotions,
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();

    assert!(!managers.card.has_uncleaned_ai_cards(-1));
    assert_eq!(steps.len(), 1);
    assert_eq!(
        steps[0]
            .act_effect
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            sonettobuf::effect_type_enum::EffectType::Fightstep as i32,
            sonettobuf::effect_type_enum::EffectType::Changehero as i32,
        ]
    );
    assert_eq!(
        steps[0].act_effect[0]
            .fight_step
            .as_ref()
            .unwrap()
            .act_effect[0]
            .effect_type,
        Some(sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32)
    );
    assert_eq!(
        steps[0].act_effect[1].entity.as_ref().unwrap().uid,
        Some(-2)
    );
}

#[test]
fn defender_reserve_entry_cleans_every_defeated_slot_before_activation() {
    init_config();
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(100),
        position: Some(position),
        ..Default::default()
    };
    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: [(10, 31390163), (11, 31270412)]
                .into_iter()
                .map(|(uid, buff_id)| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(1000 + uid),
                        from_uid: Some(uid),
                        buff_id: Some(buff_id),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1), entity(-2, 2)],
            sub_entitys: vec![entity(-3, -1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let starting_pool = TargetPool::from_fight(&fight);
    let summoned = managers
        .execute_entity(crate::engine::manager::entity::EntityCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60008, "Summon"),
            },
            source_uid: -2,
            target_uid: -2,
            operation: crate::engine::manager::entity::EntityOperation::SummonCombatant {
                model_id: 30111003,
                position: 3,
            },
        })
        .unwrap()
        .entity
        .uid
        .unwrap();
    assert!(starting_pool.entity(summoned).is_none());
    for uid in [-1, summoned] {
        managers
            .hp
            .lose(uid, managers.hp.current(uid), 0, None)
            .unwrap();
    }
    let defeated = managers.entity.defeated_main_uids(2, &managers.hp);
    let promotions = managers.promote_reserves(&mut fight);
    let pool = TargetPool::from_fight(&fight);
    let result = run_defender_reserve_entries(
        BattleAccess::new(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &promotions,
        &defeated,
    )
    .unwrap();

    let [phase] = result.frames.as_slice() else {
        panic!("expected one defender reserve entry phase");
    };
    assert_eq!(
        phase.owner,
        FrameOwner::RoundPhase(RoundPhase::DefenderReserveEntry)
    );
    let [
        FrameItem::Child(first),
        FrameItem::Child(second),
        FrameItem::Change(entry),
        activation @ ..,
    ] = phase.items.as_slice()
    else {
        panic!("expected card cleanup before entry, got {:?}", phase.items);
    };
    for (frame, uid) in [(first, -1), (second, summoned)] {
        let [FrameItem::Change(change)] = frame.items.as_slice() else {
            panic!("expected a committed card cleanup");
        };
        let BattleChange::Card(cards) = &**change else {
            panic!("expected a card change");
        };
        assert_eq!(
            cards
                .owner_removal
                .as_ref()
                .map(|removal| removal.owner_uid),
            Some(uid)
        );
    }
    assert!(
        matches!(&**entry, BattleChange::EntityPromotion(promotion) if promotion.entering_uid == -3)
    );
    let halo_casters = activation
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(frame) => match frame.owner {
                FrameOwner::BuffRule { emitter_uid, .. } => Some(emitter_uid),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(halo_casters, [10, 11]);
    assert!(managers.buff.has_buff_id(-3, 31390164));
    assert!(managers.buff.has_buff_id(-3, 31270413));
}

#[test]
fn promoted_defender_joins_the_normal_round_start_once() {
    init_config();
    let entity = |uid, hp, position, passive_skill| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        ex_point: Some(0),
        position: Some(position),
        passive_skill,
        ..Default::default()
    };
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 100, 1, Vec::new()), entity(-2, 0, 2, Vec::new())],
            sub_entitys: vec![entity(-3, 100, -1, vec![40])],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let promotions = managers.promote_reserves(&mut fight);
    managers.sync_roster(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![slot],
    });
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        current_round: 2,
        ..Default::default()
    };

    run_promotions(
        &pool,
        &mut managers,
        &catalog,
        &mut determinism,
        context,
        &promotions,
    )
    .unwrap();
    run_before_ai_round_start(
        BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
        2,
        &[],
        None,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(-3), 1);
}
