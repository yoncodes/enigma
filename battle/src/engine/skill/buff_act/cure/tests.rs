use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    event::{payload::HitEvent, subscription::SubscriptionKey},
    manager::hp::HurtDamageFromType,
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

#[test]
fn periodic_cure_uses_the_owners_effective_attack() {
    let fight = Fight {
        version: Some(6),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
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
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 600104,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(EventKind::RoundStart, DefinitionKey::new(201, "Cure")),
        act_type: "Cure".to_owned(),
        effect_time: 102,
        effect_condition: 0,
        args: vec![0, AttrId::Attack as i32, 500],
        raw: "201#0#102#500".to_owned(),
    };

    assert!(matches!(
        round_start(&managers, &subscriber, &BattleEvent::RoundStart),
        Some(ops) if matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
                amount: 500,
                config_effect: 201,
                ..
            })))]
        )
    ));

    let current = BattleManagers::seeded(&Fight {
        version: Some(7),
        ..fight
    });
    assert!(matches!(
        round_start(&current, &subscriber, &BattleEvent::RoundStart),
        Some(ops) if matches!(
            ops.as_slice(),
            [
                RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult {
                    target_uid: 10,
                    effect_type,
                    effect_num: 600104,
                    buff_act_id: 201,
                    ..
                }),
                RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
                    target_uid: 10,
                    amount: 500,
                    config_effect: 0,
                    ..
                })))
            ] if *effect_type == EffectType::Cure as i32
        )
    ));
}

#[test]
fn periodic_cure_at_full_hp_dispatches_without_an_activation() {
    use crate::engine::{
        runtime::determinism::RoundDeterminism,
        skill::{buff_act, effect::SkillEffectCatalog, target::TargetPool},
    };

    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(EventKind::RoundStart, DefinitionKey::new(201, "Cure")),
        act_type: "Cure".to_owned(),
        effect_time: 102,
        effect_condition: 0,
        args: vec![0, AttrId::LostHp as i32, 200],
        raw: "201#0#99#200".to_owned(),
    };
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();
    for version in [6, 7] {
        let fight = Fight {
            version: Some(version),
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
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let ops = buff_act::try_rule_ops(buff_act::registry::RuntimeContext {
            managers: &managers,
            pool: &TargetPool::from_fight(&fight),
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &subscriber,
            event: Some(&BattleEvent::RoundStart),
            paid_assist_grants: &[],
        })
        .unwrap()
        .expect("a valid Cure tick can heal zero");
        assert!(ops.is_empty());
    }
}

#[test]
fn advanced_cure_uses_source_attack_and_advances_only_its_buff_when_hit_at_low_hp() {
    crate::test_support::init_config();
    let managers = BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(4_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    current_hp: Some(300),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(30),
                        buff_id: Some(30091111),
                        from_uid: Some(10),
                        duration: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let subscriber = BuffActSubscriber {
        owner_uid: 20,
        source_uid: 10,
        buff_uid: 30,
        buff_id: 30091111,
        team_type: 1,
        owner_alive: true,
        amount: 2,
        key: SubscriptionKey::new(
            EventKind::BeAttacked,
            DefinitionKey::new(849, "AdvancedCure"),
        ),
        act_type: "AdvancedCure".to_owned(),
        effect_time: 102,
        effect_condition: 0,
        args: vec![2, AttrId::Attack as i32, 500, 400],
        raw: "849#2#102#500#400".to_owned(),
    };
    let event = BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "Damage"),
        },
        source_uid: -1,
        target_uid: 20,
        skill_id: 1,
        amount: 10,
        resolved_damage: 10,
        shield_absorbed: 0,
        is_crit: false,
        career_restraint: false,
        damage_from: HurtDamageFromType::Skill,
        typed_attack: None,
        share_count: 0,
        received_share_count: 0,
        action_receipts: Vec::new(),
        defeat: None,
        assassinate: false,
        ignore_riposte: false,
    });

    assert!(matches!(
        advanced(&managers, &subscriber, &event),
        Some(ops) if matches!(
            ops.as_slice(),
            [
                RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
                    amount: 2_000,
                    config_effect: 849,
                    source_uid: 10,
                    target_uid: 20,
                    ..
                }))),
                RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
                    amount: 2_000,
                    config_effect: 849,
                    source_uid: 10,
                    target_uid: 20,
                    ..
                }))),
                RuleOp::Command(BattleCommand::Buff(BuffCommand::AdvanceDuration(
                    BuffDurationAdvance {
                        take_stage: 103,
                        buff_uids,
                        ..
                    }
                )))
            ] if buff_uids.as_deref() == Some([30].as_slice())
        )
    ));

    let periodic = advanced(&managers, &subscriber, &BattleEvent::RoundStart).unwrap();
    assert_eq!(periodic.len(), 2);
    assert!(periodic.iter().all(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
            amount: 2_000,
            ..
        })))
    )));

    let mut inactive = subscriber.clone();
    inactive.owner_uid = 10;
    inactive.buff_uid = 31;
    let BattleEvent::Hit(ref hit) = event else {
        unreachable!()
    };
    let inactive_event = BattleEvent::Hit(HitEvent {
        target_uid: 10,
        ..hit.clone()
    });
    assert!(matches!(
        advanced(&managers, &inactive, &inactive_event),
        Some(ops) if ops.is_empty()
    ));

    let mut killed = managers;
    killed.hp.lose(20, 300, 0, None);
    assert!(matches!(
        advanced(&killed, &subscriber, &event),
        Some(ops) if ops.is_empty()
    ));
}

#[test]
fn v7_advanced_cure_round_start_uses_zero_config_effect_and_emits_buff_snapshot() {
    crate::test_support::init_config();
    let managers = BattleManagers::seeded(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(4_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    current_hp: Some(800),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(30),
                        buff_id: Some(30091111),
                        from_uid: Some(10),
                        duration: Some(2),
                        layer: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let subscriber = BuffActSubscriber {
        owner_uid: 20,
        source_uid: 10,
        buff_uid: 30,
        buff_id: 30091111,
        team_type: 1,
        owner_alive: true,
        amount: 2,
        key: SubscriptionKey::new(
            EventKind::RoundStart,
            DefinitionKey::new(849, "AdvancedCure"),
        ),
        act_type: "AdvancedCure".to_owned(),
        effect_time: 102,
        effect_condition: 0,
        args: vec![2, AttrId::Attack as i32, 500, 400],
        raw: "849#2#102#500#400".to_owned(),
    };

    let ops = advanced(&managers, &subscriber, &BattleEvent::RoundStart).unwrap();
    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
                amount: 2_000,
                config_effect: 0,
                source_uid: 10,
                target_uid: 20,
                ..
            }))),
            RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
                amount: 2_000,
                config_effect: 0,
                source_uid: 10,
                target_uid: 20,
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::SetAmount(
                crate::engine::manager::buff::BuffSetAmount {
                    target_uid: 20,
                    buff_uid: 30,
                    amount: crate::engine::manager::buff::BuffAmount::Layer(2),
                    ..
                }
            )))
        ]
    ));
}
