use super::*;
use crate::engine::manager::field::FieldChangeKind;

#[test]
fn electric_field_finishes_removal_before_the_next_team_ticks() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                passive_skill: vec![31430144],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31430142),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(11),
                team_type: Some(2),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    for (team, create_uid, field_id, initial_level) in [(1, 10, 30003, 3), (2, 11, 30001, 1)] {
        let duration = managers.catalog().magic_circle(field_id).unwrap().duration;
        managers
            .field
            .execute_command(FieldCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(50019, "AddMagicCircle"),
                },
                team,
                operation: FieldOperation::DeployIfAbsent {
                    definition: FieldDefinition { field_id, duration },
                    create_uid,
                    initial_level,
                    thresholds: Vec::new(),
                },
            })
            .unwrap();
    }

    let mut determinism = RoundDeterminism::default();
    let mut settle = |managers: &mut BattleManagers| {
        run_round_end_final_settlement(
            managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            Vec::new(),
        )
        .unwrap()
    };
    let first = settle(&mut managers);
    assert_eq!(managers.field.get(1).unwrap().definition.duration, 1);
    assert_eq!(managers.field.get(2).unwrap().definition.duration, 2);
    assert!(managers.buff.has_buff_id(10, 31430142));
    assert!(first.events.iter().any(|event| {
        matches!(event, BattleEvent::FieldChanged(change) if change.kind == FieldChangeKind::Duration)
    }));

    let last = settle(&mut managers);
    assert!(managers.field.get(1).is_none());
    assert_eq!(managers.field.get(2).unwrap().definition.duration, 1);
    assert!(!managers.buff.has_buff_id(10, 31430142));
    let removal = last.events.iter().position(|event| {
        matches!(event, BattleEvent::FieldChanged(change) if change.kind == FieldChangeKind::Removed)
    }).unwrap();
    let cleanup = last
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffRemoved(change) if change.buff_id == 31430142),
        )
        .unwrap();
    let tick = last.events.iter().position(|event| {
        matches!(event, BattleEvent::FieldChanged(change) if change.team == 2 && change.kind == FieldChangeKind::Duration)
    }).unwrap();
    assert!(removal < cleanup && cleanup < tick);
    assert!(
        last.frames
            .iter()
            .any(|root| root.items.windows(3).any(|items| matches!(
                items,
                [FrameItem::Child(expired), FrameItem::Child(passive), FrameItem::Child(ticking)]
                    if expired.owner == FrameOwner::ElectricFieldDuration
                        && matches!(passive.owner, FrameOwner::Skill { skill_id: 31430144, .. })
                        && ticking.owner == FrameOwner::ElectricFieldDuration
            ))),
        "{:#?}",
        last.frames
    );
}

#[test]
fn terminal_field_transfer_reward_stays_with_its_owner_settlement() {
    use crate::engine::{
        round::outcome::BattleOutcome,
        runtime::{change::BattleChange, record::FrameItem},
    };

    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![2270001],
                buffs: vec![
                    BuffInfo {
                        uid: Some(100),
                        from_uid: Some(10),
                        buff_id: Some(90071),
                        layer: Some(20),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(101),
                        from_uid: Some(10),
                        buff_id: Some(31350211),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let thresholds = managers.catalog().magic_circle_thresholds();
    let definition = thresholds
        .iter()
        .find(|field| field.level == 1)
        .unwrap()
        .definition;
    managers
        .execute_field(FieldCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition,
                create_uid: 10,
                initial_level: 1,
                thresholds,
            },
        })
        .unwrap();
    assert!(managers.commit_terminal(BattleOutcome::Victory));
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let result = run_finished_attacker_settlement(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(managers.buff.buff_id_amount(10, 31350131), 5);

    let settlement = result
        .frames
        .iter()
        .flat_map(|root| &root.items)
        .find_map(|item| match item {
            FrameItem::Child(frame)
                if frame.owner == FrameOwner::EventRule
                    && frame.items.iter().any(|item| {
                        matches!(
                            item,
                            FrameItem::Child(skill) if matches!(skill.owner, FrameOwner::Skill {
                                source_uid: 10, skill_id: 2270001, ..
                            })
                        )
                    }) =>
            {
                Some(frame)
            }
            _ => None,
        })
        .unwrap();
    assert!(settlement.items.iter().any(|item| matches!(
        item,
        FrameItem::Change(change) if matches!(
            change.as_ref(),
            BattleChange::Buff(grant) if grant.change.added.as_ref().is_some_and(
                |added| added.buff.buff_id == Some(31350131)
            )
        )
    )));
}

#[test]
fn electric_field_round_end_runs_after_side_owner_final_expiry() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                passive_skill: vec![31430144],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31430142),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(100_000),
                passive_skill: vec![109320102, 109320112],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .field
        .execute_command(FieldCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 30003,
                    duration: 1,
                },
                create_uid: 10,
                initial_level: 3,
                thresholds: Vec::new(),
            },
        })
        .unwrap();
    managers
        .buff
        .execute(
            &managers.hp,
            crate::engine::manager::buff::BuffCommand::Grant(
                crate::engine::manager::buff::BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(1, "AddBuff"),
                    },
                    source_uid: -1,
                    target_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
                    buff_id: 109320001,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
            ),
        )
        .unwrap();

    let result = run_round_end_final_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        Vec::new(),
    )
    .unwrap();

    let removed_side = result
        .events
        .iter()
        .position(|event| matches!(event, BattleEvent::BuffRemoved(change) if change.buff_id == 109320001))
        .unwrap();
    let added_next_side = result
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 109320002),
        )
        .unwrap();
    let added_marker = result
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 109320112),
        )
        .unwrap();
    let field_removed = result
        .events
        .iter()
        .position(|event| matches!(event, BattleEvent::FieldChanged(change) if change.kind == FieldChangeKind::Removed))
        .unwrap();
    let removed_field_buff = result
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffRemoved(change) if change.buff_id == 31430142),
        )
        .unwrap();
    assert!(
        removed_side < added_next_side
            && added_next_side < field_removed
            && field_removed < removed_field_buff
    );
    assert!(added_marker < field_removed);

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(steps.len(), 2, "steps={steps:#?}");
    let children = &steps[0].act_effect;
    let side_expiry_del = children
        .iter()
        .position(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
                && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(109320001)
        })
        .expect("side buff 109320001 expiry step");
    let skill_102 = children
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| crate::test_support::find_step(step, 109320102).is_some())
        })
        .expect("109320102 step");
    let skill_112 = children
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| crate::test_support::find_step(step, 109320112).is_some())
        })
        .expect("109320112 step");
    let magic_circle_delete = children
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_effect.iter().any(|inner| {
                    inner.effect_type
                        == Some(sonettobuf::effect_type_enum::EffectType::Magiccircledelete as i32)
                })
            })
        })
        .expect("Pulsing Field deletion step");
    let enigma_cleanup = children
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| crate::test_support::find_step(step, 31430144).is_some())
        })
        .expect("Enigma 31430144 field removal cleanup step");
    assert!(
        side_expiry_del < skill_102
            && skill_102 < skill_112
            && skill_112 < magic_circle_delete
            && magic_circle_delete < enigma_cleanup,
        "expected side expiry ({side_expiry_del}, {skill_102}, {skill_112}) before Pulsing Field expiry ({magic_circle_delete}, {enigma_cleanup})"
    );
}
