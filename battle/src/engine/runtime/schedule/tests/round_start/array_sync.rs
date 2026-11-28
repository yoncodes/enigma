use super::*;
use crate::engine::manager::field::{FieldCommand, FieldDefinition, FieldOperation};

#[test]
fn defender_array_sync_runs_before_actions_once() {
    init_config();
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2),
                FightEntityInfo {
                    passive_skill: vec![116330010],
                    ..entity(-2, 2)
                },
                FightEntityInfo {
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(109330114),
                        from_uid: Some(-3),
                        ..Default::default()
                    }],
                    ..entity(-3, 2)
                },
            ],
            sp_entitys: vec![entity(-4, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [116330010], []);
    for (version, early_count, expected_ordinary) in
        [(7, 1, vec![10, -2, -4]), (6, 0, vec![10, -1, -2, -3, -4])]
    {
        let fight = Fight {
            version: Some(version),
            ..fight.clone()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        for (team, create_uid) in [(1, 10), (2, -1)] {
            managers
                .field
                .execute_command(FieldCommand {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(50019, "AddMagicCircle"),
                    },
                    team,
                    operation: FieldOperation::DeployIfAbsent {
                        definition: FieldDefinition {
                            field_id: 20028,
                            duration: 2,
                        },
                        create_uid,
                        initial_level: 0,
                        thresholds: Vec::new(),
                    },
                })
                .unwrap();
        }

        let mut determinism = RoundDeterminism::default();
        let context = TargetContext {
            current_round: 5,
            defender_start_round: Some(5),
            ..Default::default()
        };
        let early = run_before_ai_round_start(
            BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
            2,
            &[],
            (version == 7).then_some(2),
        )
        .unwrap();
        let boss_grants = |result: &DrainResult| {
            result.events.iter().filter(|event| {
                matches!(event, BattleEvent::BuffAdded(change) if change.target_uid == -1 && change.buff_id == 116330011)
            }).count()
        };
        assert_eq!(boss_grants(&early), early_count);
        for uid in [10, -2, -3, -4] {
            assert!(!managers.buff.has_buff_id(uid, 116330011));
        }

        let ordinary = crate::engine::skill::subscriber::for_compiled_setup_stage(
            &pool,
            &managers,
            &catalog,
            SetupStage::BuffSync,
            0,
        )
        .unwrap();
        let owners = ordinary
            .iter()
            .map(|subscriber| subscriber.owner_uid)
            .collect::<Vec<_>>();
        assert_eq!(owners, expected_ordinary);
        let late = drain::run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            context,
            SetupStage::BuffSync,
            0,
        )
        .unwrap();
        assert_eq!(boss_grants(&late), 1 - early_count);
        assert!(!managers.buff.has_buff_id(-3, 116330011));
    }
}
