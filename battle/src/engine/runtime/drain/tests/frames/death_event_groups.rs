use super::*;

#[test]
fn each_death_event_group_settles_before_the_next_group_reacts() {
    crate::test_support::init_config();

    let entity = |uid, team_type, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(if uid > 0 { 1 } else { -uid as i32 }),
        current_hp: Some(100),
        passive_skill,
        buffs: match uid {
            10 => vec![BuffInfo {
                uid: Some(1255),
                buff_id: Some(31491201),
                from_uid: Some(10),
                ..Default::default()
            }],
            -1 => vec![BuffInfo {
                uid: Some(1108),
                buff_id: Some(103374115),
                from_uid: Some(-1),
                layer: Some(3),
                ..Default::default()
            }],
            _ => Vec::new(),
        },
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, vec![103374115]),
                entity(-2, 2, vec![103374213]),
                entity(-3, 2, vec![103374313]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut death_managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestDeathEventGroup"),
    };
    let mut event_groups = Vec::new();
    let mut pending_deaths = Vec::new();
    for target_uid in [-2, -3] {
        let mut changes = death_managers
            .hp
            .execute_command(crate::engine::manager::hp::HpCommand::Kill(
                crate::engine::manager::hp::HpKill {
                    origin,
                    source_uid: 10,
                    target_uid,
                    config_effect: 1,
                },
            ))
            .unwrap();
        event_groups.push(changes.events());
        pending_deaths.extend(changes.take_deaths_with_shares());
    }
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut determinism = RoundDeterminism::default();
    let mut state = DrainState::new(TargetContext::default());
    let mut frames = Vec::new();
    let root = push_root(&mut frames, FrameOwner::Command, FrameTrigger::Active);
    let death_groups = pending_deaths
        .iter()
        .copied()
        .map(DeathEventGroup::BatchCards)
        .collect::<Vec<_>>();
    let reactions = dispatch_event_groups(
        ReactionAccess {
            pool: &pool,
            managers: &managers,
            catalog: &catalog,
            determinism: &mut determinism,
        },
        &mut state,
        &event_groups,
        EventFrame {
            parent_path: &root,
            reuse_path: &root,
            action_path: Some(&root),
            entry_halo_scope: Some(&root),
            current_skill: None,
            ancestor_reactive_skills: &[],
        },
        ReactionSelection {
            execute_unscoped_after_action: true,
            publication_phase: crate::engine::event::subscription::PublicationPhase::AfterPublish,
            owner_uids: None,
            lane: None,
        },
        Some(&death_groups),
        None,
    )
    .unwrap();
    assert_eq!(pending_deaths.len(), 2);
    assert_eq!(
        reactions
            .after_publish
            .iter()
            .filter_map(|queued| match &queued.op {
                RuleOp::Skill(invocation) => Some((invocation.plan.skill_id, 0)),
                RuleOp::DeathEventGroupComplete(group) => {
                    Some((0, group.death().transition().target_uid))
                }
                _ => None,
            })
            .collect::<Vec<_>>(),
        [
            (103374115, 0),
            (103374213, 0),
            (0, -2),
            (103374115, 0),
            (103374313, 0),
            (0, -3),
        ]
    );
    for target_uid in [-2, -3] {
        managers
            .hp
            .execute_command(crate::engine::manager::hp::HpCommand::Kill(
                crate::engine::manager::hp::HpKill {
                    origin,
                    source_uid: 10,
                    target_uid,
                    config_effect: 1,
                },
            ))
            .unwrap();
    }

    let mut queue = reactions.into_ordered().into();
    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    fn collect(step: &sonettobuf::FightStep, order: &mut Vec<(i32, i64)>) {
        if let Some(skill_id @ (103374115 | 103374213 | 103374313)) = step.act_id {
            order.push((skill_id, 0));
        }
        for effect in &step.act_effect {
            if effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Dead as i32) {
                order.push((0, effect.target_id.unwrap()));
            }
            if let Some(child) = effect.fight_step.as_ref() {
                collect(child, order);
            }
        }
    }

    let mut order = Vec::new();
    for step in crate::engine::packet::timeline::project_test(&result.frames).unwrap() {
        collect(&step, &mut order);
    }
    assert_eq!(
        order,
        [
            (103374115, 0),
            (103374213, 0),
            (0, -2),
            (103374115, 0),
            (103374313, 0),
            (0, -3),
        ]
    );
    assert_eq!(managers.buff.buff_id_amount(10, 103374114), 2);
    assert_eq!(managers.buff.buff_id_uid(10, 103374114), Some(1257));
}

