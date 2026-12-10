use super::*;

#[test]
fn harmonic_accompaniment_rate_checks_the_assist_boss_talent() {
    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [123100161], [12300022]);
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        ..Default::default()
    };

    for (has_talent, expected) in [(false, Some(990)), (true, None)] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![entity(10)],
                assist_boss: Some(FightEntityInfo {
                    buffs: has_talent
                        .then(|| BuffInfo {
                            uid: Some(100),
                            buff_id: Some(12300022),
                            from_uid: Some(-2),
                            duration: Some(1),
                            ..Default::default()
                        })
                        .into_iter()
                        .collect(),
                    ..entity(-2)
                }),
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(20)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 123100161,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        let mut execution = SkillExecution::new(TargetContext::default());
        emit_ops(
            invocation,
            &BattleManagers::seeded(&fight),
            &TargetPool::from_fight(&fight),
            &catalog,
            &mut RoundDeterminism::default(),
            &mut execution,
            &SkillOpTrigger::Active,
        )
        .unwrap();

        assert_eq!(
            execution
                .modifiers
                .rates
                .iter()
                .find(|modifier| modifier.opcode == 10001)
                .and_then(|modifier| modifier.fixed_value()),
            expected
        );
    }
}

#[test]
fn unselected_assist_completion_does_not_record_a_use() {
    use crate::engine::{
        event::bus::EventBus,
        runtime::executor::execute_test_rule_op,
        skill::action::{ActionEvent, SkillLifecycle},
    };

    crate::test_support::init_config();
    let mut managers = BattleManagers::default();
    let mut events = EventBus::default();
    let mut action = ActionEvent {
        source_uid: -2,
        skill_id: 1251001,
        mode: SkillExecutionMode::Active,
        ..Default::default()
    };
    execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::SkillLifecycle(SkillLifecycle::ActionCompleted(action.clone())),
    )
    .unwrap();
    assert!(managers.card.played_skill_counts(-2).is_empty());

    action.card_index = managers
        .card
        .queue_assist_action(sonettobuf::CardInfo {
            uid: Some(-2),
            skill_id: Some(1251001),
            ..Default::default()
        })
        .card_index;
    execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::SkillLifecycle(SkillLifecycle::ActionCompleted(action)),
    )
    .unwrap();
    assert_eq!(managers.card.played_skill_counts(-2), [(1251001, 1)]);
}

#[test]
fn rolling_smog_selects_one_child_from_the_assist_boss_layers() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10)],
            assist_boss: Some(entity(-1)),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(20)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = crate::engine::skill::effect::catalog::global();
    let grant = |managers: &mut BattleManagers, target_uid| {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: -1,
                target_uid,
                buff_id: 12410010,
                amount: Some(1),
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
    };
    let children = |managers: &BattleManagers, phase| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: -1,
            skill_id: 12410010,
        }
        .into();
        invocation.target = SkillTarget::Explicit(20);
        invocation.phase = Some(phase);
        emit_all_ops(
            invocation,
            managers,
            &pool,
            catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Active,
        )
        .unwrap()
        .into_iter()
        .filter_map(|op| match op {
            RuleOp::Skill(child) => Some(child.plan.skill_id),
            _ => None,
        })
        .collect::<Vec<_>>()
    };

    grant(&mut managers, 10);
    for expected_child in [12410011, 12410012, 12410013] {
        assert!(children(&managers, SkillPhase::AfterHit).is_empty());
        assert_eq!(
            children(&managers, SkillPhase::AfterDamage),
            [expected_child]
        );
        if expected_child != 12410013 {
            grant(&mut managers, -1);
        }
    }
}

#[test]
fn into_the_abyss_uses_only_energon_spent_by_its_own_cast() {
    use crate::engine::{
        manager::eureka::PowerType,
        runtime::drain::{BattleAccess, run_action},
    };
    use sonettobuf::PowerInfo;

    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let parse = |args: [&str; 2]| {
        crate::engine::skill::condition::registry::parse(
            713203,
            "AssistBossLostPowerDifference",
            &args.map(str::to_owned),
        )
    };
    assert!(matches!(
        parse(["1", "3"]),
        Some(ParsedConditionKind::AssistBossLostPowerDifference { baseline: 3 })
    ));
    assert!(parse(["1", "4"]).is_none());
    assert!(parse(["2", "0"]).is_none());

    let power_id = PowerType::AssistBoss.id();
    let assist_uid = -2;
    let victim_uid = 20;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10)],
            assist_boss: Some(FightEntityInfo {
                power_infos: vec![PowerInfo {
                    power_id: Some(power_id),
                    num: Some(0),
                    max: Some(5),
                }],
                ..entity(assist_uid)
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(victim_uid)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [12510011], []);
    let mut determinism = RoundDeterminism::default();

    for (energon, damage) in [(1, 5_200), (3, 7_800), (5, 10_400), (0, 3_900)] {
        managers.eureka.set(assist_uid, power_id, energon);
        let before = managers.hp.current(victim_uid);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: assist_uid,
            skill_id: 12510011,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;

        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();

        assert_eq!(managers.eureka.get(assist_uid, power_id).current, 0);
        assert_eq!(before - managers.hp.current(victim_uid), damage);
        let debits = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::EurekaChanged(change)
                    if change.target_uid == assist_uid && change.power_id == power_id =>
                {
                    Some(-change.applied_delta)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(debits, if energon == 0 { vec![] } else { vec![energon] });
    }
}
