use super::*;

#[test]
fn entity_info_projects_manager_owned_state() {
    use crate::engine::{
        manager::hp::{CurrentHpSet, HpCommand},
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    crate::test_support::init_config();
    let mut runtime = runtime(Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3127),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            sp_entitys: vec![FightEntityInfo {
                uid: Some(-6),
                model_id: Some(900030304),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime
        .managers
        .execute_hp(HpCommand::SetCurrent(CurrentHpSet {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "Test"),
            },
            source_uid: 10,
            target_uid: 10,
            value: 70,
            config_effect: 0,
            effect_type: 1,
        }))
        .unwrap();

    let entity = runtime.entity_info(10).unwrap();
    assert_eq!(entity.model_id, Some(3127));
    assert_eq!(entity.current_hp, Some(70));
    assert_eq!(runtime.entity_info(-6).unwrap().model_id, Some(900030304));
    assert!(runtime.entity_info(11).is_none());
}

#[test]
fn hero_special_attributes_do_not_depend_on_record_mode() {
    crate::test_support::init_config();
    let mut runtime = runtime(Fight {
        version: Some(7),
        is_record: Some(true),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(1),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    runtime.fight.is_record = Some(false);

    assert_eq!(
        runtime.managers.hero_sp_attributes(&runtime.fight)[0]
            .attribute
            .as_ref()
            .and_then(|attribute| attribute.device_skill_rate),
        Some(0)
    );
}

#[test]
fn third_wave_entity_info_uses_the_latest_authoritative_roster() {
    crate::test_support::init_config();
    let (entitys, sub_entitys) =
        crate::engine::fight::defender::Defender::build_wave_entities(161301, 3, 2, 0).unwrap();
    let mut runtime = runtime(Fight {
        battle_id: Some(1613),
        episode_id: Some(10624),
        version: Some(7),
        cur_wave: Some(1),
        is_record: Some(true),
        defender: Some(FightTeam {
            entitys,
            sub_entitys,
            ..Default::default()
        }),
        ..Default::default()
    });

    runtime
        .managers
        .advance_wave(&mut runtime.fight, 1)
        .unwrap()
        .unwrap();
    let third = runtime
        .managers
        .advance_wave(&mut runtime.fight, 1)
        .unwrap()
        .unwrap();
    let uid = third.entering_uids[0];
    let expected = third
        .fight
        .defender
        .as_ref()
        .unwrap()
        .entitys
        .iter()
        .find(|entity| entity.uid == Some(uid))
        .unwrap();

    assert_eq!(third.wave, 3);
    assert_eq!(third.fight.is_record, Some(false));
    assert!(expected.current_hp.unwrap_or_default() > 0);
    assert_eq!(runtime.entity_info(uid).as_ref(), Some(expected));
    assert_eq!(runtime.reconnect_state().0.cur_wave, Some(3));
}

#[test]
fn wave_replacement_keeps_waiting_reserves_out_of_halo_fanout() {
    use crate::engine::{
        fight::rules::ATTACKER_SIDE_UID,
        manager::buff::{BuffCommand, BuffGrant},
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    crate::test_support::init_config();
    let mut runtime = runtime(Fight {
        battle_id: Some(120384600),
        episode_id: Some(2600101),
        version: Some(7),
        cur_wave: Some(1),
        attacker: Some(FightTeam::default()),
        defender: Some(FightTeam::default()),
        ..Default::default()
    });
    let change = runtime
        .managers
        .advance_wave(&mut runtime.fight, 3)
        .unwrap()
        .unwrap();
    let defenders = change.fight.defender.unwrap();
    assert_eq!(
        (defenders.entitys.len(), defenders.sub_entitys.len()),
        (4, 2)
    );

    runtime
        .managers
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

    for defender in defenders.entitys {
        assert!(
            runtime
                .managers
                .buff
                .has_buff_id(defender.uid.unwrap(), 9260103)
        );
    }
    for reserve in defenders.sub_entitys {
        assert!(
            !runtime
                .managers
                .buff
                .has_buff_id(reserve.uid.unwrap(), 9260103)
        );
    }
}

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
            consumed_indices: Vec::new(),
            expired_indices: Vec::new(),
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
            consumed_indices: Vec::new(),
            expired_indices: Vec::new(),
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
                    ..Default::default()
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
    assert_eq!(combined.next_action_index, 3);
    assert_eq!(combined.canceled_plays, vec![1]);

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
fn end_fight_statistics_project_owned_runtime_history() {
    use crate::engine::{
        manager::{
            buff::{BuffCommand, BuffGrant},
            hp::{DamageEffectKind, HpCommand, HpDamage, HpHeal, HpHealKind, HurtInfoData},
        },
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    crate::test_support::init_config();
    let mut runtime = runtime(Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(50),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "Test"),
    };
    runtime
        .managers
        .execute_hp(HpCommand::Damage(HpDamage {
            origin,
            source_uid: 10,
            target_uid: -1,
            amount: 30,
            config_effect: 1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: 10,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 1,
                skill_id: 101,
                damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            },
            leech: None,
        }))
        .unwrap();
    runtime
        .managers
        .execute_hp(HpCommand::Heal(HpHeal {
            origin,
            source_uid: 10,
            target_uid: 10,
            amount: 20,
            config_effect: 1,
            kind: HpHealKind::Normal,
        }))
        .unwrap();
    runtime.managers.card.reset(
        vec![CardInfo {
            uid: Some(10),
            skill_id: Some(101),
            ..Default::default()
        }],
        Vec::new(),
        0,
    );
    runtime
        .managers
        .card
        .play_card(0, Some(-1), None, None, None);
    runtime
        .managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id: 70015,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();

    let stats = runtime.attack_statistics();
    assert_eq!(stats.len(), 1);
    assert_eq!(
        (stats[0].harm, stats[0].hurt, stats[0].heal),
        (Some(30), Some(0), Some(20))
    );
    assert_eq!(stats[0].cards[0].skill_id, Some(101));
    assert_eq!(stats[0].cards[0].use_count, Some(1));
    assert_eq!(stats[0].get_buffs, vec![70015]);
}

#[test]
fn v7_end_fight_statistics_include_the_configured_attacker_assist() {
    let assist = |uid| FightEntityInfo {
        uid: Some(uid),
        ..Default::default()
    };
    for (version, expected) in [(6, vec![10]), (7, vec![10, -23])] {
        let runtime = runtime(Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![assist(10)],
                assist_boss: Some(assist(-23)),
                ..Default::default()
            }),
            defender: Some(FightTeam {
                assist_boss: Some(assist(-24)),
                ..Default::default()
            }),
            ..Default::default()
        });
        let actors = runtime
            .attack_statistics()
            .into_iter()
            .filter_map(|statistics| statistics.hero_uid)
            .collect::<Vec<_>>();
        assert_eq!(actors, expected);
    }
}

