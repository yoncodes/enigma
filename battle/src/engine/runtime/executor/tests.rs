use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute, PowerInfo};

use super::*;
use crate::engine::{
    event::kind::EventKind,
    manager::{
        buff::{BuffCommand, BuffGrant, BuffRemove, BuffRemoveSelector, CommandOrigin},
        card::{CardAddCrystal, CardCommand},
        eureka::{EUREKA_RESOURCE_ID, EurekaChange, EurekaCommand},
        ex_point::{ExPointChange, ExPointCommand},
        hp::{DamageEffectKind, HpCommand, HpDamage, HpKill, HurtDamageFromType, HurtInfoData},
        shield::{ShieldCarrierDuration, ShieldCarrierUid, ShieldCommand, ShieldScope},
    },
    skill::rule::{DefinitionKey, RuleDomain},
};

mod magic_circle_level;

#[test]
fn crystal_card_does_not_consume_buff_uids() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60245, "CrystalAddCard"),
    };

    execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::Card(CardCommand::AddCrystal(
            CardAddCrystal {
                origin,
                card: sonettobuf::CardInfo {
                    uid: Some(10),
                    skill_id: Some(100),
                    temp_card: Some(true),
                    ..Default::default()
                },
                rank_group: vec![100, 101, 102],
            },
        ))),
    )
    .unwrap();
    let RuleOutcome::Buff(changes) = execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id: 101,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))),
    )
    .unwrap() else {
        panic!("expected buff outcome");
    };

    assert_eq!(changes.change.added.unwrap().buff.uid, Some(1002));
}

#[test]
fn exact_rule_command_reaches_the_buff_transaction() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let output = RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(503, "AddToTarget"),
        },
        source_uid: 10,
        target_uid: 10,
        buff_id: 101,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    })));
    let mut events = EventBus::default();

    let RuleOutcome::Buff(changes) =
        execute_test_rule_op(&mut managers, &mut events, output).expect("committed buff change")
    else {
        panic!("expected buff outcome");
    };

    assert_eq!(changes.change.added.unwrap().buff.buff_id, Some(101));
    assert_eq!(
        events.pop().map(|event| event.kind()),
        Some(EventKind::BuffAdded)
    );
}

#[test]
fn shield_event_observes_the_committed_team_shared_value() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    let outcome = execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::Shield(ShieldCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60290, "SupplyTeamShareShield"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 31430144,
            attribute_owner: crate::engine::manager::shield::ShieldAttributeOwner::Source,
            amount_attr: crate::engine::entity::attr::AttrId::Attack,
            amount_rate: 2_800,
            multiplier_bonus: None,
            cap: crate::engine::manager::shield::ShieldCap::Attribute {
                attr: crate::engine::entity::attr::AttrId::Attack,
                rate: 12_500,
            },
            scope: ShieldScope::TeamShared,
            carrier_uid: ShieldCarrierUid::Definition,
            carrier_duration: ShieldCarrierDuration::Refresh,
        })),
    )
    .unwrap();

    let RuleOutcome::Shield(changes) = outcome else {
        panic!("expected shield outcome");
    };
    assert_eq!(
        changes
            .buff
            .as_ref()
            .and_then(|buff| buff.change.added.as_ref())
            .and_then(|added| {
                added
                    .buff
                    .act_info
                    .iter()
                    .find(|info| info.act_id == Some(1125))
            })
            .map(|info| info.param.as_slice()),
        Some([2_800].as_slice())
    );
    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::BuffAdded(event))
            if event.act_id == 1125 && event.act_value == 2_800
    ));
}

#[test]
fn buff_events_are_available_between_fifo_commands() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let grant = || {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id: 101,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })))
    };

    execute_test_rule_op(&mut managers, &mut events, grant()).unwrap();
    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::BuffAdded(_))
    ));
    execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
            origin,
            target_uid: 10,
            selector: BuffRemoveSelector::ExactId(101),
        }))),
    )
    .unwrap();
    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::BuffRemoved(_))
    ));
    execute_test_rule_op(&mut managers, &mut events, grant()).unwrap();
    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::BuffAdded(_))
    ));
}

