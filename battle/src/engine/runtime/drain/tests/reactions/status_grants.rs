use super::*;

#[test]
fn status_applications_belong_to_the_innermost_unfinished_action() {
    use crate::engine::event::payload::{BuffChangeEvent, BuffExpiry};

    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let parent = vec![0];
    let child = vec![0, 0];
    let mut state = DrainState::default();
    state.open_action(parent.clone());
    state.open_action(child.clone());

    let record = |state: &mut DrainState, path: &[usize], target_uid| {
        let event = BattleEvent::BuffAdded(BuffChangeEvent {
            source_uid: 10,
            target_uid,
            buff_uid: 21,
            buff_id: 30980145,
            before_amount: 0,
            after_amount: 1,
            added_totals: None,
            act_id: 0,
            act_value: 0,
            replaced_fixed_max_hp: None,
            replaced_buff_id: None,
            depleted_by: None,
            expiry: BuffExpiry::None,
        });
        if let Some(action_path) = state.innermost_open_action(path) {
            state.status_grants.record(action_path, &[event], catalog);
        }
    };
    record(&mut state, &[0, 1], -1);
    record(&mut state, &[0, 0, 1], -2);
    assert_eq!(state.status_grants.take(&child).unwrap().len(), 1);
    state.take_after_action_casts(&child);

    record(&mut state, &[0, 0, 2], -3);
    assert!(state.status_grants.take(&child).is_none());
    assert_eq!(state.status_grants.take(&parent).unwrap().len(), 1);
}

