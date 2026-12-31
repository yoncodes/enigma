use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    manager::BattleManagers,
    runtime::determinism::RoundDeterminism,
    skill::{
        behavior::classify::BehaviorSpec,
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn configured_card_limit_commits_the_absolute_resulting_limit() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: (1..=4)
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(40007, "AddActAndCardLimit"),
        vec![0, 2],
        Vec::new(),
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = Default::default();
    let mut target = TargetContext::default();

    assert!(matches!(
        Handler::emit_ops(
            BehaviorOpContext {
                source_uid: -1,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 370001001,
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
        .as_deref(),
        Some([RuleOp::Command(BattleCommand::Card(
            CardCommand::ChangeHandLimit(CardHandLimitChange {
                target_uid: -1,
                delta: 2,
                resulting_limit: 10,
                ..
            })
        ))])
    ));
}

#[test]
fn configured_action_points_emits_addact_marker_alone_or_before_hand_limit() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: (1..=4)
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = Default::default();
    let mut target = TargetContext::default();

    let ap_only = ParsedBehavior::from_spec(
        BehaviorSpec::new(40007, "AddActAndCardLimit"),
        vec![1, 0],
        Vec::new(),
    );
    assert_eq!(
        Handler::emit_ops(
            BehaviorOpContext {
                source_uid: -99999,
                source_team: 1,
                target_uid: -99999,
                active_skill_id: 5230121,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &ap_only,
        ),
        Some(vec![RuleOp::EffectMarker(EffectMarker::new(
            -99999,
            EffectType::Addact as i32,
            1,
            40007,
        ))])
    );

    let both = ParsedBehavior::from_spec(
        BehaviorSpec::new(40007, "AddActAndCardLimit"),
        vec![1, 2],
        Vec::new(),
    );
    assert!(matches!(
        Handler::emit_ops(
            BehaviorOpContext {
                source_uid: -99999,
                source_team: 1,
                target_uid: -99999,
                active_skill_id: 2170078,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &both,
        )
        .as_deref(),
        Some([
            RuleOp::EffectMarker(EffectMarker {
                target_uid: -99999,
                effect_type: 15,
                effect_num: 1,
                config_effect: 40007,
                ..
            }),
            RuleOp::Command(BattleCommand::Card(CardCommand::ChangeHandLimit(
                CardHandLimitChange {
                    target_uid: -99999,
                    delta: 2,
                    resulting_limit: 10,
                    ..
                }
            ))),
        ])
    ));
}
