use super::*;
use crate::engine::{
    manager::{
        buff::{BuffCommand, BuffGrantChild},
        field::FieldChangeKind,
        hp::{HpCommand, HpLoss},
    },
    skill::{
        action::{SkillInvocation, SkillRequest, SkillTarget},
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
    },
};

fn fight() -> Fight {
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    ex_skill: Some(31020131),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    ..Default::default()
                },
            ],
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
    }
}

#[test]
fn array_passive_grants_moxie_and_extends_debuffs_before_refill() {
    init_config();
    let mut fight = fight();
    let owner = &mut fight.attacker.as_mut().unwrap().entitys[0];
    owner.ex_skill = None;
    owner.ex_point = Some(2);
    owner.ex_point_max = Some(5);
    owner.passive_skill = vec![309801432];
    fight.defender.as_mut().unwrap().entitys[0].buffs = vec![BuffInfo {
        uid: Some(40),
        buff_id: Some(30980121),
        from_uid: Some(10),
        duration: Some(1),
        ..Default::default()
    }];
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    for field in [
        None,
        Some((1, 22100002)),
        Some((2, 22100003)),
        Some((1, 22100003)),
    ] {
        let mut managers = BattleManagers::seeded(&fight);
        if let Some((team, field_id)) = field {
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
                            field_id,
                            duration: 2,
                        },
                        create_uid: if team == 1 { 10 } else { -1 },
                        initial_level: 0,
                        thresholds: Vec::new(),
                    },
                })
                .unwrap();
        }
        let result = run_attacker_round_end(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        )
        .unwrap();
        let gain = result.events.iter().position(
            |event| matches!(event, BattleEvent::ExPointChanged(change) if change.target_uid == 10),
        );
        let active = field == Some((1, 22100003));
        assert_eq!(gain.is_some(), active);
        if let Some(gain) = gain {
            let round_end = result
                .events
                .iter()
                .position(|event| event.kind() == EventKind::RoundEnd)
                .unwrap();
            assert!(gain < round_end);
        }
        assert_eq!(managers.ex_point.get(10), if active { 3 } else { 2 });
        assert_eq!(
            managers.buff.snapshot(-1, 40).unwrap().duration,
            Some(if active { 2 } else { 1 })
        );
    }
}

fn cast(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
) -> DrainResult {
    drain::run_action(
        drain::BattleAccess::new(
            managers,
            pool,
            catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        SkillInvocation {
            target: SkillTarget::Explicit(10),
            ..SkillRequest {
                source_uid: 10,
                skill_id: 31020131,
            }
            .into()
        },
    )
    .unwrap()
}

#[test]
fn timed_array_advances_on_the_cast_round_and_removes_its_buffs() {
    init_config();
    let fight = fight();
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    cast(&mut managers, &pool, &catalog);
    assert_eq!(managers.field.get(1).unwrap().definition.duration, 3);

    let array_buff = managers.buff.buff_id_uid(11, 31020117).unwrap();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let unrelated = managers
        .execute_buff(BuffCommand::GrantChild(BuffGrantChild {
            origin,
            source_uid: 10,
            target_uid: 11,
            buff_id: 31020117,
            amount: None,
            params: None,
            act_info: None,
        }))
        .unwrap()
        .change
        .added
        .unwrap()
        .buff
        .uid
        .unwrap();
    managers
        .execute_hp(HpCommand::Lose(HpLoss {
            origin,
            source_uid: -1,
            target_uid: 11,
            amount: 1_000,
            config_effect: 0,
            hurt: None,
        }))
        .unwrap();
    assert_eq!(managers.hp.current(11), 0);

    for remaining in [Some(2), Some(1), None] {
        let result = run_round_end_final_settlement(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            Vec::new(),
        )
        .unwrap();
        assert_eq!(
            managers.field.get(1).map(|field| field.definition.duration),
            remaining,
        );
        assert_eq!(managers.buff.has_buff_id(10, 31020117), remaining.is_some());
        assert_eq!(
            managers.buff.snapshot(11, array_buff).is_some(),
            remaining.is_some(),
        );
        assert!(managers.buff.snapshot(11, unrelated).is_some());
        if remaining.is_none() {
            assert!(result.outcomes.iter().any(|outcome| {
                matches!(outcome, crate::engine::runtime::executor::RuleOutcome::Buff(changes)
                if changes.change.removed.iter().any(|removed| {
                    removed.buff.uid == Some(array_buff) && removed.buff.duration == Some(0)
                }))
            }));
        }
        managers.field.begin_round();
    }
}

#[test]
fn recasting_a_timed_array_replaces_the_active_copy() {
    init_config();
    let fight = fight();
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    cast(&mut managers, &pool, &catalog);
    let old = managers.buff.buff_id_uid(10, 31020117).unwrap();
    run_round_end_final_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        Vec::new(),
    )
    .unwrap();
    assert_eq!(managers.field.get(1).unwrap().definition.duration, 2);

    let result = cast(&mut managers, &pool, &catalog);
    assert_eq!(managers.field.get(1).unwrap().definition.duration, 3);
    assert_ne!(managers.buff.buff_id_uid(10, 31020117), Some(old));
    assert!(managers.buff.snapshot(10, old).is_none());
    assert_eq!(
        result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::FieldChanged(change) => Some(change.kind),
                _ => None,
            })
            .collect::<Vec<_>>(),
        [
            FieldChangeKind::Replacing,
            FieldChangeKind::Replaced,
            FieldChangeKind::Deployed,
        ],
    );
}

