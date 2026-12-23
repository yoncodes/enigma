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
        runtime
            .managers
            .hero_sp_attributes(&runtime.fight, runtime.wire.schema)[0]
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

#[test]
fn reconnect_state_projects_indicators_field_blood_pool_summons_and_clears_steps() {
    use crate::engine::{
        manager::{
            field::{FieldCommand, FieldDefinition, FieldOperation},
            gauge::{GaugeCommand, GaugeKey, GaugeKind, GaugeOperation, GaugeOwner},
            indicator::{IndicatorCommand, IndicatorId},
            summon::{SummonCommand, SummonOperation},
        },
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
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
        cur_round: Some(1),
        cur_wave: Some(1),
        version: Some(7),
        ..Default::default()
    };
    let mut runtime = BattleRuntime::new(catalog, fight, Default::default()).unwrap();
    runtime
        .start_round(Some(RoundDeterminism::with_seed(99)))
        .unwrap();
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "ReconnectSnapshot"),
    };
    runtime.managers.indicator.add(IndicatorCommand {
        indicator_id: IndicatorId::BossRushScore as i32,
        amount: 123_456,
        config_effect: 60016,
    });
    runtime.managers.indicator.add(IndicatorCommand {
        indicator_id: IndicatorId::ZongMaoTechniqueScore as i32,
        amount: 5_000,
        config_effect: 60016,
    });
    runtime
        .managers
        .field
        .execute_command(FieldCommand {
            origin,
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 100_051,
                    duration: 3,
                },
                create_uid: 10,
                initial_level: 2,
                thresholds: Vec::new(),
            },
        })
        .unwrap();
    let blood_key = GaugeKey {
        kind: GaugeKind::Bloodtithe,
        owner: GaugeOwner::Team(1),
    };
    runtime
        .managers
        .gauge
        .execute_command(GaugeCommand::new(
            origin,
            blood_key,
            GaugeOperation::Enable { max: Some(32) },
        ))
        .unwrap();
    runtime
        .managers
        .gauge
        .execute_command(GaugeCommand::new(
            origin,
            blood_key,
            GaugeOperation::ChangeValue { delta: 14 },
        ))
        .unwrap();
    runtime
        .managers
        .summon
        .execute_command(SummonCommand {
            origin,
            owner_uid: 10,
            summoned_id: 101,
            operation: SummonOperation::Add {
                target_uid: 10,
                count: 1,
                level: 2,
            },
        })
        .unwrap();

    let (snapshot, last_round) = runtime.reconnect_state();
    let attacker = snapshot.attacker.as_ref().unwrap();
    assert_eq!(
        attacker
            .indicators
            .iter()
            .map(|item| (item.inticator_id.unwrap(), item.num.unwrap()))
            .collect::<Vec<_>>(),
        vec![(4, 123_456), (6, 5_000)]
    );
    let magic = snapshot.magic_circle.as_ref().unwrap();
    assert_eq!(magic.magic_circle_id, Some(100_051));
    assert_eq!(magic.round, Some(3));
    assert_eq!(magic.electric_level, Some(2));
    let blood = attacker.blood_pool.as_ref().unwrap();
    assert_eq!((blood.value, blood.max), (Some(14), Some(32)));
    assert_eq!(attacker.entitys[0].summoned_list.len(), 1);
    assert_eq!(attacker.entitys[0].summoned_list[0].summoned_id, Some(101));

    let round = last_round.unwrap();
    assert!(round.fight_step.is_empty());
    assert!(round.next_round_begin_step.is_empty());
    assert!(round.fight_step_bytes.is_none());
    assert!(round.before_cards1.is_empty());
    assert!(round.team_a_cards1.is_empty());
    assert!(round.before_cards2.is_empty());
    assert!(round.team_a_cards2.is_empty());

    let cards = runtime.reconnect_card_info_push();
    assert!(cards.deal_card_group.is_empty());
    assert_eq!(cards.act_point, round.act_point);
    assert_eq!(cards.move_num, round.move_num);
}
