use super::*;

#[test]
fn refill_and_all_compositions_grant_cloth_power() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            cloth_id: Some(1),
            ..Default::default()
        }),
        ..Default::default()
    };
    let power = crate::catalog::BattleCatalog::new(crate::test_support::game_data())
        .cloth_power(&fight)
        .unwrap();
    assert_eq!(
        power,
        crate::engine::round::power::ClothPower::for_fight(
            crate::test_support::game_data(),
            &fight,
        )
        .unwrap()
    );

    assert_eq!(
        power.after_card_change(
            15,
            crate::engine::manager::card::CardChangeKind::Refilled,
            false,
            1,
        ),
        17
    );
    assert_eq!(
        power.after_card_change(
            15,
            crate::engine::manager::card::CardChangeKind::Composed,
            false,
            1,
        ),
        17
    );
    assert_eq!(
        power.after_card_change(
            15,
            crate::engine::manager::card::CardChangeKind::Played,
            false,
            0,
        ),
        19
    );
}

#[test]
fn committed_cards_grant_cloth_power_without_waiting_for_execution() {
    use crate::engine::{
        manager::card::{CardChangeKind, CardChanges, PlayedCard},
        runtime::{drain::DrainResult, executor::RuleOutcome},
        skill::action::{ActionEvent, SkillLifecycle},
    };

    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            cloth_id: Some(1),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let played = |card_index, skill_id| {
        RuleOutcome::Card(Box::new(CardChanges {
            origin: None,
            kind: CardChangeKind::Played,
            before: Vec::new(),
            after: Vec::new(),
            added: None,
            played: Some(PlayedCard {
                card: CardInfo {
                    skill_id: Some(skill_id),
                    ..Default::default()
                },
                caster_uid: 10,
                card_index,
                history_index: 0,
                hand_index: None,
                play_hand_position: None,
                hand_anchor: None,
                skill_id: 100,
                judged_rank: None,
                ultimate_rank: None,
                uses_action_point: false,
                rank_change_pending: false,
                rewritten: false,
                target_uid: Some(-1),
                recorded_skill: None,
            }),
            drawn: Vec::new(),
            composed_owners: Vec::new(),
            operation: None,
            queued_use_card: None,
            assist_action: None,
            rank_results: Vec::new(),
            area_cards: Vec::new(),
            consumed_indices: Vec::new(),
            expired_indices: Vec::new(),
            stored_precasts: Vec::new(),
            consumed_owner_uid: None,
            consumption_kind: None,
            entity: None,
            hand_limit: None,
            owner_removal: None,
            sovereign_boost: None,
            ai_invalidations: Vec::new(),
            ai_queue: None,
            team_cards: None,
        }))
    };

    managers.player.set_power(15);
    round::apply_cloth_power(
        &mut managers,
        &DrainResult {
            outcomes: vec![played(1, 31446011)],
            ..Default::default()
        },
        &[],
    );
    assert_eq!(managers.player.power(), 19);

    managers.player.set_power(15);
    round::apply_cloth_power(
        &mut managers,
        &DrainResult {
            outcomes: vec![
                played(1, 100),
                played(2, 100),
                RuleOutcome::SkillLifecycle(SkillLifecycle::ActionCompleted(ActionEvent {
                    card_index: 1,
                    ..Default::default()
                })),
            ],
            ..Default::default()
        },
        &[],
    );
    assert_eq!(managers.player.power(), 23);

    managers.player.set_power(15);
    round::apply_cloth_power(
        &mut managers,
        &DrainResult {
            outcomes: vec![RuleOutcome::SkillLifecycle(
                SkillLifecycle::ActionCompleted(ActionEvent {
                    card_index: 1,
                    ..Default::default()
                }),
            )],
            ..Default::default()
        },
        &[],
    );
    assert_eq!(managers.player.power(), 15);

    let device_fight = Fight {
        attacker: Some(FightTeam {
            cloth_id: Some(7),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut device_managers = crate::engine::manager::BattleManagers::seeded(&device_fight);
    device_managers.player.set_power(15);
    round::apply_cloth_power(
        &mut device_managers,
        &DrainResult {
            outcomes: vec![played(1, 100), played(2, 31446011)],
            ..Default::default()
        },
        &[],
    );
    assert_eq!(device_managers.player.power(), 20);

    let assist = |card_index, skill_id| {
        RuleOutcome::Card(Box::new(CardChanges {
            origin: None,
            kind: CardChangeKind::AssistActionQueued,
            before: Vec::new(),
            after: Vec::new(),
            added: None,
            played: None,
            drawn: Vec::new(),
            composed_owners: Vec::new(),
            operation: None,
            queued_use_card: None,
            assist_action: Some(crate::engine::manager::card::QueuedAssistAction {
                card_index,
                card: CardInfo {
                    uid: Some(-1),
                    skill_id: Some(skill_id),
                    ..Default::default()
                },
            }),
            rank_results: Vec::new(),
            area_cards: Vec::new(),
            consumed_indices: Vec::new(),
            expired_indices: Vec::new(),
            stored_precasts: Vec::new(),
            consumed_owner_uid: None,
            consumption_kind: None,
            entity: None,
            hand_limit: None,
            owner_removal: None,
            sovereign_boost: None,
            ai_invalidations: Vec::new(),
            ai_queue: None,
            team_cards: None,
        }))
    };

    managers.player.set_power(20);
    round::apply_cloth_power(
        &mut managers,
        &DrainResult {
            outcomes: vec![assist(1, 12310012)],
            ..Default::default()
        },
        &[],
    );
    assert_eq!(managers.player.power(), 24);

    managers.player.set_power(20);
    round::apply_cloth_power(
        &mut managers,
        &DrainResult {
            outcomes: vec![assist(1, 12310012)],
            ..Default::default()
        },
        &[1],
    );
    assert_eq!(managers.player.power(), 20);
}

#[test]
fn canceled_assist_action_is_reported_and_grants_no_cloth_power() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(1),
            power: Some(20),
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                model_id: Some(90001),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(crate::engine::manager::eureka::PowerType::AssistBoss.id()),
                    num: Some(10),
                    max: Some(10),
                }],
                ..Default::default()
            }),
            assist_boss_info: Some(sonettobuf::AssistBossInfo {
                skills: vec![sonettobuf::AssistBossSkillInfo {
                    skill_id: Some(12310012),
                    need_power: Some(0),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(0),
                attr: Some(sonettobuf::HeroAttribute {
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
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut determinism = RoundDeterminism::default();

    let phase = schedule::run_player_phase(
        &fight,
        crate::engine::runtime::drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            crate::engine::skill::target::TargetContext::default(),
        ),
        [crate::engine::round::command::RoundCommand::UseAssistBoss {
            skill_id: 12310012,
            target_uid: Some(-2),
        }],
        &[],
        1,
        0,
    )
    .unwrap();
    assert_eq!(phase.canceled_plays, vec![1]);

    managers.player.set_power(20);
    round::apply_cloth_power(&mut managers, &phase.drain, &phase.canceled_plays);
    assert_eq!(managers.player.power(), 20);
}

#[test]
fn use_card_queued_cloth_power_excludes_emitter_defender_and_canceled_actions() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(1),
            power: Some(20),
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3113),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                skill_group1: vec![31130111],
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(30),
                    buff_id: Some(31130131),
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
                position: Some(1),
                current_hp: Some(0),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let queued = |uid, team_type, card_index, skill_id| {
        crate::engine::runtime::executor::RuleOutcome::Card(Box::new(
            crate::engine::manager::card::CardChanges::use_card_queued(
                crate::engine::manager::card::QueuedUseCard {
                    card_index,
                    card: CardInfo {
                        uid: Some(uid),
                        skill_id: Some(skill_id),
                        ..Default::default()
                    },
                    team_type,
                    source_skill_id: 0,
                    reserve_id: 0,
                    action: None,
                },
            ),
        ))
    };

    managers.player.set_power(20);
    round::apply_cloth_power(
        &mut managers,
        &crate::engine::runtime::drain::DrainResult {
            outcomes: vec![queued(10, 1, 4, 31460181)],
            ..Default::default()
        },
        &[],
    );
    assert_eq!(managers.player.power(), 24);

    managers.player.set_power(20);
    round::apply_cloth_power(
        &mut managers,
        &crate::engine::runtime::drain::DrainResult {
            outcomes: vec![
                queued(crate::engine::manager::emitter::UID, 1, 4, 2240001),
                queued(-1, 2, 1, 22301811),
                queued(10, 1, 5, 31460181),
            ],
            ..Default::default()
        },
        &[5],
    );
    assert_eq!(managers.player.power(), 20);

    let first = CardInfo {
        uid: Some(10),
        skill_id: Some(31130111),
        ..Default::default()
    };
    managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![
                    first.clone(),
                    CardInfo {
                        uid: Some(10),
                        skill_id: Some(31130121),
                        ..Default::default()
                    },
                ],
                draw_pile: Vec::new(),
                deck_num: 0,
            },
        ))
        .unwrap();
    managers
        .execute_card(
            crate::engine::manager::card::CardCommand::RecordCastChannel(
                crate::engine::manager::card::CardRecordCastChannel {
                    origin: crate::engine::manager::card::CARD_PLAY_ORIGIN,
                    buff_uid: 30,
                    cards: vec![first],
                },
            ),
        )
        .unwrap();
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut determinism = RoundDeterminism::default();
    let phase = schedule::run_player_phase(
        &fight,
        crate::engine::runtime::drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            crate::engine::skill::target::TargetContext::default(),
        ),
        [crate::engine::round::command::RoundCommand::MoveCard {
            from_index: 0,
            to_index: 1,
        }],
        &[],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    assert_eq!(phase.canceled_plays, vec![1]);

    managers.player.set_power(20);
    round::apply_cloth_power(&mut managers, &phase.drain, &phase.canceled_plays);
    // MoveCard grants +3; the canceled UseCardQueued action grants 0.
    assert_eq!(managers.player.power(), 23);

    let extra_phase = schedule::run_extra_round_player_phase(
        &fight,
        crate::engine::runtime::drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            crate::engine::skill::target::TargetContext::default(),
        ),
        std::iter::empty(),
        &[],
        1,
        crate::engine::manager::emitter::UID,
        crate::engine::mechanic::extra_round::ExtraRoundGrant {
            skill: crate::engine::skill::action::SkillRequest {
                source_uid: 10,
                skill_id: 31460181,
            },
            carrier_buff_id: 31460141,
            carrier_buff_uid: 30,
            act_key: crate::engine::skill::rule::DefinitionKey::new(1139, "MeiLeiErCharge"),
        },
    )
    .unwrap();
    assert_eq!(extra_phase.extra_round_card_index, Some(1));
    managers.player.set_power(20);
    round::apply_cloth_power(&mut managers, &extra_phase.drain, &[]);
    assert_eq!(managers.player.power(), 24);

    managers.player.set_power(20);
    round::apply_cloth_power(
        &mut managers,
        &extra_phase.drain,
        &[extra_phase.extra_round_card_index.unwrap()],
    );
    assert_eq!(managers.player.power(), 20);

    let impromptu_fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(1),
            power: Some(20),
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3113),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                skill_group1: vec![31130111],
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(20),
                    buff_id: Some(2_240_000),
                    from_uid: Some(10),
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
                position: Some(1),
                current_hp: Some(0),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut impromptu_managers = BattleManagers::seeded(&impromptu_fight);
    impromptu_managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(31130111),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 0,
            },
        ))
        .unwrap();
    let inspiration_key = crate::engine::manager::gauge::GaugeKey {
        kind: crate::engine::manager::gauge::GaugeKind::ImpromptuInspiration,
        owner: crate::engine::manager::gauge::GaugeOwner::Entity(
            crate::engine::manager::emitter::UID,
        ),
    };
    impromptu_managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            crate::engine::manager::card::CARD_PLAY_ORIGIN,
            inspiration_key,
            crate::engine::manager::gauge::GaugeOperation::Enable { max: Some(100) },
        ))
        .unwrap();
    impromptu_managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            crate::engine::manager::card::CARD_PLAY_ORIGIN,
            inspiration_key,
            crate::engine::manager::gauge::GaugeOperation::ChangeValue { delta: 1 },
        ))
        .unwrap();
    let impromptu_pool = crate::engine::skill::target::TargetPool::from_fight(&impromptu_fight);
    let impromptu_catalog =
        SkillEffectCatalog::from_fight(config::configs::get(), &impromptu_fight);
    let combined = schedule::run_extra_round_player_phase(
        &impromptu_fight,
        crate::engine::runtime::drain::BattleAccess::new(
            &mut impromptu_managers,
            &impromptu_pool,
            &impromptu_catalog,
            &mut RoundDeterminism::default(),
            crate::engine::skill::target::TargetContext::default(),
        ),
        [crate::engine::round::command::RoundCommand::PlayCard {
            card_index: 0,
            target_uid: Some(-1),
            chosen_skill_id: None,
            recorded_skill: None,
        }],
        &[],
        1,
        crate::engine::manager::emitter::UID,
        crate::engine::mechanic::extra_round::ExtraRoundGrant {
            skill: crate::engine::skill::action::SkillRequest {
                source_uid: 10,
                skill_id: 31460181,
            },
            carrier_buff_id: 31460141,
            carrier_buff_uid: 30,
            act_key: crate::engine::skill::rule::DefinitionKey::new(1139, "MeiLeiErCharge"),
        },
    )
    .unwrap();
    assert_eq!(combined.extra_round_card_index, Some(2));
    assert_eq!(combined.next_action_index, 4);
    assert_eq!(combined.canceled_plays, vec![1]);

    let add_use_cards = combined
        .drain
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            crate::engine::runtime::executor::RuleOutcome::Card(changes) => changes
                .queued_use_card
                .as_ref()
                .map(|queued| (queued.card_index, queued.card.skill_id.unwrap_or_default())),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(add_use_cards, vec![(2, 31460181), (3, 2240001)]);

    let mut canceled = combined.canceled_plays.clone();
    canceled.push(combined.extra_round_card_index.unwrap());
    impromptu_managers.player.set_power(20);
    round::apply_cloth_power(&mut impromptu_managers, &combined.drain, &canceled);
    assert_eq!(impromptu_managers.player.power(), 20);
}