#[test]
fn lethal_rebound_during_replacement_leaves_retirement_with_the_field_owner() {
    use crate::engine::{
        runtime::record::{FrameItem, FrameOwner, SemanticFrame},
        skill::{
            condition::{ParsedCondition, ParsedConditionKind},
            effect::{ParsedBehavior, ParsedSkillEffect, SkillEffectSlot},
            rule::route::ConditionRoute,
            target::TargetRequest,
        },
    };

    fn count_casts(frame: &SemanticFrame, skill_id: i32) -> usize {
        usize::from(matches!(
            frame.owner,
            FrameOwner::Skill { source_uid: 10, skill_id: id, .. } if id == skill_id
        )) + frame
            .items
            .iter()
            .map(|item| match item {
                FrameItem::Child(child) => count_casts(child, skill_id),
                _ => 0,
            })
            .sum::<usize>()
    }

    init_config();
    let exit_passive = 100;
    let exit_skill = 30060111;
    let arsenal = 10006;
    let mut fight = fight();
    let caster = &mut fight.attacker.as_mut().unwrap().entitys[0];
    caster.passive_skill = vec![exit_passive];
    caster.current_hp = Some(1);
    caster.attr = Some(sonettobuf::HeroAttribute {
        hp: Some(1_000),
        attack: Some(1_000),
        ..Default::default()
    });
    let enemy = &mut fight.defender.as_mut().unwrap().entitys[0];
    enemy.current_hp = Some(10_000);
    enemy.attr = Some(sonettobuf::HeroAttribute {
        hp: Some(10_000),
        ..Default::default()
    });
    enemy.buffs = vec![BuffInfo {
        uid: Some(40),
        buff_id: Some(117200101),
        from_uid: Some(-1),
        count: Some(1),
        ..Default::default()
    }];

    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![exit_skill]),
        TargetRequest {
            code: 206,
            raw: Vec::new(),
        },
    );
    slot.condition_target = TargetRequest {
        code: 103,
        raw: Vec::new(),
    };
    slot.conditions = vec![ParsedCondition {
        opcode: 712040,
        type_name: "RemoveMagicCircle".to_owned(),
        kind: ParsedConditionKind::RemovedMagicCircle(vec![arsenal]),
        raw_args: vec![arsenal.to_string()],
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());

    let pool = TargetPool::from_fight(&fight);
    let mut catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31020131, exit_skill], []);
    catalog.insert(ParsedSkillEffect {
        skill_id: exit_passive,
        slots: vec![slot],
    });
    let mut managers = BattleManagers::seeded(&fight);
    cast(&mut managers, &pool, &catalog);

    let result = drain::run_action(
        drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        SkillInvocation {
            target: SkillTarget::Explicit(11),
            ..SkillRequest {
                source_uid: 11,
                skill_id: 31020131,
            }
            .into()
        },
    )
    .unwrap();

    let transitions = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::EntityDied(death) if death.target_uid == 10 && death.source_uid == -1 => {
                Some("reflected defeat")
            }
            BattleEvent::FieldChanged(change) => Some(match change.kind {
                FieldChangeKind::Replacing => "replacement begins",
                FieldChangeKind::Replaced => "outgoing field retires",
                FieldChangeKind::Deployed => "incoming field deploys",
                _ => "unexpected field change",
            }),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        transitions,
        [
            "replacement begins",
            "reflected defeat",
            "outgoing field retires",
            "incoming field deploys",
        ],
    );
    assert_eq!(
        result
            .frames
            .iter()
            .map(|frame| count_casts(frame, exit_skill))
            .sum::<usize>(),
        1,
    );
    assert_eq!(managers.field.get(1).unwrap().owner_uid, 11);
    assert!(!managers.field.is_replacing(1));
}

#[test]
fn defeating_the_array_caster_removes_the_field_and_its_grants() {
    use crate::engine::runtime::executor::RuleOutcome;

    init_config();
    let fight = fight();
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    cast(&mut managers, &pool, &catalog);
    let caster_grant = managers.buff.buff_id_uid(10, 31020117).unwrap();
    let ally_grant = managers.buff.buff_id_uid(11, 31020117).unwrap();

    let result = drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
            HpLoss {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(0, "Test"),
                },
                source_uid: -1,
                target_uid: 10,
                amount: 1_000,
                config_effect: 0,
                hurt: None,
            },
        )))],
    )
    .unwrap();

    assert!(result.events.iter().any(|event| {
        matches!(event, BattleEvent::EntityDied(death) if death.target_uid == 10)
    }));
    assert!(result.events.iter().any(|event| {
        matches!(event, BattleEvent::FieldChanged(change) if change.kind == FieldChangeKind::Removed)
    }));
    let outcomes = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::DeathSettlement(death) if death.transition().target_uid == 10 => {
                Some("defeat")
            }
            RuleOutcome::Buff(changes)
                if changes.change.removed.iter().any(|removed| {
                    matches!(removed.buff.uid, Some(uid) if uid == caster_grant || uid == ally_grant)
                }) =>
            {
                Some("grant removed")
            }
            RuleOutcome::Field(change) if change.kind == FieldChangeKind::Removed => {
                Some("array removed")
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        outcomes,
        ["defeat", "grant removed", "grant removed", "array removed"]
    );
    assert!(managers.field.get(1).is_none());
    assert!(managers.buff.snapshot(10, caster_grant).is_none());
    assert!(managers.buff.snapshot(11, ally_grant).is_none());
    assert_eq!(managers.hp.current(11), 1_000);
}
