use crate::engine::{
    event::{kind::EventKind, payload::HitEvent, subscription::SubscriptionKey},
    skill::{
        buff_act::registry,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
    },
};

use super::*;

fn subscriber_for(
    opcode: i32,
    buff_id: i32,
    effect_time: i32,
    args: Vec<i32>,
) -> BuffActSubscriber {
    BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::BeAttacked,
            DefinitionKey::new(opcode, "ExPointFix"),
        ),
        act_type: "ExPointFix".to_owned(),
        effect_time,
        effect_condition: 0,
        args,
        raw: String::new(),
    }
}

fn subscriber(opcode: i32, args: Vec<i32>) -> BuffActSubscriber {
    subscriber_for(opcode, 500503, 211, args)
}

fn hit() -> BattleEvent {
    BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "Damage"),
        },
        source_uid: -1,
        target_uid: 10,
        skill_id: 1,
        amount: 100,
        resolved_damage: 100,
        shield_absorbed: 0,
        is_crit: false,
        career_restraint: false,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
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
fn attacked_counter_changes_the_configured_participant_moxie() {
    assert!(supports_on_attacked_gain(&[0, 1]));
    assert!(supports_on_attacked_gain(&[1, 1]));
    assert!(!supports_on_attacked_gain(&[1, -1]));
    assert!(!supports_on_attacked_gain(&[0, 0]));
    assert!(!supports_on_attacked_gain(&[2, 1]));
    assert!(supports_holder(&[0, 1]));
    assert!(supports_attacker(&[1, -2]));
    assert!(!supports_holder(&[1, 1]));
    assert!(!supports_attacker(&[0, -1]));

    let gain_holder = rule_ops(&subscriber(304, vec![0, 1]), &hit()).unwrap();
    let gain_attacker = rule_ops(&subscriber(304, vec![1, 1]), &hit()).unwrap();
    let holder = rule_ops(&subscriber(306, vec![0, 1]), &hit()).unwrap();
    let attacker = rule_ops(&subscriber(307, vec![1, -2]), &hit()).unwrap();

    assert!(matches!(
        gain_holder.as_slice(),
        [RuleOp::Command(BattleCommand::ExPoint(
            ExPointCommand::Change(ExPointChange {
                source_uid: 10,
                target_uid: 10,
                delta: 1,
                ..
            })
        ))]
    ));
    assert!(matches!(
        gain_attacker.as_slice(),
        [RuleOp::Command(BattleCommand::ExPoint(
            ExPointCommand::Change(ExPointChange {
                source_uid: 10,
                target_uid: -1,
                delta: 1,
                ..
            })
        ))]
    ));

    assert!(matches!(
        holder.as_slice(),
        [RuleOp::Command(BattleCommand::ExPoint(
            ExPointCommand::Change(ExPointChange {
                source_uid: 10,
                target_uid: 10,
                delta: 1,
                ..
            })
        ))]
    ));
    assert!(matches!(
        attacker.as_slice(),
        [RuleOp::Command(BattleCommand::ExPoint(
            ExPointCommand::Reduce(ExPointChange {
                source_uid: 10,
                target_uid: -1,
                delta: -2,
                ..
            })
        ))]
    ));
}

#[test]
fn buff_act_304_consumes_effect_count_for_noise_and_preserves_uncounted_moxie_absorption() {
    assert!(registry::subscribes_to_event(
        304,
        "ExPointFix",
        207,
        EventKind::BeAttacked
    ));

    let managers = BattleManagers::seeded(&sonettobuf::Fight::default());
    let noise = on_attacked_gain_rule_ops(
        &managers,
        &subscriber_for(304, 123100121, 207, vec![1, 1]),
        &hit(),
    )
    .unwrap();
    assert!(matches!(
        noise.as_slice(),
        [
            RuleOp::Command(BattleCommand::ExPoint(ExPointCommand::Change(
                ExPointChange {
                    source_uid: 10,
                    target_uid: -1,
                    delta: 1,
                    ..
                }
            ))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeAttackCharge(
                BuffConsume {
                    target_uid: 10,
                    selector: BuffSelector::Uid(20),
                    amount: 1,
                    depleted: DepletedBuff::Remove,
                    ..
                }
            )))
        ]
    ));

    let moxie_absorption = on_attacked_gain_rule_ops(
        &managers,
        &subscriber_for(304, 25831, 207, vec![0, 1]),
        &hit(),
    )
    .unwrap();
    assert!(matches!(
        moxie_absorption.as_slice(),
        [RuleOp::Command(BattleCommand::ExPoint(
            ExPointCommand::Change(ExPointChange {
                source_uid: 10,
                target_uid: 10,
                delta: 1,
                ..
            })
        ))]
    ));
}