#[test]
fn cloth_composition_uses_the_owners_resource_type() {
    let mut managers = crate::engine::manager::BattleManagers::default();
    managers.ex_point.register(&FightEntityInfo {
        uid: Some(1),
        ex_point_type: Some(crate::engine::manager::ex_point::ExPointKind::Common.as_wire()),
        ..Default::default()
    });
    managers.ex_point.register(&FightEntityInfo {
        uid: Some(2),
        ex_point_type: Some(crate::engine::manager::ex_point::ExPointKind::Adrenaline.as_wire()),
        ..Default::default()
    });

    assert_eq!(round::eligible_composition_count(&managers, &[1, 2]), 1);
}

#[test]
fn invalidated_blocked_card_is_reported_and_grants_no_cloth_power() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(1),
            power: Some(20),
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3120),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(100),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(1),
                        buff_id: Some(4031),
                        from_uid: Some(-1),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3126),
                    team_type: Some(1),
                    position: Some(2),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(10_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    managers
        .execute_card(crate::engine::manager::card::CardCommand::Setup(
            crate::engine::manager::card::CardSetup {
                hand: vec![
                    CardInfo {
                        uid: Some(10),
                        skill_id: Some(31200114),
                        ..Default::default()
                    },
                    CardInfo {
                        uid: Some(20),
                        skill_id: Some(31260121),
                        ..Default::default()
                    },
                ],
                draw_pile: Vec::new(),
                deck_num: 0,
            },
        ))
        .unwrap();
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31200114, 31260121], [4031]);
    let mut determinism = RoundDeterminism::default();
    let phase = schedule::run_player_phase(
        &fight,
        crate::engine::runtime::drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            crate::engine::skill::target::TargetContext::default(),
        ),
        [
            crate::engine::round::command::RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            crate::engine::round::command::RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        &[],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    assert_eq!(phase.canceled_plays, vec![1]);
    assert!(phase.drain.frames.iter().any(|frame| {
        frame.items.iter().any(|item| {
            matches!(
                item,
                crate::engine::runtime::record::FrameItem::Cue(
                    crate::engine::runtime::record::RoundCue::CardInvalid { card_index: 1, .. }
                )
            )
        })
    }));

    managers.player.set_power(20);
    round::apply_cloth_power(&mut managers, &phase.drain, &phase.canceled_plays);
    // Executed card 2 grants +4; invalidated Sleep-blocked card 1 grants 0.
    assert_eq!(managers.player.power(), 24);
}

