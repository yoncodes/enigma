use super::*;

#[test]
fn teammate_count_damage_follows_the_parent_hits_in_order() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: [10, 11, 12, 13].map(entity).to_vec(),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [21, 22, 23].map(entity).to_vec(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.resync_current(22, 250);
    let pool = TargetPool::from_fight(&fight);
    let precision_correction = 7253803;
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [precision_correction], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: precision_correction,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(73208, "TeammateAliveNum"));
    invocation.phase = Some(SkillPhase::AfterDamage);
    let BattleEvent::SkillAction(mut action) = skill_action_event(0, 0) else {
        unreachable!()
    };
    action.target_uid = 22;
    action.target_uids = vec![22, 21, 23];
    action.attacked_target_uids = vec![22, 21];

    let mut determinism = RoundDeterminism::default();
    let mut execution = SkillExecution::new(TargetContext::default());
    let trigger = SkillOpTrigger::Event(BattleEvent::SkillAction(action));
    let mut hits = Vec::new();
    loop {
        let emission = emit_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut determinism,
            &mut execution,
            &trigger,
        )
        .unwrap();
        for op in emission.ops {
            if let RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) = op.op {
                hits.push((damage.target_uid, damage.amount));
                managers
                    .hp
                    .execute_command(HpCommand::Damage(damage))
                    .unwrap();
            }
        }
        let Some(continuation) = emission.continuation else {
            break;
        };
        invocation = continuation;
    }

    assert_eq!(hits, [(22, 300), (21, 300), (21, 300), (21, 300)]);
    assert_eq!(managers.hp.current(22), 0);
    assert_eq!(managers.hp.current(21), 100);
}

#[test]
fn initial_attack_crit_emits_one_follow_up_child() {
    crate::test_support::init_config();
    let fight = attack_crit_fight();
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = attack_crit_route_catalog(30402);

    let children = child_skills(
        emit_all_ops(
            attack_crit_reaction(30402),
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(skill_action_event(0, 1)),
        )
        .unwrap(),
    );

    assert_eq!(children.len(), 1);
    assert_eq!(
        children[0].extra_skill_kind,
        Some(crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp)
    );
}

#[test]
fn critical_follow_up_does_not_recurse_or_exhaust_the_drain_budget() {
    crate::test_support::init_config();
    let fight = attack_crit_fight();
    let pool = TargetPool::from_fight(&fight);
    let catalog = attack_crit_route_catalog(30402);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(10);

    let result = crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            action_crit_count: 1,
            ..Default::default()
        },
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let completed_actions = result
        .outcomes
        .iter()
        .filter(|outcome| {
            matches!(
                outcome,
                crate::engine::runtime::executor::RuleOutcome::SkillLifecycle(
                    crate::engine::skill::action::SkillLifecycle::ActionCompleted(_)
                )
            )
        })
        .count();
    assert_eq!(completed_actions, 2);
}

#[test]
fn nearby_attack_crit_route_still_triggers_for_an_extra_action() {
    crate::test_support::init_config();
    let fight = attack_crit_fight();
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = attack_crit_route_catalog(30208);

    let children = child_skills(
        emit_all_ops(
            attack_crit_reaction(30208),
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(skill_action_event(2, 1)),
        )
        .unwrap(),
    );

    assert_eq!(children.len(), 1);
    assert_eq!(
        children[0].extra_skill_kind,
        Some(crate::engine::skill::condition::extra::ExtraSkillKind::ExtraAction)
    );
}

#[test]
fn standalone_critical_reaction_grants_one_stack_to_the_actor() {
    use crate::engine::skill::condition::extra::ExtraSkillKind;

    crate::test_support::init_config();
    let passive = 303004010;
    let fervor = 303004011;
    let mut fight = attack_crit_fight();
    fight.version = Some(7);
    let attacker = fight.attacker.as_mut().unwrap();
    attacker.entitys[0].passive_skill = vec![passive];
    attacker.entitys.push(FightEntityInfo {
        uid: Some(11),
        current_hp: Some(100),
        ..Default::default()
    });
    fight.defender = Some(FightTeam {
        entitys: [-1, -2]
            .into_iter()
            .map(|uid| FightEntityInfo {
                uid: Some(uid),
                current_hp: Some(100),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    });
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [passive], []);
    let mut managers = BattleManagers::seeded(&fight);

    for (phase, extra, crits, stacks) in [
        (SkillPhase::AfterDamage, 0, 2, 0),
        (SkillPhase::AfterHit, 0, 0, 0),
        (SkillPhase::AfterHit, 0, 2, 1),
        (SkillPhase::AfterHit, ExtraSkillKind::FollowUp.id(), 1, 2),
    ] {
        let BattleEvent::SkillAction(mut action) = skill_action_event(extra, crits) else {
            unreachable!();
        };
        action.phase = phase;
        action.target_uid = -1;
        action.target_uids = vec![-1, -2];
        action.attacked_target_uids = vec![-1, -2];
        crate::engine::runtime::drain::run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            BattleEvent::SkillAction(action),
        )
        .unwrap();
        assert_eq!(managers.buff.buff_id_amount(10, fervor), stacks);
        assert_eq!(managers.buff.buff_id_amount(11, fervor), 0);
        assert_eq!(managers.buff.buff_id_amount(-1, fervor), 0);
    }
}

