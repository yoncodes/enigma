use sonettobuf::{Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType};

use super::*;
use crate::engine::{
    event::bus::EventBus,
    fight::versions::FightVersion,
    packet::timeline::project_wire_fixture,
    runtime::{
        determinism::RoundDeterminism,
        drain::{self, BattleAccess, ReactionLane},
        executor::execute_test_rule_op,
    },
    skill::{
        buff_act,
        effect::SkillEffectCatalog,
        subscriber,
        target::{TargetContext, TargetPool},
    },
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
            for scoped in ops {
                execute_test_rule_op(&mut managers, &mut bus, scoped.op).unwrap();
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
        for scoped in rule_ops(
            &managers,
            &subscriber,
            &BattleEvent::Kind(EventKind::SmallRoundEnd),
        )
        .unwrap()
        {
            execute_test_rule_op(&mut managers, &mut bus, scoped.op).unwrap();
        }
        assert_eq!(managers.buff.buff_id_amount(10, stack_buff), 10);

        let upgrade_ops = rule_ops(&managers, &subscriber, &BattleEvent::RoundStart).unwrap();
        assert_eq!(upgrade_ops.len(), 2);
        assert!(upgrade_ops[0].group_with_siblings);
        assert!(!upgrade_ops[1].group_with_siblings);
        for scoped in upgrade_ops {
            execute_test_rule_op(&mut managers, &mut bus, scoped.op).unwrap();
        }

        assert!(managers.buff.has_buff_id(10, upgraded_buff));
        assert!(!managers.buff.has_buff_id(10, channel_buff));
    }
}

#[test]
fn threshold_replacement_projects_channel_removal_as_sibling_step() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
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
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31550001, 0);
    managers.buff.add(&managers.hp, 10, 10, 31550003, 10);
    let prior_uid = managers.buff.buff_id_uid(10, 31550003).unwrap();

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [31550001]);
    let result = drain::run_group_event(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        BattleEvent::RoundStart,
        ReactionLane::BuffActs,
        Some(&[10]),
    )
    .unwrap();
    let steps = project_wire_fixture(&result.frames, FightVersion::V7).unwrap();
    let channel_steps = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter_map(|effect| effect.fight_step.as_ref())
        .filter(|step| step.act_id == Some(31550001))
        .collect::<Vec<_>>();
    assert_eq!(channel_steps.len(), 2);
    assert!(
        channel_steps[0].act_effect.iter().any(|effect| {
            effect.effect_type == Some(EffectType::Buffadd as i32)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31550002)
                && effect.buff.as_ref().and_then(|buff| buff.uid) == Some(prior_uid + 1)
        }) && channel_steps[0]
            .act_effect
            .iter()
            .all(|effect| effect.effect_type != Some(EffectType::Buffdel as i32))
    );
    assert!(channel_steps[1].act_effect.iter().any(|effect| {
        effect.effect_type == Some(EffectType::Buffdel as i32)
            && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31550001)
    }));
}