#[test]
fn death_event_group_does_not_cleanup_a_revived_target() {
    crate::test_support::init_config();

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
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
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31_250_181),
                    from_uid: Some(-1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut frames = Vec::new();
    let action = push_root(
        &mut frames,
        FrameOwner::Skill {
            source_uid: 10,
            skill_id: 1,
            card_index: 0,
            target_uid: Some(-1),
        },
        FrameTrigger::Active,
    );
    let mut queue = [QueuedOp {
        op: RuleOp::Command(BattleCommand::Hp(
            crate::engine::manager::hp::HpCommand::Kill(crate::engine::manager::hp::HpKill {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TestDeathEventGroup"),
                },
                source_uid: 10,
                target_uid: -1,
                config_effect: 1,
            }),
        )),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(action),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]
    .into();
    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), 30);
    assert!(!result.outcomes.iter().any(|outcome| matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::DeathSettlement(_)
            | crate::engine::runtime::executor::RuleOutcome::Card(_)
    )));
}

#[test]
fn v7_active_defender_death_groups_remove_cards_before_next_teammate_dead_reaction() {
    crate::test_support::init_config();

    let defender = |uid, position, hp, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(hp),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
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
            entitys: vec![
                defender(-1, 1, 100_000, vec![6302141]),
                defender(-2, 2, 100, Vec::new()),
                defender(-3, 3, 100, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut frames = Vec::new();
    let action = push_root(
        &mut frames,
        FrameOwner::Skill {
            source_uid: 10,
            skill_id: 30941171,
            card_index: 0,
            target_uid: Some(-2),
        },
        FrameTrigger::Active,
    );
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestV7DefenderBatchKill"),
    };
    let mut queue = [QueuedOp {
        op: RuleOp::Command(BattleCommand::HpBatch(vec![
            crate::engine::manager::hp::HpCommand::Kill(crate::engine::manager::hp::HpKill {
                origin,
                source_uid: 10,
                target_uid: -2,
                config_effect: 1,
            }),
            crate::engine::manager::hp::HpCommand::Kill(crate::engine::manager::hp::HpKill {
                origin,
                source_uid: 10,
                target_uid: -3,
                config_effect: 1,
            }),
        ])),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(action),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]
    .into();

    let result = drain_queue(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        &mut queue,
        frames,
        DefenderCardCleanupOwner::DeathAction,
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let mut sequence = Vec::new();
    for effect in &steps[0].act_effect {
        match effect.effect_type {
            Some(kind) if kind == sonettobuf::effect_type_enum::EffectType::Dead as i32 => {
                sequence.push(format!("DEAD@{}", effect.target_id.unwrap_or_default()));
            }
            Some(kind) if kind == sonettobuf::effect_type_enum::EffectType::Fightstep as i32 => {
                if let Some(child) = effect.fight_step.as_ref() {
                    if child.act_id == Some(6302141) {
                        sequence.push("SKILL@6302141".to_owned());
                    }
                    for nested in &child.act_effect {
                        if nested.effect_type
                            == Some(
                                sonettobuf::effect_type_enum::EffectType::Removeentitycards as i32,
                            )
                        {
                            sequence
                                .push(format!("REMOVE@{}", nested.target_id.unwrap_or_default()));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    assert_eq!(
        sequence,
        vec![
            "SKILL@6302141",
            "DEAD@-2",
            "REMOVE@-2",
            "SKILL@6302141",
            "DEAD@-3",
            "REMOVE@-3",
        ]
    );
}
