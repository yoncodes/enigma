use super::*;

#[test]
fn conduit_admission_observes_committed_terminal_outcomes() {
    init_config();
    for (battle_id, terminal) in [(109400001, true), (2514, false)] {
        let entity = |uid, model_id, hp| FightEntityInfo {
            uid: Some(uid),
            model_id: Some(model_id),
            current_hp: Some(hp),
            attr: Some(HeroAttribute {
                hp: Some(hp),
                attack: Some(10_000),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut everecho = entity(14, 3145, 100_000);
        everecho.current_hp = Some(10_000);
        everecho.buffs = vec![BuffInfo {
            uid: Some(114),
            buff_id: Some(31450121),
            from_uid: Some(14),
            layer: Some(1),
            ..Default::default()
        }];
        let mut opponents = vec![entity(-1, if terminal { 109400001 } else { 1001 }, 1)];
        if terminal {
            opponents.push(entity(-2, 109400002, 1_000_000));
        }
        let fight = Fight {
            battle_id: Some(battle_id),
            version: Some(7),
            cur_wave: Some(1),
            cur_round: Some(1),
            attacker: Some(FightTeam {
                entitys: vec![
                    entity(10, 3149, 100_000),
                    entity(12, 3149, 100_000),
                    everecho,
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: opponents,
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .conduit
            .execute(
                crate::engine::manager::conduit::ConduitCommand::SelectGroup {
                    source_uid: 14,
                    group: 2,
                },
            )
            .unwrap();
        managers
            .conduit
            .execute(
                crate::engine::manager::conduit::ConduitCommand::ChangePower(
                    crate::engine::manager::conduit::ConduitPowerChange {
                        origin: CommandOrigin {
                            domain: RuleDomain::Behavior,
                            key: DefinitionKey::new(60291, "AddDevicePower"),
                        },
                        source_uid: 10,
                        team: 1,
                        power_id: 1,
                        delta: 6,
                        kind: crate::engine::manager::conduit::ConduitPowerChangeKind::Standard,
                    },
                ),
            )
            .unwrap();
        let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let result = run_conduit_phase(
            managers.catalog(),
            crate::engine::runtime::schedule::ConduitPhase {
                fight: &fight,
                operations: &[10, 12, 14].map(|uid| sonettobuf::FightDeviceOper {
                    uid: Some(uid),
                    index: Some(1),
                }),
            },
            &mut managers,
            &pool,
            &mut catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                battle_id,
                current_round: 1,
                ..Default::default()
            },
        )
        .unwrap();

        let victory = crate::engine::round::outcome::BattleOutcome::Victory;
        assert_eq!(managers.hp.current(-1), 0);
        assert_eq!(managers.terminal_outcome(), terminal.then_some(victory));
        assert_eq!(
            result
                .events
                .iter()
                .filter(|event| matches!(event,
                    BattleEvent::BattleTerminalCommitted { outcome, .. } if *outcome == victory
                ))
                .count(),
            usize::from(terminal)
        );
        for finished in [false, true] {
            let occurred = |source_uid, expected_skill| {
                result.outcomes.iter().any(|outcome| match outcome {
                    RuleOutcome::Conduit(
                        crate::engine::manager::conduit::ConduitChange::SkillBegan {
                            source_uid: owner,
                            skill_id,
                            ..
                        },
                    ) if !finished => *owner == source_uid && *skill_id == expected_skill,
                    RuleOutcome::Conduit(
                        crate::engine::manager::conduit::ConduitChange::SkillFinished {
                            source_uid: owner,
                            skill_id,
                            ..
                        },
                    ) if finished => *owner == source_uid && *skill_id == expected_skill,
                    _ => false,
                })
            };
            assert!(occurred(10, 31490121));
            assert!(occurred(12, 31490111));
            assert!(occurred(14, 31450121));
            assert!(!occurred(12, 31490121));
        }
        assert_eq!(managers.conduit.uses(10), 2);
        assert!(managers.hp.current(14) > 10_000);
        assert!(!managers.buff.has_buff_id(14, 31450121));
        if terminal {
            assert!(managers.hp.current(-2) > 0);
            let settled = run_conduit_phase(
                managers.catalog(),
                crate::engine::runtime::schedule::ConduitPhase {
                    fight: &fight,
                    operations: &[sonettobuf::FightDeviceOper {
                        uid: Some(14),
                        index: Some(1),
                    }],
                },
                &mut managers,
                &pool,
                &mut catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            )
            .unwrap();
            assert!(settled.outcomes.is_empty());
        }
    }
}
