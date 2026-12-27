use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    event::{kind::EventKind, subscription::SubscriptionKey},
    skill::rule::DefinitionKey,
};

#[test]
fn carrier_is_consumed_after_the_hit_batch_at_hit_passives() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(63),
                    buff_id: Some(4_150_002),
                    from_uid: Some(20),
                    count: Some(1),
                    layer: Some(6),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 20,
        buff_uid: 63,
        buff_id: 4_150_002,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::SkillCast,
            DefinitionKey::new(748, "UseDamageSkillAddToTarget"),
        ),
        act_type: "UseDamageSkillAddToTarget".to_owned(),
        effect_time: 201,
        effect_condition: 0,
        args: vec![0, 4_150_001],
        raw: "748#0#4150001".to_owned(),
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_damage_rate(100, 1_000);
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 100,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: SkillPhase::HitPassives,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 0,
        effect_tag: 1,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 100,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: crate::engine::skill::action::SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });

    let ops = rule_ops(&managers, &catalog, &subscriber, &event).unwrap();

    assert!(matches!(
        ops.as_slice(),
        [super::super::BuffActRuleOp {
            op: RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeCount(
                BuffConsume {
                    target_uid: 10,
                    selector: BuffSelector::Uid(63),
                    amount: 1,
                    ..
                }
            ))),
            ..
        }]
    ));
    assert!(
        rule_ops(
            &managers,
            &catalog,
            &subscriber,
            &BattleEvent::AllyAction(Default::default())
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn non_burn_counted_carrier_emits_subscriber_none_marker_before_grant() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(70),
                    buff_id: Some(105_300_116),
                    from_uid: Some(-8),
                    count: Some(1),
                    layer: Some(5),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-8),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: -8,
        buff_uid: 70,
        buff_id: 105_300_116,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::SkillEffectStarted,
            DefinitionKey::new(748, "UseDamageSkillAddToTarget"),
        ),
        act_type: "UseDamageSkillAddToTarget".to_owned(),
        effect_time: 201,
        effect_condition: 0,
        args: vec![0, 105_300_115],
        raw: "748#0#105300115".to_owned(),
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_damage_rate(100, 1_000);
    let event =
        BattleEvent::SkillEffectStarted(crate::engine::event::payload::SkillEffectStartedEvent {
            action: Box::new(crate::engine::skill::action::SkillActionEvent {
                attack_afflatus: Default::default(),
                trigger: Default::default(),
                source_uid: 10,
                card_index: 0,
                skill_id: 100,
                target_uid: -8,
                target_uids: vec![-8],
                attacked_target_uids: vec![-8],
                phase: SkillPhase::Immediate,
                skill_slot: 1,
                is_attack: true,
                rank: 1,
                skill_type: 0,
                effect_tag: 1,
                assassinate: false,
                ignore_riposte: false,
                damage_amount: 0,
                kill_count: 0,
                crit_count: 0,
                guard_break_count: 0,
                additional_moxie: 0,
                extra_skill_kind: 0,
                mode: crate::engine::skill::action::SkillExecutionMode::Active,
                teammate_injury_count: 0,
                teammate_injury_count_not_reset: 0,
                team_injury_count_round: 0,
                card_enchants: Vec::new(),
                buff_additions: Default::default(),
            }),
            hand_settlement: Default::default(),
        });

    let ops = rule_ops(&managers, &catalog, &subscriber, &event).unwrap();

    assert_eq!(ops.len(), 2);
    let expected_marker = super::super::BuffActRuleOp::subscriber_from_applier(
        RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult::new(
            10,
            sonettobuf::effect_type_enum::EffectType::None as i32,
            105_300_116,
            748,
        )),
    );
    assert_eq!(ops[0].scope, expected_marker.scope);
    assert_eq!(ops[0].source, expected_marker.source);
    assert_eq!(ops[0].op, expected_marker.op);
    assert_eq!(ops[1].scope, expected_marker.scope);
    assert_eq!(ops[1].source, expected_marker.source);
    assert!(matches!(
        ops[1].op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            source_uid: 10,
            target_uid: -8,
            buff_id: 105_300_115,
            occurrences: 5,
            ..
        })))
    ));
}

#[test]
fn burn_counted_carrier_emits_causing_grant_and_trigger() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(63),
                    buff_id: Some(4_150_002),
                    from_uid: Some(20),
                    count: Some(1),
                    layer: Some(6),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 20,
        buff_uid: 63,
        buff_id: 4_150_002,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::SkillEffectStarted,
            DefinitionKey::new(748, "UseDamageSkillAddToTarget"),
        ),
        act_type: "UseDamageSkillAddToTarget".to_owned(),
        effect_time: 201,
        effect_condition: 0,
        args: vec![0, 4_150_001],
        raw: "748#0#4150001".to_owned(),
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_damage_rate(100, 1_000);
    let event =
        BattleEvent::SkillEffectStarted(crate::engine::event::payload::SkillEffectStartedEvent {
            action: Box::new(crate::engine::skill::action::SkillActionEvent {
                attack_afflatus: Default::default(),
                trigger: Default::default(),
                source_uid: 10,
                card_index: 0,
                skill_id: 100,
                target_uid: -1,
                target_uids: vec![-1],
                attacked_target_uids: vec![-1],
                phase: SkillPhase::Immediate,
                skill_slot: 1,
                is_attack: true,
                rank: 1,
                skill_type: 0,
                effect_tag: 1,
                assassinate: false,
                ignore_riposte: false,
                damage_amount: 0,
                kill_count: 0,
                crit_count: 0,
                guard_break_count: 0,
                additional_moxie: 0,
                extra_skill_kind: 0,
                mode: crate::engine::skill::action::SkillExecutionMode::Active,
                teammate_injury_count: 0,
                teammate_injury_count_not_reset: 0,
                team_injury_count_round: 0,
                card_enchants: Vec::new(),
                buff_additions: Default::default(),
            }),
            hand_settlement: Default::default(),
        });

    let ops = rule_ops(&managers, &catalog, &subscriber, &event).unwrap();

    assert_eq!(ops.len(), 2);
    let expected_trigger = super::super::BuffActRuleOp::causing(RuleOp::BuffActTrigger(
        crate::engine::manager::buff::BuffActTriggerResult {
            target_uid: 10,
            buff_id: 4_150_002,
            buff_act_id: 748,
        },
    ));
    assert_eq!(ops[0].scope, expected_trigger.scope);
    assert_eq!(ops[0].source, expected_trigger.source);
    assert!(matches!(
        ops[0].op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            source_uid: 10,
            target_uid: -1,
            buff_id: 4_150_001,
            occurrences: 6,
            ..
        })))
    ));
    assert_eq!(ops[1].scope, expected_trigger.scope);
    assert_eq!(ops[1].source, expected_trigger.source);
    assert_eq!(ops[1].op, expected_trigger.op);
}
