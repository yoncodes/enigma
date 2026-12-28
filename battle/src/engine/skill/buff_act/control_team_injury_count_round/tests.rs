use super::*;
use crate::engine::{
    event::{kind::EventKind, subscription::SubscriptionKey},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};
use sonettobuf::{Fight, FightEntityInfo, FightTeam};

#[test]
fn each_committed_ally_hp_loss_records_one_team_injury() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(20),
                    buff_id: Some(308801311),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 308801311,
        team_type: 1,
        owner_alive: true,
        amount: 0,
        key: SubscriptionKey::new(
            EventKind::HpLost,
            DefinitionKey::new(760, "ControlTeamInjuryCountRound"),
        ),
        act_type: "ControlTeamInjuryCountRound".into(),
        effect_time: 0,
        effect_condition: 0,
        args: Vec::new(),
        raw: "760".into(),
    };
    let event = BattleEvent::HpLost {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(1, "TestHpLoss"),
        },
        source_uid: 10,
        skill_id: 1,
        target_uid: 10,
        amount: 100,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::None,
        buff_uid: None,
    };

    assert!(matches!(
        rule_ops(&managers, &pool, &subscriber, &event)
            .unwrap()
            .as_slice(),
        [RuleOp::Command(BattleCommand::Injury(InjuryCommand::RecordAction(
            InjuryRecord { injured_targets, counter_owner_uid: 10, .. }
        )))] if injured_targets == &[10]
    ));

    let behavior_event = BattleEvent::HpLost {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(30006, "LostLife"),
        },
        source_uid: 10,
        skill_id: 308801311,
        target_uid: 10,
        amount: 200,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        buff_uid: None,
    };
    assert!(matches!(
        rule_ops(&managers, &pool, &subscriber, &behavior_event)
            .unwrap()
            .as_slice(),
        [RuleOp::Command(BattleCommand::Injury(InjuryCommand::RecordAction(
            InjuryRecord { injured_targets, counter_owner_uid: 10, .. }
        )))] if injured_targets == &[10]
    ));
}

#[test]
fn non_action_hp_loss_without_skill_id_does_not_record_team_injury() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(20),
                    buff_id: Some(308801311),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 308801311,
        team_type: 1,
        owner_alive: true,
        amount: 0,
        key: SubscriptionKey::new(
            EventKind::HpLost,
            DefinitionKey::new(760, "ControlTeamInjuryCountRound"),
        ),
        act_type: "ControlTeamInjuryCountRound".into(),
        effect_time: 0,
        effect_condition: 0,
        args: Vec::new(),
        raw: "760".into(),
    };

    // Action-scoped BuffAct HP loss (e.g., Fresh Blood 757) carries skill_id != 0 and counts.
    let action_buff_loss = BattleEvent::HpLost {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(757, "UseSkillLoseHpNotFixed"),
        },
        source_uid: 10,
        skill_id: 30880111,
        target_uid: 10,
        amount: 478,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Buff,
        buff_uid: Some(21),
    };
    assert!(matches!(
        rule_ops(&managers, &pool, &subscriber, &action_buff_loss)
            .unwrap()
            .as_slice(),
        [RuleOp::Command(BattleCommand::Injury(InjuryCommand::RecordAction(
            InjuryRecord { injured_targets, counter_owner_uid: 10, .. }
        )))] if injured_targets == &[10]
    ));

    // Round-start BuffAct HP loss (e.g., Shadow Friend 1042 Raspberry) has skill_id == 0 and does not count.
    let round_start_loss = BattleEvent::HpLost {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(1042, "Raspberry"),
        },
        source_uid: 10,
        skill_id: 0,
        target_uid: 10,
        amount: 478,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Buff,
        buff_uid: Some(21),
    };
    assert!(
        rule_ops(&managers, &pool, &subscriber, &round_start_loss)
            .unwrap()
            .is_empty()
    );

    // Action-triggered Rebound (303) carries wire skill_id == 0 for Buff damage and counts.
    let rebound_loss = BattleEvent::HpLost {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(303, "Rebound"),
        },
        source_uid: -1,
        skill_id: 0,
        target_uid: 10,
        amount: 720,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Buff,
        buff_uid: Some(22),
    };
    assert!(matches!(
        rule_ops(&managers, &pool, &subscriber, &rebound_loss)
            .unwrap()
            .as_slice(),
        [RuleOp::Command(BattleCommand::Injury(InjuryCommand::RecordAction(
            InjuryRecord { injured_targets, counter_owner_uid: 10, .. }
        )))] if injured_targets == &[10]
    ));

    // Enemy attack skill damage on an ally does not count as an ally-action HP loss.
    let enemy_skill_loss = BattleEvent::HpLost {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(116385665, "SkillDamage"),
        },
        source_uid: -1,
        skill_id: 116385665,
        target_uid: 10,
        amount: 2_805,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        buff_uid: None,
    };
    assert!(
        rule_ops(&managers, &pool, &subscriber, &enemy_skill_loss)
            .unwrap()
            .is_empty()
    );
}
