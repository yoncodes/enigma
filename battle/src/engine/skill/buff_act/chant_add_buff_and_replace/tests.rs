use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    event::bus::EventBus,
    runtime::executor::execute_test_rule_op,
    skill::{buff_act, subscriber},
};

fn seed_owner(buff_id: i32) -> (BattleManagers, BuffActSubscriber) {
    crate::test_support::init_config();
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
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, buff_id, 0);
    let subscriber = subscriber::for_active_buffs(&managers, EventKind::SmallRoundEnd)
        .into_iter()
        .find(|sub| buff_act::subscriber_is_kind(sub, BuffActKind::ChantAddBuffAndReplace))
        .unwrap();
    (managers, subscriber)
}

#[test]
fn grants_stacks_at_small_round_end_and_replaces_channel_at_round_start_threshold() {
    for (channel_buff, stack_buff, upgraded_buff) in [
        (31550001, 31550003, 31550002),
        (31554001, 31554003, 31554002),
    ] {
        let (mut managers, subscriber) = seed_owner(channel_buff);
        let mut bus = EventBus::default();

        for round in 1..=3 {
            let ops = rule_ops(
                &managers,
                &subscriber,
                &BattleEvent::Kind(EventKind::SmallRoundEnd),
            )
            .unwrap();
            assert_eq!(ops.len(), 1);
            for op in ops {
                execute_test_rule_op(&mut managers, &mut bus, op).unwrap();
            }
            assert_eq!(managers.buff.buff_id_amount(10, stack_buff), round * 3);

            let round_start_ops =
                rule_ops(&managers, &subscriber, &BattleEvent::RoundStart).unwrap();
            assert!(
                round_start_ops.is_empty(),
                "below threshold on round {round}"
            );
        }

        // Reach 10+ stacks (3 * 3 + 3 = 12 >= 10), then upgrade and end channel at RoundStart.
        for op in rule_ops(
            &managers,
            &subscriber,
            &BattleEvent::Kind(EventKind::SmallRoundEnd),
        )
        .unwrap()
        {
            execute_test_rule_op(&mut managers, &mut bus, op).unwrap();
        }
        assert_eq!(managers.buff.buff_id_amount(10, stack_buff), 10);

        let upgrade_ops = rule_ops(&managers, &subscriber, &BattleEvent::RoundStart).unwrap();
        assert_eq!(upgrade_ops.len(), 2);
        for op in upgrade_ops {
            execute_test_rule_op(&mut managers, &mut bus, op).unwrap();
        }

        assert!(managers.buff.has_buff_id(10, upgraded_buff));
        assert!(!managers.buff.has_buff_id(10, channel_buff));
    }
}
