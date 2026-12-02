use super::*;

fn fight() -> Fight {
    crate::test_support::init_config();
    let unit = |uid, team, position, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(200_000),
        attr: Some(HeroAttribute {
            hp: Some(200_000),
            attack: Some(1000),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let holder = FightEntityInfo {
        buffs: vec![
            BuffInfo {
                uid: Some(20),
                buff_id: Some(31370193),
                from_uid: Some(10),
                ..Default::default()
            },
            BuffInfo {
                uid: Some(23),
                buff_id: Some(31370128),
                from_uid: Some(10),
                duration: Some(1),
                layer: Some(2),
                ..Default::default()
            },
        ],
        ..unit(10, 1, 1, 3137)
    };
    let actor = FightEntityInfo {
        skill_group1: vec![31090111],
        ..unit(11, 1, 2, 3109)
    };
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![holder, actor, unit(12, 1, 3, 3095)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 2, 1, 1000), unit(-2, 2, 2, 1000)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn work_as_one_follows_the_hit_enemy_and_respects_the_round_cap() {
    let fight = fight();
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();

    for followup_expected in [true, true, true, true, false] {
        let mut attack = SkillInvocation::from(SkillRequest {
            source_uid: 11,
            skill_id: 31090111,
        });
        attack.mode = SkillExecutionMode::Direct;
        attack.target = SkillTarget::Explicit(12);
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
            [RuleOp::Skill(attack)],
        )
        .unwrap();
        assert!(result.events.iter().any(|event| matches!(
            event,
            BattleEvent::AllyAction(action)
                if action.source_uid == 11 && action.target_uid == 12
        )));
        let followups = result.events.iter().filter(|event| matches!(
            event,
            BattleEvent::AllyAction(action)
                if action.source_uid == 10 && action.skill_id == 31370142 && action.target_uid == -1
        )).count();
        assert_eq!(followups, usize::from(followup_expected));
        let landed_on_primary = result
            .outcomes
            .iter()
            .flat_map(|outcome| match outcome {
                RuleOutcome::Hp(hit) => std::slice::from_ref(hit.as_ref()),
                RuleOutcome::HpBatch(hits) => hits.as_slice(),
                _ => &[],
            })
            .any(|hit| {
                hit.changes.target_uid == -1
                    && hit.changes.hp.is_some_and(|hp| {
                        hp.delta < 0 && hp.hurt.is_some_and(|hurt| hurt.skill_id == 31370142)
                    })
            });
        assert_eq!(landed_on_primary, followup_expected);
    }
    let key = DefinitionKey::new(1074, "UseSkillByTarget");
    assert!(!managers.can_fire_buff_act(10, 0, key, 4));
    managers.begin_reaction_round();
    assert!(managers.can_fire_buff_act(10, 0, key, 4));
}

#[test]
fn work_as_one_requires_its_holders_field() {
    for ally_has_field in [false, true] {
        let mut fight = fight();
        let allies = &mut fight.attacker.as_mut().unwrap().entitys;
        let field = allies[0].buffs.pop().unwrap();
        if ally_has_field {
            allies[1].buffs.push(field);
        }
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let attack = SkillInvocation {
            mode: SkillExecutionMode::Direct,
            target: SkillTarget::Explicit(-1),
            ..SkillInvocation::from(SkillRequest {
                source_uid: 11,
                skill_id: 31090111,
            })
        };
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(attack)],
        )
        .unwrap();

        assert!(result.events.iter().any(|event| matches!(
            event,
            BattleEvent::AllyAction(action) if action.source_uid == 11
                && action.attack_target_uid == Some(-1)
        )));
        assert!(!result.events.iter().any(|event| matches!(
            event,
            BattleEvent::AllyAction(action) if action.source_uid == 10
                && action.skill_id == 31370142
        )));
    }
}