#[test]
fn committed_damage_publishes_hp_loss_hit_then_death() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(50),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    let output = RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(HpDamage {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(10001, "Damage"),
        },
        source_uid: 1,
        target_uid: 10,
        amount: 80,
        config_effect: 7,
        effect_kind: DamageEffectKind::Normal,
        typed_attack: None,
        assassinate: false,
        ignore_riposte: false,
        hurt: HurtInfoData {
            from_uid: 1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 0,
            skill_id: 123,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        },
        leech: None,
    })));

    assert!(matches!(
        execute_test_rule_op(&mut managers, &mut events, output),
        Ok(RuleOutcome::Hp(_))
    ));
    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::HpLost { amount: 50, .. })
    ));
    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::Hit(hit))
            if hit.target_uid == 10 && hit.skill_id == 123
    ));
    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::EntityDied(death))
            if death.target_uid == 10
    ));
    assert!(events.is_empty());
}

#[test]
fn hp_batch_preserves_command_death_order() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: [-1, -2]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(1),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60019, "KillTargets"),
    };
    let mut outcome = execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::HpBatch(
            [-2, -1]
                .into_iter()
                .map(|target_uid| {
                    HpCommand::Kill(HpKill {
                        origin,
                        source_uid: 10,
                        target_uid,
                        config_effect: 60019,
                    })
                })
                .collect(),
        )),
    )
    .unwrap();

    assert_eq!(
        outcome
            .take_deaths()
            .into_iter()
            .map(|death| death.transition().target_uid)
            .collect::<Vec<_>>(),
        vec![-2, -1]
    );
}

#[test]
fn fixed_hurt_resolves_damage_bearing_commands_but_not_plain_hp_loss() {
    crate::test_support::init_config();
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
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-3),
                    current_hp: Some(100),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(1),
                        buff_id: Some(2_112_021),
                        from_uid: Some(-2),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-4),
                    current_hp: Some(100),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(2),
                        buff_id: Some(11_440_011),
                        from_uid: Some(-4),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(10001, "Damage"),
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();

    let damage = RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(HpDamage {
        origin,
        source_uid: 10,
        target_uid: -3,
        amount: 500,
        config_effect: 0,
        effect_kind: DamageEffectKind::Critical,
        typed_attack: None,
        assassinate: false,
        ignore_riposte: false,
        hurt: HurtInfoData {
            from_uid: 10,
            is_crit: true,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 1,
            skill_id: 1,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        },
        leech: None,
    })));
    let RuleOutcome::Hp(execution) =
        execute_test_rule_op(&mut managers, &mut events, damage).unwrap()
    else {
        panic!("expected HP outcome");
    };
    assert_eq!(execution.changes.damage.as_ref().unwrap().amount, 1);
    assert_eq!(execution.changes.hp.as_ref().unwrap().delta, -1);
    assert_eq!(managers.hp.current(-3), 99);

    let hurt_loss = RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
        crate::engine::manager::hp::HpLoss {
            origin,
            source_uid: 10,
            target_uid: -3,
            amount: 50,
            config_effect: 0,
            hurt: Some(HurtInfoData {
                from_uid: 10,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: 726,
                buff_uid: 1,
                hurt_effect_type: 0,
                display_amount: Some(50),
            }),
        },
    )));
    let mut hurt_events = EventBus::default();
    let RuleOutcome::Hp(execution) =
        execute_test_rule_op(&mut managers, &mut hurt_events, hurt_loss).unwrap()
    else {
        panic!("expected HP outcome");
    };
    let change = execution.changes.hp.as_ref().unwrap();
    assert_eq!(change.delta, -1);
    assert_eq!(change.hurt.unwrap().reduce_hp, -1);
    assert_eq!(change.hurt.unwrap().display_amount, Some(50));
    assert_eq!(execution.changes.applied_damage(), 1);
    assert_eq!(managers.hp.current(-3), 98);
    assert_eq!(managers.hp.total_damage_dealt(10), 2);
    assert_eq!(managers.hp.total_damage_taken(-3), 2);
    assert!(matches!(
        hurt_events.pop(),
        Some(crate::engine::event::payload::BattleEvent::HpLost { amount: 1, .. })
    ));
    assert!(hurt_events.is_empty());

    execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
            crate::engine::manager::hp::HpLoss {
                origin,
                source_uid: -3,
                target_uid: -3,
                amount: 10,
                config_effect: 0,
                hurt: None,
            },
        ))),
    )
    .unwrap();
    assert_eq!(managers.hp.current(-3), 88);

    let zero_damage = RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(HpDamage {
        origin,
        source_uid: 10,
        target_uid: -4,
        amount: 500,
        config_effect: 0,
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
            skill_id: 1,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        },
        leech: None,
    })));
    let mut zero_events = EventBus::default();
    let RuleOutcome::Hp(execution) =
        execute_test_rule_op(&mut managers, &mut zero_events, zero_damage).unwrap()
    else {
        panic!("expected HP outcome");
    };
    assert_eq!(execution.changes.damage.as_ref().unwrap().amount, 0);
    assert!(execution.changes.hp.is_none());
    assert_eq!(managers.hp.current(-4), 100);
    assert!(matches!(
        zero_events.pop(),
        Some(crate::engine::event::payload::BattleEvent::Hit(hit))
            if hit.target_uid == -4 && hit.amount == 0
    ));
    assert!(zero_events.is_empty());

    let zero_hurt_loss = || {
        HpCommand::Lose(crate::engine::manager::hp::HpLoss {
            origin,
            source_uid: 10,
            target_uid: -4,
            amount: 50,
            config_effect: 0,
            hurt: Some(HurtInfoData {
                from_uid: 10,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: 726,
                buff_uid: 1,
                hurt_effect_type: 0,
                display_amount: Some(50),
            }),
        })
    };
    assert!(matches!(
        execute_test_rule_op(
            &mut managers,
            &mut zero_events,
            RuleOp::Command(BattleCommand::Hp(zero_hurt_loss())),
        ),
        Ok(RuleOutcome::Hp(_))
    ));
    assert!(matches!(
        execute_test_rule_op(
            &mut managers,
            &mut zero_events,
            RuleOp::Command(BattleCommand::HpBatch(vec![
                zero_hurt_loss(),
                zero_hurt_loss(),
            ])),
        ),
        Ok(RuleOutcome::HpBatch(_))
    ));
    assert_eq!(managers.hp.current(-4), 100);
}

