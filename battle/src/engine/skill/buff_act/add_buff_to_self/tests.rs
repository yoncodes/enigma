use std::sync::Arc;

use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    event::kind::EventKind,
    manager::BattleManagers,
    runtime::determinism::RoundDeterminism,
    skill::{
        action::{ActionEvent, SkillExecutionMode},
        buff_act::{
            probability_status_grant::Application,
            registry::{BuffActKind, RuntimeContext, find},
        },
        effect::SkillEffectCatalog,
        subscriber::active_buffs_for_owners,
        target::TargetPool,
    },
};

fn seeded_fight() -> Fight {
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    buffs: vec![BuffInfo {
                        uid: Some(1001),
                        buff_id: Some(434315),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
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
    }
}

#[test]
fn add_buff_to_self_904_validates_exact_key_and_arguments() {
    let definition = find(904, "AddBuffToSelf").expect("904 AddBuffToSelf registered");
    assert_eq!(definition.kind, BuffActKind::AddBuffToSelf);
    assert!(super::supports(&[1, 1, 434325, 6]));
    assert!(!super::supports(&[2, 1, 434325, 6]));
    assert!(!super::supports(&[1, 1, 434325, 1]));
    assert!(!super::supports(&[1, 1, 0, 6]));
    assert!(find(904, "ProbabilityAddBuff").is_none());
}

#[test]
fn add_buff_to_self_904_grants_one_stack_per_matching_enemy_neg_status_on_active_cast() {
    crate::test_support::init_config();
    let fight = seeded_fight();
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();
    let subscribers = active_buffs_for_owners(&managers, EventKind::AllyAction, &[10]);
    let sub = subscribers
        .iter()
        .find(|subscriber| buff_act::subscriber_is_kind(subscriber, BuffActKind::AddBuffToSelf))
        .expect("434315 subscribes to AllyAction with AddBuffToSelf");

    let event = BattleEvent::AllyAction(ActionEvent {
        source_uid: 10,
        mode: SkillExecutionMode::Active,
        status_applications: Some(Arc::new(vec![
            Application {
                source_uid: 10,
                target_uid: -1,
                status: BuffStatus::NegativeStatus,
            },
            Application {
                source_uid: 10,
                target_uid: -1,
                status: BuffStatus::NegativeStatus,
            },
            Application {
                source_uid: 10,
                target_uid: -1,
                status: BuffStatus::StatsDown,
            },
            Application {
                source_uid: 10,
                target_uid: 11,
                status: BuffStatus::NegativeStatus,
            },
        ])),
        ..Default::default()
    });
    let mut context = RuntimeContext {
        managers: &managers,
        pool: &pool,
        catalog: &catalog,
        determinism: &mut determinism,
        subscriber: sub,
        event: Some(&event),
        paid_assist_grants: &[],
    };

    let ops = super::rule_ops(&mut context).expect("valid 904 rule ops");
    assert_eq!(ops.len(), 1);
    assert!(matches!(
        &ops[0].op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            source_uid: 10,
            target_uid: 10,
            buff_id: 434325,
            occurrences: 2,
            ..
        })))
    ));
}

#[test]
fn add_buff_to_self_904_ignores_non_active_and_ally_casts() {
    crate::test_support::init_config();
    let fight = seeded_fight();
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();
    let subscribers = active_buffs_for_owners(&managers, EventKind::AllyAction, &[10]);
    let sub = subscribers
        .iter()
        .find(|subscriber| buff_act::subscriber_is_kind(subscriber, BuffActKind::AddBuffToSelf))
        .expect("434315 subscribes to AllyAction with AddBuffToSelf");
    let apps = Some(Arc::new(vec![Application {
        source_uid: 10,
        target_uid: -1,
        status: BuffStatus::NegativeStatus,
    }]));

    for (source_uid, mode) in [
        (10, SkillExecutionMode::Direct),
        (10, SkillExecutionMode::NestedExtra),
        (11, SkillExecutionMode::Active),
    ] {
        let event = BattleEvent::AllyAction(ActionEvent {
            source_uid,
            mode,
            status_applications: apps.clone(),
            ..Default::default()
        });
        let mut context = RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: sub,
            event: Some(&event),
            paid_assist_grants: &[],
        };
        let ops = super::rule_ops(&mut context).expect("valid 904 rule ops");
        assert!(
            ops.is_empty(),
            "expected no grant for ({source_uid}, {mode:?})"
        );
    }
}
