use super::*;
use crate::engine::{
    event::{
        kind::EventKind,
        payload::{BuffChangeEvent, BuffExpiry},
    },
    manager::{BattleManagers, buff::CommandOrigin},
    skill::{
        rule::{DefinitionKey, RuleDomain},
        subscriber,
    },
};
use sonettobuf::{Fight, FightEntityInfo, FightTeam};

fn settled_change(target_uid: i64, buff_id: i32, before: i32, after: i32) -> BuffChangeEvent {
    BuffChangeEvent {
        source_uid: 20,
        target_uid,
        buff_uid: 1335,
        buff_id,
        before_amount: before,
        after_amount: after,
        added_totals: None,
        act_id: 0,
        act_value: 0,
        replaced_fixed_max_hp: None,
        replaced_buff_id: None,
        depleted_by: None,
        expiry: BuffExpiry::None,
    }
}

fn refracted_light_subscribers() -> (TargetPool, Vec<BuffActSubscriber>) {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: -1,
            buff_id: 304111314,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let subscribers = subscriber::for_active_buffs(&managers, EventKind::RoundEndPostSettlement);
    (pool, subscribers)
}

#[test]
fn converts_settled_radiance_layers_by_permille_rate_and_ignores_non_radiance() {
    crate::test_support::init_config();
    let (pool, subscribers) = refracted_light_subscribers();
    assert_eq!(subscribers.len(), 2);
    let event = BattleEvent::PostSettlement(vec![
        settled_change(-1, 31340001, 19, 9),
        settled_change(-1, 4150001, 15, 7),
        settled_change(-2, 31340001, 10, 5),
    ]);

    let burn_ops = rule_ops(&pool, &subscribers[0], &event).unwrap();
    assert!(matches!(
        burn_ops.as_slice(),
        [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))]
            if grant.source_uid == 10
                && grant.target_uid == -1
                && grant.buff_id == 4150001
                && grant.amount == Some(20)
    ));

    let marker_ops = rule_ops(&pool, &subscribers[1], &event).unwrap();
    assert!(matches!(
        marker_ops.as_slice(),
        [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))]
            if grant.source_uid == 10
                && grant.target_uid == -1
                && grant.buff_id == 304121314
                && grant.amount == Some(10)
    ));
}

#[test]
fn emits_nothing_when_no_radiance_layers_settled_for_owner() {
    crate::test_support::init_config();
    let (pool, subscribers) = refracted_light_subscribers();
    let event = BattleEvent::PostSettlement(vec![
        settled_change(-1, 4150001, 15, 7),
        settled_change(-2, 31340001, 10, 5),
    ]);

    assert!(rule_ops(&pool, &subscribers[0], &event).unwrap().is_empty());
    assert!(rule_ops(&pool, &subscribers[1], &event).unwrap().is_empty());
    assert!(!supports(&[4150001, 0]));
    assert!(!supports(&[0, 2000]));
}