#[test]
fn committed_resources_publish_change_and_overflow_facts() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                ex_point: Some(4),
                power_infos: vec![PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(4),
                    max: Some(5),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    let ex_origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(20002, "AddExPoint"),
    };

    execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::ExPoint(ExPointCommand::Change(
            ExPointChange {
                origin: ex_origin,
                source_uid: 10,
                target_uid: 10,
                delta: 3,
                config_effect: 0,
                effect_type: 0,
            },
        ))),
    )
    .unwrap();

    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::ExPointChanged(event))
            if event.applied_delta == 1 && event.kind.as_wire() == 0
    ));
    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::ExPointOverflow(event))
            if event.overflow == 2
    ));

    execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::Eureka(EurekaCommand::Change(EurekaChange {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(50017, "ChangePower"),
            },
            source_uid: 10,
            target_uid: 10,
            power_id: EUREKA_RESOURCE_ID,
            delta: 3,
            effect_type: 0,
        }))),
    )
    .unwrap();

    assert!(matches!(
        events.pop(),
        Some(crate::engine::event::payload::BattleEvent::EurekaChanged(event))
            if event.applied_delta == 1 && event.overflow == 2
    ));
    assert!(events.is_empty());
}

#[test]
fn partial_resistance_resists_on_a_crit_style_roll() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(103370111),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let daze = || {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: -1,
            buff_id: 4011,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })))
    };

    let outcomes = (0..32)
        .map(|seed| {
            let mut managers = BattleManagers::seeded(&fight);
            let mut determinism =
                crate::engine::runtime::determinism::RoundDeterminism::with_seed(seed);
            // Daze Resistance 600 for this monster: resisted when the crit roll lands under 600.
            let expected = determinism.clone().roll_crit(4011, 10, -1, 600);
            execute_rule_op(
                &mut managers,
                &mut EventBus::default(),
                &mut determinism,
                daze(),
            )
            .unwrap();
            assert_eq!(!managers.buff.has_buff_id(-1, 4011), expected);
            expected
        })
        .collect::<Vec<_>>();

    assert!(outcomes.contains(&true) && outcomes.contains(&false));
}

