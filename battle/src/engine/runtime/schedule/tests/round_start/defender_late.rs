use super::*;
use crate::engine::manager::conduit::ConduitChange;

#[test]
fn defender_actor_late_setup_runs_after_power_clear_in_version_seven() {
    init_config();
    for version in [6, 7] {
        let fight = Fight {
            version: Some(version),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    passive_skill: vec![2120, 40],
                    ..Default::default()
                }],
                device_area: Some(Default::default()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut hp_gate = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        );
        let raw_args = vec!["500".to_owned()];
        hp_gate.conditions = vec![ParsedCondition {
            opcode: 2104,
            type_name: "LifeMore".to_owned(),
            kind: crate::engine::skill::condition::registry::parse(2104, "LifeMore", &raw_args)
                .unwrap(),
            raw_args,
        }];
        hp_gate.compiled_route = ConditionRoute::compile(&hp_gate.conditions, Default::default());
        catalog.insert(ParsedSkillEffect {
            skill_id: 40,
            slots: vec![hp_gate],
        });
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let result = run_before_ai_round_start(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext {
                    current_round: 2,
                    ..Default::default()
                },
            ),
            2,
            &[],
            Some(2),
        )
        .unwrap();
        let sequence: Vec<_> = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::Buff(changes)
                    if changes
                        .change
                        .added
                        .iter()
                        .any(|added| added.buff.buff_id == Some(21201)) =>
                {
                    Some("Aura of Exuberance")
                }
                RuleOutcome::ExPoint(_) => Some("HP gate"),
                RuleOutcome::Conduit(ConduitChange::PowersReset { team: 2 }) => Some("power clear"),
                _ => None,
            })
            .collect();
        if version == 7 {
            assert_eq!(sequence, ["power clear", "Aura of Exuberance", "HP gate"]);
            assert!(matches!(
                result.frames.last().unwrap().owner,
                FrameOwner::SetupSide(SetupSide::Defender)
            ));
        } else {
            assert_eq!(sequence, ["Aura of Exuberance", "HP gate", "power clear"]);
        }
        assert!(managers.buff.has_buff_id(-1, 21201));
        assert_eq!(managers.ex_point.get(-1), 1);
    }
}

#[test]
fn defender_has_buff_id_slots_run_with_after_power_clear_skill_and_do_not_repeat_at_attacker_sync()
{
    init_config();

    fn count_skill_frames(
        frames: &[crate::engine::runtime::record::SemanticFrame],
        id: i32,
    ) -> usize {
        fn count_items(items: &[FrameItem], id: i32) -> usize {
            items
                .iter()
                .map(|item| match item {
                    FrameItem::Child(child) => {
                        usize::from(matches!(
                            child.owner,
                            FrameOwner::Skill { skill_id, .. } if skill_id == id
                        )) + count_items(&child.items, id)
                    }
                    FrameItem::Change(_) | FrameItem::Cue(_) => 0,
                })
                .sum()
        }

        frames
            .iter()
            .map(|frame| {
                usize::from(matches!(
                    frame.owner,
                    FrameOwner::Skill { skill_id, .. } if skill_id == id
                )) + count_items(&frame.items, id)
            })
            .sum()
    }

    for (marker_buff_id, initial_protection_layers, expected_protection_layers, expected_poison) in
        [(109320109, 0, 4, false), (109320110, 2, 6, true)]
    {
        let mut defender_buffs = vec![BuffInfo {
            uid: Some(20),
            buff_id: Some(marker_buff_id),
            from_uid: Some(-1),
            ..Default::default()
        }];
        if initial_protection_layers > 0 {
            defender_buffs.push(BuffInfo {
                uid: Some(21),
                buff_id: Some(109390001),
                from_uid: Some(-1),
                layer: Some(initial_protection_layers),
                ..Default::default()
            });
        }
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(1000),
                    attr: Some(HeroAttribute {
                        hp: Some(1000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(1000),
                    attr: Some(HeroAttribute {
                        hp: Some(1000),
                        attack: Some(100),
                        ..Default::default()
                    }),
                    passive_skill: vec![109390004],
                    buffs: defender_buffs,
                    ..Default::default()
                }],
                device_area: Some(Default::default()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [109390004], []);
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();

        let defender_start = run_before_ai_round_start(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext {
                    current_round: 6,
                    ..Default::default()
                },
            ),
            2,
            &[],
            Some(2),
        )
        .unwrap();

        let power_clear_pos = defender_start
            .outcomes
            .iter()
            .position(|outcome| {
                matches!(
                    outcome,
                    RuleOutcome::Conduit(ConduitChange::PowersReset { team: 2 })
                )
            })
            .unwrap();
        let grant_pos = defender_start
            .outcomes
            .iter()
            .rposition(|outcome| {
                matches!(
                    outcome,
                    RuleOutcome::Buff(changes)
                        if changes.change.added.iter().any(|added| added.buff.buff_id == Some(109390001))
                            || changes.change.refreshed.iter().any(|updated| updated.after.buff_id == Some(109390001))
                )
            })
            .unwrap();
        assert!(power_clear_pos < grant_pos);
        assert_eq!(count_skill_frames(&defender_start.frames, 109390004), 1);
        assert_eq!(
            managers.buff.buff_type_layer(-1, 109390001),
            expected_protection_layers
        );
        assert_eq!(managers.buff.has_buff_id(10, 109390002), expected_poison);

        let (attacker_start, _, _, _) = run_round_start_after_ai_split(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 7,
                ..Default::default()
            },
            &[],
            0,
        )
        .unwrap();
        assert_eq!(count_skill_frames(&attacker_start.frames, 109390004), 0);
        assert_eq!(
            managers.buff.buff_type_layer(-1, 109390001),
            expected_protection_layers
        );
    }
}

#[test]
fn defender_life_less_1105_waits_for_defender_after_power_clear_and_skips_attacker_round_start() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-6),
                team_type: Some(2),
                current_hp: Some(400),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![30430143],
                skill_group2: vec![801750221],
                ..Default::default()
            }],
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

    // Attacker round start must NOT fire defender's 1105 passive.
    let (_, next_round_begin, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext {
            current_round: 4,
            ..Default::default()
        },
        &[],
        0,
    )
    .unwrap();
    assert!(!managers.buff.has_buff_id(-6, 90201));
    assert!(!managers.buff.has_buff_id(-6, 601001));
    assert!(
        !next_round_begin.events.iter().any(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 90201)
        )
    );

    // Defender round start fires 1105 after DEVICEPOWERCLEAR.
    let defender_start = run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 4,
                ..Default::default()
            },
        ),
        2,
        &[],
        Some(2),
    )
    .unwrap();
    let power_clear_pos = defender_start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Conduit(ConduitChange::PowersReset { team: 2 })
            )
        })
        .unwrap();
    let grant_pos = defender_start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Buff(changes)
                    if changes.change.added.iter().any(|added| added.buff.buff_id == Some(90201))
            )
        })
        .unwrap();
    assert!(power_clear_pos < grant_pos);
    assert!(managers.buff.has_buff_id(-6, 90201));
    assert!(managers.buff.has_buff_id(-6, 601001));
}
