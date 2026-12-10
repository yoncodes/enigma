use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    manager::gauge::{GaugeCommand, GaugeOperation},
    runtime::{determinism::RoundDeterminism, drain},
    skill::{
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::TargetContext,
    },
};

#[test]
fn opening_blood_pool_sync_respects_fight_version() {
    crate::test_support::init_config();
    for (version, unconditional_max) in [(6, 86), (7, 74)] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(70_000),
                    position: Some(1),
                    attr: Some(HeroAttribute {
                        hp: Some(70_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(6270501),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let gauge = bloodtithe::rule::key(1);
        let origin = CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(953, "BloodPoolTag"),
        };
        for operation in [
            GaugeOperation::Enable { max: Some(58) },
            GaugeOperation::ChangeMax { delta: 16 },
        ] {
            managers
                .gauge
                .execute_command(GaugeCommand::new(origin, gauge, operation))
                .unwrap();
        }
        for (stage, priority, expected) in [
            (SetupStage::Unconditional, 0, unconditional_max),
            (SetupStage::RoundStart, -1, 86),
        ] {
            drain::run_setup_stage(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext {
                    current_round: 1,
                    ..Default::default()
                },
                stage,
                priority,
            )
            .unwrap();
            assert_eq!(
                managers.gauge.get(gauge).unwrap().max,
                Some(expected),
                "version {version}, {stage:?}"
            );
        }
    }
}