#[test]
fn attack_crit_target_attacked_triggers_on_critical_hits() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                passive_skill: vec![212000141],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [212000141], []);
    let make_hit = |is_crit, career_restraint| {
        BattleEvent::Hit(crate::engine::event::payload::HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(2, "Damage"),
            },
            source_uid: 10,
            target_uid: -1,
            skill_id: 100,
            amount: 100,
            resolved_damage: 100,
            shield_absorbed: 0,
            is_crit,
            career_restraint,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            action_receipts: Vec::new(),
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        })
    };

    for (is_crit, career_restraint, expected) in [
        (false, false, 0usize),
        (true, false, 1usize),
        (false, true, 0usize),
        (true, true, 1usize),
    ] {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: -1,
            skill_id: 212000141,
        }
        .into();
        invocation.condition_key = Some(DefinitionKey::new(30209, "AttackCrit"));
        let ops = emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(make_hit(is_crit, career_restraint)),
        )
        .unwrap();
        let fatigue_grants = ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                        if grant.buff_id == 23512
                )
            })
            .count();
        assert_eq!(fatigue_grants, expected);
    }
}

#[test]
fn additional_damage_attack_crit_inflicts_burn_before_after_damage_check() {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    for (cri, expected_burn, expected_next_crit_buff) in [(0, 0, false), (1_000, 4, true)] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    passive_skill: vec![30730141, 30730143],
                    ..entity(10, 1)
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, 2)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers.attribute.override_ex(
            10,
            &sonettobuf::HeroExAttribute {
                cri: Some(cri),
                cri_dmg: Some(1_500),
                ..Default::default()
            },
        );
        let mut catalog =
            SkillEffectCatalog::from_roots(config::configs::get(), [30730141, 30730143], []);
        catalog.insert_alias(30730111, 30730111);
        catalog.insert(ParsedSkillEffect {
            skill_id: 30730111,
            slots: Vec::new(),
        });
        catalog.insert_damage_rate(30730111, 1_000);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 30730111,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);

        crate::engine::runtime::drain::run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();

        assert_eq!(
            managers.buff.buff_id_amount(-1, 4150001),
            expected_burn,
            "cri={cri}"
        );
        assert_eq!(
            managers.buff.has_buff_id(10, 4150011),
            expected_next_crit_buff,
            "cri={cri}"
        );
        assert!(!managers.buff.has_buff_id(10, 4150042), "cri={cri}");
        assert!(!managers.buff.has_buff_id(10, 4150043), "cri={cri}");
    }
}

#[test]
fn target_attacked_no_crit_fires_only_on_non_critical_hits() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1000),
                ex_point: Some(3),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                ex_point: Some(1),
                passive_skill: vec![342640024],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [342640024], []);

    for (is_crit, expected_deltas) in [(false, vec![(10, -2), (-1, 1)]), (true, Vec::new())] {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: -1,
            skill_id: 342640024,
        }
        .into();
        invocation.condition_key = Some(DefinitionKey::new(29209, "NoCrit"));
        let ops = emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Event(BattleEvent::Hit(crate::engine::event::payload::HitEvent {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(2, "Damage"),
                },
                source_uid: 10,
                target_uid: -1,
                skill_id: 100,
                amount: 100,
                resolved_damage: 100,
                shield_absorbed: 0,
                is_crit,
                career_restraint: false,
                damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
                typed_attack: None,
                share_count: 0,
                received_share_count: 0,
                action_receipts: Vec::new(),
                defeat: None,
                assassinate: false,
                ignore_riposte: false,
            })),
        )
        .unwrap();
        let deltas: Vec<(i64, i32)> = ops
            .iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::ExPoint(
                    crate::engine::manager::ex_point::ExPointCommand::Change(ex)
                    | crate::engine::manager::ex_point::ExPointCommand::Reduce(ex),
                )) => Some((ex.target_uid, ex.delta)),
                _ => None,
            })
            .collect();
        assert_eq!(deltas, expected_deltas, "is_crit={is_crit}");
    }
}
