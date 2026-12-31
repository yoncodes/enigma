use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    event::{kind::EventKind, subscription::SubscriptionKey},
    skill::{
        action::{SkillActionEvent, SkillExecutionMode},
        buff_act::{BuffActFrameSource, BuffActRuleOp},
        rule::DefinitionKey,
    },
};

fn fixture() -> (BattleManagers, BuffActSubscriber, BattleEvent) {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(1_000),
                    ..Default::default()
                },
            ],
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
    let feature = BuffActSubscriber {
        owner_uid: 11,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30,
        team_type: 1,
        owner_alive: true,
        amount: 0,
        key: SubscriptionKey::new(
            EventKind::SkillAction,
            DefinitionKey::new(1051, "CrystalAddBuff"),
        ),
        act_type: "CrystalAddBuff".to_owned(),
        effect_time: 208,
        effect_condition: 0,
        args: vec![31340001, 1, 2, 1, 2],
        raw: "1051#31340001#1#2#1#2".to_owned(),
    };
    let event = BattleEvent::SkillAction(action());
    (managers, feature, event)
}

fn action() -> SkillActionEvent {
    SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 11,
        card_index: 0,
        skill_id: 100,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: SkillPhase::AfterDamage,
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
        extra_skill_kind: 1,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    }
}

#[test]
fn crystal_link_waits_for_selection() {
    let (managers, feature, event) = fixture();

    assert_eq!(rule_ops(&managers, &feature, &event), Some(Vec::new()));
}

#[test]
fn crystal_link_uses_configured_layer_and_acting_source() {
    let (mut managers, feature, event) = fixture();
    assert!(managers.emanation.select(10, 101));

    assert!(matches!(
        rule_ops(&managers, &feature, &event).as_deref(),
        Some([RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            BuffGrant {
                source_uid: 11,
                target_uid: -1,
                buff_id: 31340001,
                amount: Some(1),
                occurrences: 1,
                child_uid_reservations: 0,
                ..
            }
        )))])
    ));
}

#[test]
fn selected_crystals_apply_the_configured_layer_to_attacks() {
    let (mut managers, feature, _) = fixture();
    assert!(managers.emanation.select(10, 111));
    let event = |mode, card_index, rank, extra_skill_kind| {
        BattleEvent::SkillAction(SkillActionEvent {
            mode,
            card_index,
            rank,
            extra_skill_kind,
            ..action()
        })
    };
    let granted_layers = |event| {
        rule_ops(&managers, &feature, &event)
            .unwrap()
            .into_iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) => grant.amount,
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    // Normal played card (Active, card_index > 0): Purple (+2)
    assert_eq!(
        granted_layers(event(SkillExecutionMode::Active, 1, 1, 0)),
        vec![2]
    );
    // DirectBig ultimate (card_index = 0): Purple (+2)
    assert_eq!(
        granted_layers(event(SkillExecutionMode::DirectBig, 0, 1, 0)),
        vec![2]
    );
    // Auto-triggered ExtraAction promoted to Active (card_index = 0): Blue (+1) only
    assert_eq!(
        granted_layers(event(SkillExecutionMode::Active, 0, 1, 1)),
        vec![1]
    );
    // Nested ExtraAction (card_index = 0): Blue (+1) only
    assert_eq!(
        granted_layers(event(SkillExecutionMode::Nested, 0, 1, 1)),
        vec![1]
    );
    // Played rank-2 card: Purple (+2) + Green (+1) = [3]
    assert_eq!(
        granted_layers(event(SkillExecutionMode::Active, 1, 2, 0)),
        vec![3]
    );
    // Nested rank-3 ExtraAction: Blue (+1) then Green (+2)
    assert_eq!(
        granted_layers(event(SkillExecutionMode::Nested, 0, 3, 1)),
        vec![1, 2]
    );
    // Actively cast Riposte card (Active, card_index > 0, isExtra = 3): Blue (+1) then Purple (+2)
    assert_eq!(
        granted_layers(event(SkillExecutionMode::Active, 1, 1, 3)),
        vec![1, 2]
    );
    // Passive/triggered Riposte promoted to Active (Active, card_index = 0, isExtra = 3): Blue (+1) only
    assert_eq!(
        granted_layers(event(SkillExecutionMode::Active, 0, 1, 3)),
        vec![1]
    );
}

