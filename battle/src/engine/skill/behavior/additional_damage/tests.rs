use super::*;
use crate::engine::{
    manager::BattleManagers,
    runtime::determinism::RoundDeterminism,
    skill::{
        action::SkillModifiers,
        behavior::{self, classify::BehaviorSpec},
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn configured_additional_damage_is_cast_local_and_grants_its_data_buff() {
    crate::test_support::init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60206, "CreateAdditionalDamageAddBuff"),
        vec![1, 1000, 2, 31200111],
        Vec::new(),
    );

    let ops = behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31200114,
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

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            BuffGrant {
                source_uid: 10,
                target_uid: 10,
                buff_id: 31200111,
                ..
            }
        )))]
    ));
    assert_eq!(
        modifiers.additional_damage,
        vec![AdditionalDamageModifier {
            origin: super::super::command_origin(&behavior).unwrap(),
            buff_id: 31200111,
            bound_buff: true,
        }]
    );
}

#[test]
fn stacked_additional_damage_buff_does_not_bind_cast_local_replacement() {
    crate::test_support::init_config();
    let managers = BattleManagers::seeded(&sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(1),
                    buff_id: Some(308801711),
                    from_uid: Some(10),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60206, "CreateAdditionalDamageAddBuff"),
        vec![1, 1000, 2, 308801711],
        Vec::new(),
    );

    behavior::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 308801711,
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

    assert_eq!(
        modifiers.additional_damage,
        vec![AdditionalDamageModifier {
            origin: super::super::command_origin(&behavior).unwrap(),
            buff_id: 308801711,
            bound_buff: false,
        }]
    );
}