#[test]
fn moxie_reduction_resistance_keeps_the_resource_unchanged() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(103370111),
                current_hp: Some(100),
                ex_point: Some(3),
                ex_point_max: Some(5),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let command = || {
        RuleOp::Command(BattleCommand::ExPoint(ExPointCommand::Reduce(
            ExPointChange {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(30001, "DelExPoint"),
                },
                source_uid: 10,
                target_uid: -1,
                delta: -1,
                config_effect: 1,
                effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
            },
        )))
    };

    let outcomes = (0..32)
        .map(|seed| {
            let mut managers = BattleManagers::seeded(&fight);
            let mut determinism =
                crate::engine::runtime::determinism::RoundDeterminism::with_seed(seed);
            let expected = determinism.clone().roll_crit(30001, 10, -1, 600);
            let outcome = execute_rule_op(
                &mut managers,
                &mut EventBus::default(),
                &mut determinism,
                command(),
            )
            .unwrap();

            assert_eq!(managers.ex_point.get(-1), if expected { 3 } else { 2 });
            assert_eq!(
                matches!(
                    outcome,
                    RuleOutcome::ExPoint(ExPointChanges::Resisted {
                        target_uid: -1,
                        resistance_id: 409,
                    })
                ),
                expected
            );
            expected
        })
        .collect::<Vec<_>>();

    assert!(outcomes.contains(&true) && outcomes.contains(&false));
}

#[test]
fn moving_a_mark_removes_it_from_the_sources_previous_holder() {
    crate::test_support::init_config();
    let ally = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        buffs,
        ..Default::default()
    };
    let mark = |uid, from_uid| sonettobuf::BuffInfo {
        uid: Some(uid),
        buff_id: Some(11410111),
        from_uid: Some(from_uid),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                ally(10, vec![mark(1, -1)]),
                ally(20, vec![mark(2, -2)]),
                ally(30, vec![]),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![ally(-1, vec![]), ally(-2, vec![])],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();

    execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::BuffMoveToHolder(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: -1,
            target_uid: 30,
            buff_id: 11410111,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })),
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(10, 11410111));
    assert!(managers.buff.has_buff_id(20, 11410111));
    assert!(managers.buff.has_buff_id(30, 11410111));
}

#[test]
fn applied_damage_excludes_redirected_injury_bank_absorb_damage() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(5_000),
                    attr: Some(HeroAttribute {
                        hp: Some(5_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(1),
                    current_hp: Some(5_000),
                    attr: Some(HeroAttribute {
                        hp: Some(5_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-6),
                team_type: Some(2),
                current_hp: Some(5_000),
                attr: Some(HeroAttribute {
                    hp: Some(5_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(20010, "Bloodlust"),
    };
    let make_hit = |managers: &mut BattleManagers,
                    events: &mut EventBus,
                    target_uid: i64,
                    damage_from: HurtDamageFromType| {
        let RuleOutcome::Hp(execution) = execute_test_rule_op(
            managers,
            events,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(HpDamage {
                origin,
                source_uid: -6,
                target_uid,
                amount: 887,
                config_effect: -1,
                effect_kind: DamageEffectKind::Normal,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: HurtInfoData {
                    from_uid: -6,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 730831,
                    skill_id: 40110331,
                    damage_from,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: 2,
                    display_amount: None,
                },
                leech: None,
            }))),
        )
        .unwrap() else {
            panic!("expected HP outcome");
        };
        *execution
    };

    let make_absorb = |managers: &mut BattleManagers, events: &mut EventBus, target_uid: i64| {
        let RuleOutcome::Hp(execution) = execute_test_rule_op(
            managers,
            events,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
                crate::engine::manager::hp::HpLoss {
                    origin,
                    source_uid: -6,
                    target_uid,
                    amount: 887,
                    config_effect: -1,
                    hurt: Some(HurtInfoData {
                        from_uid: -6,
                        is_crit: false,
                        career_restraint: false,
                        reduce_hp: 0,
                        effect_id: 730831,
                        skill_id: 40110331,
                        damage_from: HurtDamageFromType::AbsorbHurt,
                        buff_act_id: 0,
                        buff_uid: 0,
                        hurt_effect_type: 192,
                        display_amount: None,
                    }),
                },
            ))),
        )
        .unwrap() else {
            panic!("expected HP outcome");
        };
        *execution
    };

    let redirected = make_absorb(&mut managers, &mut events, 10);
    let mut primary = make_hit(&mut managers, &mut events, 20, HurtDamageFromType::Skill);
    primary.redirected = Some(Box::new(redirected));
    assert_eq!(RuleOutcome::Hp(Box::new(primary)).applied_damage(), 887);

    let batch_absorb = make_absorb(&mut managers, &mut events, 10);
    let batch_primary = make_hit(&mut managers, &mut events, 20, HurtDamageFromType::Skill);
    assert_eq!(
        RuleOutcome::HpBatch(vec![batch_absorb, batch_primary]).applied_damage(),
        887
    );
}