#[test]
fn canceled_play_adjacent_composition_grants_no_cloth_power() {
    crate::test_support::init_config();
    let run = |defender_hp: i32| {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                cloth_id: Some(1),
                power: Some(20),
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        model_id: Some(3003),
                        team_type: Some(1),
                        position: Some(1),
                        current_hp: Some(1000),
                        attr: Some(sonettobuf::HeroAttribute {
                            hp: Some(1000),
                            attack: Some(5000),
                            ..Default::default()
                        }),
                        skill_group1: vec![30030111, 30030112, 30030113],
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        model_id: Some(3009),
                        team_type: Some(1),
                        position: Some(2),
                        current_hp: Some(1000),
                        skill_group1: vec![300901211, 300901221, 300901231],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    model_id: Some(1001),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(defender_hp),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(defender_hp),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_card(crate::engine::manager::card::CardCommand::Setup(
                crate::engine::manager::card::CardSetup {
                    hand: vec![
                        CardInfo {
                            uid: Some(10),
                            skill_id: Some(30030111),
                            ..Default::default()
                        },
                        CardInfo {
                            uid: Some(11),
                            skill_id: Some(300901211),
                            ..Default::default()
                        },
                        CardInfo {
                            uid: Some(10),
                            skill_id: Some(30030111),
                            ..Default::default()
                        },
                        CardInfo {
                            uid: Some(11),
                            skill_id: Some(300901211),
                            ..Default::default()
                        },
                    ],
                    draw_pile: Vec::new(),
                    deck_num: 0,
                },
            ))
            .unwrap();
        let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30030111], []);
        let mut determinism = RoundDeterminism::default();
        let phase = schedule::run_player_phase(
            &fight,
            crate::engine::runtime::drain::BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                crate::engine::skill::target::TargetContext::default(),
            ),
            [
                crate::engine::round::command::RoundCommand::PlayCard {
                    card_index: 0,
                    target_uid: Some(-1),
                    chosen_skill_id: None,
                    recorded_skill: None,
                },
                // Removing index 1 merges the two flanking 300901211 cards.
                crate::engine::round::command::RoundCommand::PlayCard {
                    card_index: 1,
                    target_uid: Some(-1),
                    chosen_skill_id: None,
                    recorded_skill: None,
                },
            ],
            &[],
            1,
            crate::engine::manager::emitter::UID,
        )
        .unwrap();

        managers.player.set_power(20);
        round::apply_cloth_power(&mut managers, &phase.drain, &phase.canceled_plays);
        (phase.canceled_plays, managers.player.power())
    };

    // Control: both plays execute (+4 + +4) and play 2's adjacent composition grants +2.
    assert_eq!(run(100_000), (Vec::new(), 30));
    // Battle ends on play 1 (+4): canceled play 2 and its adjacent composition grant 0.
    assert_eq!(run(1), (vec![2], 24));
}