#[test]
fn converted_buff_grants_do_not_trigger_probability_status_grants() {
    use std::collections::BTreeMap;

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(100),
                    buff_id: Some(30980142),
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
                current_hp: Some(10_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![
                    sonettobuf::BuffInfo {
                        uid: Some(201),
                        buff_id: Some(31040005),
                        from_uid: Some(10),
                        duration: Some(2),
                        ..Default::default()
                    },
                    sonettobuf::BuffInfo {
                        uid: Some(202),
                        buff_id: Some(31040005),
                        from_uid: Some(10),
                        duration: Some(2),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31040111, 30980121], [30980142]);
    let pool = TargetPool::from_fight(&fight);

    let invoke = |skill_id| {
        let plan = SkillRequest {
            source_uid: 10,
            skill_id,
        };
        RuleOp::Skill(SkillInvocation {
            plan,
            card_index: 1,
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(-1),
            ..plan.into()
        })
    };

    // 60110 converts 2 Poison into Hag's Bane via BuffCommand::GrantConverted; even with a seeded
    // 809 observation for {(-1, 6): 2}, GrantConverted must not record into status_grants.
    let mut converted_managers = BattleManagers::seeded(&fight);
    let mut converted_det = RoundDeterminism::default();
    converted_det.replace_status_grants(vec![
        crate::engine::runtime::determinism::StatusGrantObservation {
            actor: 10,
            skill: 31040111,
            applier: 10,
            carrier: 30980142,
            applications: BTreeMap::from([((-1, 6), 2)]),
            recipients: vec![-1],
        },
    ]);
    run(
        &mut converted_managers,
        &pool,
        &catalog,
        &mut converted_det,
        TargetContext::default(),
        [invoke(31040111)],
    )
    .unwrap();
    assert_eq!(converted_managers.buff.buff_id_amount(-1, 31040001), 2);
    assert_eq!(converted_managers.buff.buff_id_amount(-1, 30980145), 0);

    // Ordinary BuffCommand::Grant (30980121) still records into status_grants and triggers 809.
    let mut direct_managers = BattleManagers::seeded(&fight);
    let mut direct_det = RoundDeterminism::default();
    direct_det.replace_status_grants(vec![
        crate::engine::runtime::determinism::StatusGrantObservation {
            actor: 10,
            skill: 30980121,
            applier: 10,
            carrier: 30980142,
            applications: BTreeMap::from([((-1, 2), 1), ((-1, 6), 1)]),
            recipients: vec![-1],
        },
    ]);
    run(
        &mut direct_managers,
        &pool,
        &catalog,
        &mut direct_det,
        TargetContext::default(),
        [invoke(30980121)],
    )
    .unwrap();
    assert_eq!(direct_managers.buff.buff_id_amount(-1, 30980145), 1);
}

#[test]
fn cast_duration_expires_for_only_the_actor_even_without_after_damage_slots() {
    let db = crate::test_support::game_data();
    let unit = |uid, team, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    for buff_id in [30485, 119600131, 7300006] {
        for (skill, target) in [
            (30610111, -1),
            (30290111, -1),
            (30730241, 10),
            (30480111, -1),
            (30480121, 10),
        ] {
            let mut caster = unit(10, 1, 1);
            caster.model_id = Some(3048);
            caster.skill_group1 = vec![skill];
            let mut team = vec![caster, unit(11, 1, 2)];
            for hero in &mut team {
                hero.buffs.push(BuffInfo {
                    uid: hero.uid.map(|uid| uid + 100),
                    buff_id: Some(buff_id),
                    from_uid: hero.uid,
                    duration: Some(1),
                    ..Default::default()
                });
            }
            let fight = Fight {
                version: Some(7),
                attacker: Some(FightTeam {
                    entitys: team,
                    ..Default::default()
                }),
                defender: Some(FightTeam {
                    entitys: vec![unit(-1, 2, 1)],
                    ..Default::default()
                }),
                ..Default::default()
            };
            let pool = TargetPool::from_fight(&fight);
            let catalog = SkillEffectCatalog::from_fight(db, &fight);
            let mut managers = BattleManagers::seeded(&fight);
            assert!(managers.buff.has_buff_id(10, buff_id));
            let mut invocation = SkillInvocation::from(SkillRequest {
                source_uid: 10,
                skill_id: skill,
            });
            invocation.target = SkillTarget::Explicit(target);
            use crate::engine::skill::condition::extra::ExtraSkillKind;
            if skill == 30480111 {
                for (mode, extra) in [
                    (SkillExecutionMode::Nested, None),
                    (
                        SkillExecutionMode::NestedExtra,
                        Some(ExtraSkillKind::FollowUp),
                    ),
                    (SkillExecutionMode::Nested, Some(ExtraSkillKind::Riposte)),
                    (SkillExecutionMode::Active, Some(ExtraSkillKind::FollowUp)),
                ] {
                    let mut reaction = invocation.clone();
                    reaction.mode = mode;
                    reaction.extra_skill_kind = extra;
                    let result = run_action(
                        BattleAccess::new(
                            &mut managers,
                            &pool,
                            &catalog,
                            &mut RoundDeterminism::with_seed(421),
                            TargetContext::default(),
                        ),
                        [],
                        None,
                        reaction,
                    )
                    .unwrap();
                    assert!(
                        managers.buff.has_buff_id(10, buff_id),
                        "{mode:?} {extra:?} consumed {buff_id}"
                    );
                    assert!(!result.events.iter().any(|event| {
                    matches!(event, BattleEvent::BuffRemoved(change) if change.buff_id == buff_id)
                }));
                }
            }
            invocation.mode = SkillExecutionMode::Active;
            let result = run_action(
                BattleAccess::new(
                    &mut managers,
                    &pool,
                    &catalog,
                    &mut RoundDeterminism::with_seed(421),
                    TargetContext::default(),
                ),
                [],
                None,
                invocation,
            )
            .unwrap();
            assert!(
                !managers.buff.has_buff_id(10, buff_id),
                "buff {buff_id} after skill {skill}"
            );
            assert!(managers.buff.has_buff_id(11, buff_id));
            let removals = result.events.iter().filter(|event| {
                matches!(event, BattleEvent::BuffRemoved(change)
                    if change.buff_id == buff_id && change.target_uid == 10)
            });
            assert_eq!(removals.count(), 1);
            crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        }
    }
}
