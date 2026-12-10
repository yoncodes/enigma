use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    event::kind::EventKind,
    manager::BattleManagers,
    runtime::determinism::RoundDeterminism,
    skill::{
        action::ActionEvent, effect::SkillEffectCatalog, subscriber::active_buffs_for_owners,
        target::TargetPool,
    },
};

#[test]
fn only_the_acting_halo_rolls_for_its_adverse_status_applications() {
    crate::test_support::init_config();
    let ally = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        buffs: vec![BuffInfo {
            uid: Some(20 + uid),
            buff_id: Some(30980142),
            from_uid: Some(10),
            ..Default::default()
        }],
        ..Default::default()
    };
    let enemy = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![ally(10), ally(11)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-1), enemy(-2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
    let event = BattleEvent::AllyAction(ActionEvent {
        source_uid: 11,
        status_applications: Some(std::sync::Arc::new(vec![
            Application {
                source_uid: 10,
                target_uid: -1,
                status: BuffStatus::StatsDown,
            },
            Application {
                source_uid: 11,
                target_uid: -1,
                status: BuffStatus::NegativeStatus,
            },
            Application {
                source_uid: 11,
                target_uid: -2,
                status: BuffStatus::Control,
            },
        ])),
        ..Default::default()
    });
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_permille_rolls([0, 999]);
    let subscribers = active_buffs_for_owners(&managers, EventKind::AllyAction, &[10, 11]);
    let grants: Vec<_> = subscribers
        .iter()
        .filter(|subscriber| {
            buff_act::subscriber_is_kind(
                subscriber,
                buff_act::registry::BuffActKind::ProbabilityStatusGrant,
            )
        })
        .flat_map(|subscriber| {
            rule_ops(&mut RuntimeContext {
                managers: &managers,
                pool: &pool,
                catalog: &catalog,
                determinism: &mut determinism,
                subscriber,
                event: Some(&event),
                paid_assist_grants: &[],
            })
            .unwrap()
        })
        .collect();
    let [grant] = grants.as_slice() else {
        panic!("expected one grant from the acting halo, got {grants:?}");
    };
    assert!(matches!(
        &grant.op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            source_uid: 11,
            target_uid: -1,
            buff_id: 30980145,
            ..
        })))
    ));
}