#[test]
fn v7_end_fight_statistics_include_attacker_side_buff_history() {
    use crate::engine::{
        fight::rules::ATTACKER_SIDE_UID,
        manager::buff::{BuffCommand, BuffGrant},
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    crate::test_support::init_config();
    for version in [FightVersion::V6, FightVersion::V7] {
        let mut runtime = runtime(Fight {
            version: Some(version.as_i32()),
            ..Default::default()
        });
        assert!(runtime.attack_statistics().is_empty());

        let buffs = [116385114, 116385102];
        for buff_id in buffs {
            runtime
                .managers
                .execute_buff(BuffCommand::Grant(BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(1, "AddBuff"),
                    },
                    source_uid: ATTACKER_SIDE_UID,
                    target_uid: ATTACKER_SIDE_UID,
                    buff_id,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                }))
                .unwrap();
        }

        let stats = runtime.attack_statistics();
        match version {
            FightVersion::V6 => assert!(stats.is_empty()),
            FightVersion::V7 => assert_eq!(
                stats,
                [FightStatistics {
                    hero_uid: Some(ATTACKER_SIDE_UID),
                    harm: Some(0),
                    hurt: Some(0),
                    heal: Some(0),
                    cards: vec![],
                    get_buffs: buffs.to_vec(),
                    qte_skill_use_count: None,
                }]
            ),
        }
    }
}
