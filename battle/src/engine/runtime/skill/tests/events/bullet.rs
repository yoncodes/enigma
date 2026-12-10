use crate::engine::{
    event::payload::BuffFeatureTriggeredEvent,
    runtime::{
        determinism::{BulletCharge, BulletConditionRoll, ConditionRandomChoice},
        drain,
    },
};

use super::*;

#[test]
fn replay_bullet_charge_grants_moxie_once_for_the_exact_action() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![31260161],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(2),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut determinism = RoundDeterminism::default();
    let feature = BuffFeatureTriggeredEvent {
        action_skill_id: 31260111,
        owner_uid: 10,
        source_uid: 10,
        target_uid: -1,
        buff_uid: 20,
        buff_id: 31260151,
        act_id: 827,
    };
    let failing_roll = ConditionRandomChoice {
        skill_id: 31260161,
        source_uid: 10,
        opcode: 552210,
        roll: 999,
    };
    determinism.replace_bullet_condition_rolls([BulletConditionRoll {
        remaining_count: None,
        charge: BulletCharge {
            action_skill_id: feature.action_skill_id,
            owner_uid: feature.owner_uid,
            target_uid: feature.target_uid,
            buff_id: feature.buff_id,
            act_id: feature.act_id,
        },
        reaction: ConditionRandomChoice {
            roll: 0,
            ..failing_roll
        },
    }]);

    for (trigger, moxie) in [
        (
            BuffFeatureTriggeredEvent {
                target_uid: -2,
                ..feature
            },
            0,
        ),
        (
            BuffFeatureTriggeredEvent {
                action_skill_id: 31260171,
                ..feature
            },
            0,
        ),
        (
            BuffFeatureTriggeredEvent {
                source_uid: 11,
                ..feature
            },
            0,
        ),
        (
            BuffFeatureTriggeredEvent {
                owner_uid: 11,
                ..feature
            },
            0,
        ),
        (feature, 1),
        (feature, 1),
    ] {
        determinism.replace_condition_random_choices([failing_roll]);
        drain::run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            [RuleOp::Publish(BattleEvent::BuffFeatureTriggered(trigger))],
        )
        .unwrap();
        assert_eq!(managers.ex_point.get(10), moxie, "{trigger:?}");
    }
}

#[test]
fn replay_bullet_roll_uses_the_count_after_the_linked_attack_spends_it() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(200),
                    ..Default::default()
                }),
                passive_skill: vec![31260161],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31260151),
                    from_uid: Some(10),
                    count: Some(3),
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
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31260171, 31260161], [31260151]);
    let charge = BulletCharge {
        action_skill_id: 31260171,
        owner_uid: 10,
        target_uid: -1,
        buff_id: 31260151,
        act_id: 827,
    };
    let fallback = ConditionRandomChoice {
        skill_id: 31260161,
        source_uid: 10,
        opcode: 552210,
        roll: 999,
    };
    let mut determinism = RoundDeterminism::default();
    determinism.replace_bullet_condition_rolls([
        BulletConditionRoll {
            charge,
            remaining_count: Some(1),
            reaction: fallback,
        },
        BulletConditionRoll {
            charge,
            remaining_count: Some(2),
            reaction: ConditionRandomChoice {
                roll: 0,
                ..fallback
            },
        },
    ]);

    for remaining_count in [2, 1] {
        determinism.replace_condition_random_choices([fallback]);
        let mut attack: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 31260171,
        }
        .into();
        attack.target = SkillTarget::Explicit(-1);
        attack.mode = SkillExecutionMode::Active;
        drain::run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
            [RuleOp::Skill(attack)],
        )
        .unwrap();
        assert_eq!(
            managers.buff.snapshot(10, 20).and_then(|buff| buff.count),
            Some(remaining_count)
        );
        assert_eq!(managers.ex_point.get(10), 1);
    }
}
