use super::*;

#[test]
fn pooled_moxie_rewards_the_assist_once_per_crossed_threshold() {
    use crate::engine::manager::eureka::{EurekaChange, EurekaCommand, PowerType};

    let data = crate::test_support::game_data();
    let assist = -2;
    let power = PowerType::AssistBoss.id();
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(100),
        ex_point: Some(0),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1), entity(11, 1), entity(12, 1)],
            assist_boss: Some(FightEntityInfo {
                passive_skill: vec![1251002],
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(power),
                    num: Some(0),
                    max: Some(3),
                }],
                ..entity(assist, 1)
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-3, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(data, &fight);
    let origin = CommandOrigin::from(crate::engine::skill::rule::RuleDescriptor::new(
        RuleDomain::Lifecycle,
        DefinitionKey::new(0, "MoxieProgressTest"),
    ));
    let gain = |target_uid, delta| {
        BattleCommand::ExPoint(ExPointCommand::Change(ExPointChange {
            origin,
            source_uid: target_uid,
            target_uid,
            delta,
            config_effect: 0,
            effect_type: 0,
        }))
    };
    let mut apply = |command| {
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Command(command)],
        )
        .unwrap();
        let grants: Vec<_> = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::EurekaChanged(change) if change.applied_delta > 0 => {
                    Some((change.target_uid, change.power_id, change.applied_delta))
                }
                _ => None,
            })
            .collect();
        (managers.eureka.get(assist, power).current, grants)
    };

    assert_eq!(apply(gain(10, 3)), (0, vec![]));
    assert_eq!(apply(gain(-3, 5)), (0, vec![]));
    assert_eq!(apply(gain(11, 3)), (1, vec![(assist, power, 1)]));
    assert_eq!(
        apply(BattleCommand::Eureka(EurekaCommand::Change(EurekaChange {
            origin,
            source_uid: assist,
            target_uid: assist,
            power_id: power,
            delta: -1,
            effect_type: 0,
        }))),
        (0, vec![])
    );
    assert_eq!(apply(gain(11, 5)), (0, vec![]));
    assert_eq!(apply(gain(12, 2)), (1, vec![(assist, power, 1)]));
}