#[test]
fn one_action_emits_one_grant_per_target() {
    let (mut managers, feature, mut event) = fixture();
    assert!(managers.emanation.select(10, 101));
    let BattleEvent::SkillAction(action) = &mut event else {
        unreachable!()
    };
    action.target_uids = vec![-1, -2, -3];

    let outputs = rule_ops(&managers, &feature, &event).unwrap();
    let origin = crate::engine::skill::buff_act::command_origin(&feature).unwrap();
    let targets = [-1, -2, -3];
    assert_eq!(outputs.len(), targets.len());
    for (target_uid, output) in targets.into_iter().zip(outputs) {
        let RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) = output else {
            panic!("expected crystal grant for target {target_uid}")
        };
        assert_eq!(grant.origin, origin);
        assert_eq!(grant.source_uid, 11);
        assert_eq!(grant.target_uid, target_uid);
        assert_eq!(grant.buff_id, 31340001);
        assert_eq!(grant.amount, Some(1));
        assert_eq!(grant.occurrences, 1);
        assert_eq!(grant.child_uid_reservations, 0);
    }
}

#[test]
fn crystal_link_ignores_attacks_without_a_selected_matching_crystal() {
    let (mut managers, feature, mut event) = fixture();
    assert!(managers.emanation.select(10, 101));
    let BattleEvent::SkillAction(action) = &mut event else {
        unreachable!()
    };
    action.source_uid = 10;
    action.extra_skill_kind = 0;

    assert_eq!(rule_ops(&managers, &feature, &event), Some(Vec::new()));
}

#[test]
fn green_crystal_applies_to_an_allies_rank_two_attack() {
    let (mut managers, feature, mut event) = fixture();
    assert!(managers.emanation.select(10, 101));
    let BattleEvent::SkillAction(action) = &mut event else {
        unreachable!()
    };
    action.source_uid = 10;
    action.rank = 2;
    action.extra_skill_kind = 0;

    assert!(matches!(
        rule_ops(&managers, &feature, &event).as_deref(),
        Some([RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            BuffGrant {
                amount: Some(1),
                ..
            }
        )))])
    ));
}

#[test]
fn device_attacks_are_not_purple_active_incantations() {
    let (mut managers, feature, mut event) = fixture();
    assert!(managers.emanation.select(10, 10));
    let BattleEvent::SkillAction(action) = &mut event else {
        unreachable!()
    };
    action.mode = SkillExecutionMode::Device;

    assert_eq!(rule_ops(&managers, &feature, &event), Some(Vec::new()));
}

#[test]
fn nested_non_extra_attacks_are_not_active_attacks() {
    let (mut managers, feature, mut event) = fixture();
    assert!(managers.emanation.select(10, 10));
    let BattleEvent::SkillAction(action) = &mut event else {
        unreachable!()
    };
    action.mode = SkillExecutionMode::Nested;

    assert_eq!(rule_ops(&managers, &feature, &event), Some(Vec::new()));
}

#[test]
fn crystal_link_frames_are_owned_by_the_force_field_applier() {
    let (mut managers, feature, event) = fixture();
    assert!(managers.emanation.select(10, 101));

    assert!(matches!(
        scoped_rule_ops(&managers, &feature, &event).as_deref(),
        Some([BuffActRuleOp {
            source: BuffActFrameSource::Applier,
            ..
        }])
    ));
}

#[test]
fn defeated_carrier_does_not_trigger_crystal_link() {
    let (mut managers, mut feature, event) = fixture();
    assert!(managers.emanation.select(10, 101));
    assert_eq!(rule_ops(&managers, &feature, &event).unwrap().len(), 1);

    feature.owner_alive = false;
    assert_eq!(rule_ops(&managers, &feature, &event), Some(Vec::new()));
}
