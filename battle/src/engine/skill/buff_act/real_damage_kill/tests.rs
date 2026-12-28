use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    event::{
        payload::HitEvent,
        subscription::{ReactionTiming, SubscriptionKey},
    },
    skill::{
        buff_act::{BuffActFrameScope, BuffActFrameSource},
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::TargetPool,
    },
};
use crate::test_support::init_config;

fn hit_event(target_uid: i64) -> BattleEvent {
    BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(10001, "Damage"),
        },
        source_uid: 11,
        target_uid,
        skill_id: 1,
        amount: 500,
        resolved_damage: 500,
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
    })
}

#[test]
fn kill_emits_hp_loss_then_its_owned_wire_marker() {
    init_config();
    assert_eq!(EVENT, EventKind::TargetAttacked);
    let definition = super::super::registry::find(1028, "RealDamageKill").unwrap();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(10),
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
    assert_eq!(
        definition.runtime.schedule.timing_for(
            managers.catalog(),
            30,
            &[],
            EventKind::TargetAttacked
        ),
        ReactionTiming::AfterHitObservers
    );
    let subscriber = BuffActSubscriber {
        owner_uid: -1,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30,
        team_type: 2,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(EVENT, DefinitionKey::new(1028, "RealDamageKill")),
        act_type: "RealDamageKill".to_owned(),
        effect_time: 211,
        effect_condition: 0,
        args: vec![200, AttrId::Attack as i32, 40_000],
        raw: "1028#200#102#40000".to_owned(),
    };

    assert!(
        scoped_rule_ops(
            &managers,
            &TargetPool::from_fight(&fight),
            &subscriber,
            &hit_event(-2),
        )
        .unwrap()
        .is_empty()
    );

    let ops = scoped_rule_ops(
        &managers,
        &TargetPool::from_fight(&fight),
        &subscriber,
        &hit_event(-1),
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            BuffActRuleOp {
                op: RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
                    source_uid: 10,
                    target_uid: -1,
                    amount: 99_999,
                    hurt: Some(HurtInfoData {
                        from_uid: 10,
                        display_amount: Some(99_999),
                        ..
                    }),
                    ..
                }))),
                scope: BuffActFrameScope::SubscriberFrame,
                source: BuffActFrameSource::Applier,
                group_with_siblings: true,
                ..
            },
            BuffActRuleOp {
                op: RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult {
                    target_uid: -1,
                    effect_type,
                    effect_num: 99_999,
                    ..
                }),
                scope: BuffActFrameScope::CausingFrame,
                group_with_siblings: true,
                ..
            }
        ] if *effect_type == EffectType::Realdamagekill as i32
    ));
}

#[test]
fn kill_requires_both_the_hp_ratio_and_source_attribute_thresholds() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(10),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(300),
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
    let subscriber = BuffActSubscriber {
        owner_uid: -1,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30,
        team_type: 2,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(EVENT, DefinitionKey::new(1028, "RealDamageKill")),
        act_type: "RealDamageKill".to_owned(),
        effect_time: 211,
        effect_condition: 0,
        args: vec![200, AttrId::Attack as i32, 40_000],
        raw: "1028#200#102#40000".to_owned(),
    };

    let managers = BattleManagers::seeded(&fight);
    assert!(
        scoped_rule_ops(
            &managers,
            &TargetPool::from_fight(&fight),
            &subscriber,
            &hit_event(-1),
        )
        .unwrap()
        .is_empty()
    );

    let mut source_limited = fight;
    source_limited.attacker.as_mut().unwrap().entitys[0]
        .attr
        .as_mut()
        .unwrap()
        .attack = Some(1);
    source_limited.defender.as_mut().unwrap().entitys[0].current_hp = Some(150);
    let managers = BattleManagers::seeded(&source_limited);
    assert!(
        scoped_rule_ops(
            &managers,
            &TargetPool::from_fight(&source_limited),
            &subscriber,
            &hit_event(-1),
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn kill_amount_scales_above_display_constant_to_remain_lethal() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(5_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(120_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let subscriber = BuffActSubscriber {
        owner_uid: -1,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30,
        team_type: 2,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(EVENT, DefinitionKey::new(1028, "RealDamageKill")),
        act_type: "RealDamageKill".to_owned(),
        effect_time: 211,
        effect_condition: 0,
        args: vec![200, AttrId::Attack as i32, 40_000],
        raw: "1028#200#102#40000".to_owned(),
    };

    let managers = BattleManagers::seeded(&fight);
    let ops = scoped_rule_ops(
        &managers,
        &TargetPool::from_fight(&fight),
        &subscriber,
        &hit_event(-1),
    )
    .unwrap();
    assert!(matches!(
        ops.as_slice(),
        [
            BuffActRuleOp {
                op: RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
                    amount: 120_000,
                    hurt: Some(HurtInfoData {
                        display_amount: Some(120_000),
                        ..
                    }),
                    ..
                }))),
                ..
            },
            ..
        ]
    ));
}
