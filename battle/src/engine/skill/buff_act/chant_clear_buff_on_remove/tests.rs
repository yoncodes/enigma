use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    event::bus::EventBus,
    manager::buff::{BuffCommand, BuffRemove, BuffRemoveSelector},
    runtime::executor::execute_test_rule_op,
    skill::{
        buff_act,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
    },
};

#[test]
fn parses_single_and_comma_separated_clear_targets() {
    crate::test_support::init_config();
    let game = config::configs::get();
    let single = buff_act::registry::resolve_feature(Some(game), "1175#114400005").unwrap();
    assert!(single.arguments_supported);
    assert_eq!(single.values, [1175, 114400005]);

    let multi =
        buff_act::registry::resolve_feature(Some(game), "1175#31550003,31550005,31550006").unwrap();
    assert!(multi.arguments_supported);
    assert_eq!(multi.values, [1175, 31550003, 31550005, 31550006]);
    assert_eq!(
        multi.references(Some(game)).buffs,
        [31550003, 31550005, 31550006]
    );

    assert_eq!(parse_feature(&[]), None);
    assert_eq!(parse_feature(&["0".into()]), None);
}

#[test]
fn removing_hyper_velocity_clears_configured_buffs_by_id_or_type() {
    crate::test_support::init_config();
    assert_eq!(
        buff_act::registry::find(1175, "ChantClearBuffOnRemove")
            .unwrap()
            .runtime
            .frame
            .frame_scope,
        buff_act::registry::RuntimeFrameScope::CausingFrame
    );
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestClearOnRemove"),
    };
    for (hyper_velocity, supercharger) in [(31550002, 31550003), (31554002, 31554003)] {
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
        let mut bus = EventBus::default();
        managers.buff.add(&managers.hp, 10, 10, hyper_velocity, 0);
        managers.buff.add(&managers.hp, 10, 10, supercharger, 5);
        managers.buff.add(&managers.hp, 10, 10, 31550005, 0);
        managers.buff.add(&managers.hp, 10, 10, 31550006, 0);

        let changes = managers
            .execute_buff(BuffCommand::Remove(BuffRemove {
                origin,
                target_uid: 10,
                selector: BuffRemoveSelector::ExactId(hyper_velocity),
            }))
            .unwrap();
        let event = changes
            .events()
            .into_iter()
            .find(|event| matches!(event, BattleEvent::BuffRemoved(_)))
            .unwrap();

        let ops = transaction_rule_ops(&managers, &event);
        assert_eq!(ops.len(), 3);
        for (_, op) in ops {
            assert!(matches!(
                &op,
                RuleOp::Command(BattleCommand::Buff(BuffCommand::EndChannel(_)))
            ));
            let outcome = execute_test_rule_op(&mut managers, &mut bus, op).unwrap();
            let effects = outcome
                .changes()
                .iter()
                .flat_map(|change| {
                    crate::engine::packet::timeline::project_change_for_test(change).unwrap()
                })
                .collect::<Vec<_>>();
            assert!(
                effects.iter().all(|effect| effect.config_effect == Some(0)),
                "expected config_effect=0 on EndChannel cleanup, got {effects:?}"
            );
        }

        assert!(!managers.buff.has_buff_id(10, supercharger));
        assert!(!managers.buff.has_buff_id(10, 31550005));
        assert!(!managers.buff.has_buff_id(10, 31550006));
    }
}
