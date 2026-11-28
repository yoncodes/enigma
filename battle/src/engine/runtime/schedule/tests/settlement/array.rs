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
        [FieldChangeKind::Removed, FieldChangeKind::Deployed],
    );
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