#[test]
fn shell_necklace_follows_a_later_receipt_in_the_same_action() {
    use crate::engine::runtime::record::{FrameItem, SemanticFrame};

    fn shell_hosts(frame: &SemanticFrame, parent: i32, hosts: &mut Vec<i32>) {
        let skill = match frame.owner {
            FrameOwner::Skill { skill_id, .. } => skill_id,
            _ => parent,
        };
        for item in &frame.items {
            if let FrameItem::Child(child) = item {
                if skill == 31090144
                    && matches!(
                        child.owner,
                        FrameOwner::Skill {
                            skill_id: 31090114,
                            ..
                        }
                    )
                {
                    hosts.push(parent);
                }
                shell_hosts(child, skill, hosts);
            }
        }
    }

    for (deployed, expected_host) in [(1, 31050111), (3, 31370142)] {
        let mut fight = fight();
        let allies = &mut fight.attacker.as_mut().unwrap().entitys;
        allies[1].passive_skill.push(31090144);
        allies[1].buffs.push(BuffInfo {
            uid: Some(21),
            buff_id: Some(31090111),
            from_uid: Some(11),
            layer: Some(15),
            ..Default::default()
        });
        allies[2].model_id = Some(3105);
        allies[2].skill_group1 = vec![31050111];
        fight.defender.as_mut().unwrap().entitys[0]
            .buffs
            .push(BuffInfo {
                uid: Some(22),
                buff_id: Some(31090112),
                from_uid: Some(11),
                layer: Some(deployed),
                ..Default::default()
            });
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut managers = BattleManagers::seeded(&fight);
        assert!(!managers.advance_configured_rule_progress_until_cast(
            11,
            ConfiguredRuleKey::new(31090144, 2, DefinitionKey::new(60135, "ShellUseSkill")),
            7,
            6,
        ));
        let mut attack = SkillInvocation::from(SkillRequest {
            source_uid: 12,
            skill_id: 31050111,
        });
        attack.mode = SkillExecutionMode::Direct;
        attack.target = SkillTarget::Explicit(-1);
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
            [RuleOp::Skill(attack)],
        )
        .unwrap();
        let mut hosts = Vec::new();
        for frame in &result.frames {
            shell_hosts(frame, 0, &mut hosts);
        }
        assert_eq!(hosts, [expected_host], "starting layers {deployed}");
    }
}

#[test]
fn work_as_one_does_not_spend_a_charge_if_an_earlier_reaction_defeats_the_enemy() {
    assert_rejected_after_settlement(Interruption::Defeat(-1));
}

#[test]
fn work_as_one_does_not_spend_a_charge_if_an_earlier_reaction_defeats_the_caster() {
    assert_rejected_after_settlement(Interruption::Defeat(10));
}

#[test]
fn work_as_one_does_not_spend_a_charge_after_battle_termination() {
    assert_rejected_after_settlement(Interruption::BattleEnd);
}

#[derive(Clone, Copy)]
enum Interruption {
    Defeat(i64),
    BattleEnd,
}

fn assert_rejected_after_settlement(interruption: Interruption) {
    use crate::engine::manager::hp::{HpCommand, HpKill};

    let fight = fight();
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let event = BattleEvent::AllyAction(ActionEvent {
        source_uid: 11,
        skill_id: 31090111,
        target_uid: 12,
        attack_target_uid: Some(-1),
        mode: SkillExecutionMode::Direct,
        ..Default::default()
    });
    let dispatched =
        dispatcher::dispatch_event(&pool, &managers, &catalog, &mut determinism, &event).unwrap();
    let mut queue = VecDeque::from(
        queued_reactions(
            &pool,
            &catalog,
            dispatched,
            ReactionFrame::for_event(&event),
            None,
        )
        .unwrap(),
    );
    assert!(queue.iter().any(|queued| matches!(
        &queued.op,
        RuleOp::Skill(skill) if skill.plan.skill_id == 31370142
    )));
    if let Interruption::Defeat(uid) = interruption {
        queue.push_front(QueuedOp {
            op: RuleOp::Command(BattleCommand::Hp(HpCommand::Kill(HpKill {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestDefeat"),
                },
                source_uid: 11,
                target_uid: uid,
                config_effect: 1,
            }))),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: None,
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        });
    } else {
        assert!(
            managers.commit_terminal(crate::engine::round::outcome::BattleOutcome::OutOfRounds)
        );
    }
    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        &mut queue,
        Vec::new(),
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    for uid in [-1, -2, 10] {
        let hp = match interruption {
            Interruption::Defeat(defeated) if defeated == uid => 0,
            _ => 200_000,
        };
        assert_eq!(managers.hp.current(uid), hp);
    }
    assert!(!result.events.iter().any(|event| matches!(
        event,
        BattleEvent::AllyAction(action) if action.skill_id == 31370142
    )));
    assert!(managers.can_fire_buff_act(10, 0, DefinitionKey::new(1074, "UseSkillByTarget"), 1));
}
