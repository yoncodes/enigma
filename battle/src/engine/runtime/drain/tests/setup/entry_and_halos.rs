use super::*;

pub(super) fn entry_halo_summon_fixture(
    version: i32,
) -> (TargetPool, BattleManagers, SkillEffectCatalog) {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(version),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(116330001),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    buff_id: Some(109320111),
                    uid: Some(1101),
                    from_uid: Some(-1),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let summoned =
        crate::engine::fight::defender::Defender::test_monster(116330100, -2, 3, 2).unwrap();
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        summoned.passive_skill,
        std::iter::empty(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60008, "Summon"),
                vec![116330100],
                vec!["116330100".to_owned()],
            ),
            TargetRequest::self_only(),
        )],
    });

    (pool, managers, catalog)
}

pub(super) fn entry_halo_summon() -> SkillInvocation {
    SkillRequest {
        source_uid: -1,
        skill_id: 100,
    }
    .into()
}

#[test]
fn combatant_entry_runs_its_enter_fight_passives() {
    let (pool, mut managers, mut catalog) = entry_halo_summon_fixture(6);
    let mut passive = catalog.get(109330114).unwrap().clone();
    let mut opening = SkillEffectSlot::new(
        ParsedBehavior::new(20002, "AddExPoint", vec![2]),
        TargetRequest::self_only(),
    );
    opening.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "5021");
    opening.compiled_route = ConditionRoute::compile(&opening.conditions, Default::default());
    passive.slots.push(opening);
    catalog.insert(passive);

    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        entry_halo_summon(),
        Default::default(),
    )
    .unwrap();

    let entered_uid = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::EntityEntered { target_uid, .. } => Some(*target_uid),
            _ => None,
        })
        .expect("combatant entry event");
    assert!(managers.buff.has_buff_id(entered_uid, 109330114));
    assert_eq!(managers.ex_point.get(entered_uid), 0);
    assert_eq!(managers.buff.buff_id_amount(entered_uid, 109320111), 2);
    let skill = result
        .frames
        .iter()
        .find(|frame| matches!(frame.owner, FrameOwner::Skill { skill_id: 100, .. }))
        .expect("the active summon has a skill frame");
    assert_eq!(
        skill
            .items
            .iter()
            .filter(|item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. })))
            .count(),
        1
    );
}

#[test]
fn entry_grants_apply_to_opposing_summoned_combatant_after_halo() {
    use crate::engine::runtime::record::FrameItem;

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(315701),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    buff_id: Some(31570011),
                    uid: Some(1001),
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
                model_id: Some(116330001),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    buff_id: Some(109320111),
                    uid: Some(1101),
                    from_uid: Some(-1),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let summoned =
        crate::engine::fight::defender::Defender::test_monster(116330100, -2, 3, 2).unwrap();
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        summoned.passive_skill,
        std::iter::empty(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60008, "Summon"),
                vec![116330100],
                vec!["116330100".to_owned()],
            ),
            TargetRequest::self_only(),
        )],
    });

    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        entry_halo_summon(),
        Default::default(),
    )
    .unwrap();

    let entered_uid = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::EntityEntered { target_uid, .. } => Some(*target_uid),
            _ => None,
        })
        .expect("summon enters");
    let grants: Vec<_> = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::BuffAdded(change) if change.target_uid == entered_uid => {
                Some((change.buff_id, change.source_uid))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        grants,
        [
            (109320106, entered_uid),
            (109330114, entered_uid),
            (109320111, -1),
            (31570012, 10),
        ]
    );
    let skill = result
        .frames
        .iter()
        .find(|frame| matches!(frame.owner, FrameOwner::Skill { skill_id: 100, .. }))
        .expect("active summon frame");
    let halo_pos = skill
        .items
        .iter()
        .position(|item| matches!(item, FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. })))
        .expect("halo entry child");
    let entry_grant_pos = skill
        .items
        .iter()
        .position(|item| matches!(item, FrameItem::Change(change) if matches!(change.as_ref(), crate::engine::runtime::change::BattleChange::Buff(buff) if buff.change.added.as_ref().is_some_and(|added| added.buff.buff_id == Some(31570012)))))
        .expect("direct 31570012 grant inside causing frame");
    assert!(halo_pos < entry_grant_pos);

    let grant_uids: Vec<_> = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::BuffAdded(change) if change.target_uid == entered_uid => {
                Some((change.buff_id, change.buff_uid))
            }
            _ => None,
        })
        .collect();
    let halo_uid = grant_uids
        .iter()
        .find_map(|(buff_id, uid)| (*buff_id == 109320111).then_some(*uid))
        .expect("halo uid");
    let entry_grant_uid = grant_uids
        .iter()
        .find_map(|(buff_id, uid)| (*buff_id == 31570012).then_some(*uid))
        .expect("AddBuffToEnter uid");
    assert_eq!(entry_grant_uid, halo_uid + 1);

    let post_entry = managers
        .buff
        .add(&managers.hp, 10, entered_uid, 109320106, 1)
        .expect("normal grant after AddBuffToEnter");
    assert_eq!(post_entry.buff.uid, Some(entry_grant_uid + 2));
}

#[test]
fn add_buff_to_enter_uses_child_uid_without_preceding_halo_and_resumes_normal_step() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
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
                buffs: vec![BuffInfo {
                    buff_id: Some(31280119),
                    uid: Some(1001),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    position: Some(0),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        buff_id: Some(109320106),
                        uid: Some(1102),
                        from_uid: Some(-2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::default();

    let result = run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::EntityEntered {
            target_uid: -2,
            entry: crate::engine::event::payload::EntityEntry::Reserve,
        },
    )
    .unwrap();

    let added = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::BuffAdded(change)
                if change.target_uid == -2 && change.buff_id == 31280111 =>
            {
                Some(change.buff_uid)
            }
            _ => None,
        })
        .expect("31280111 entry grant");
    assert_eq!(added, 1103);

    let post_entry = managers
        .buff
        .add(&managers.hp, 10, -2, 109320106, 1)
        .expect("normal grant after reserve AddBuffToEnter");
    assert_eq!(post_entry.buff.uid, Some(1105));
}

#[test]
fn special_entry_runs_its_enter_fight_passives() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(151401),
                team_type: Some(2),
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
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let summoned =
        crate::engine::fight::defender::Defender::test_monster(151416, -2, 5, 2).unwrap();
    let mut catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        summoned.passive_skill,
        std::iter::empty(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::from_spec(
                BehaviorSpec::new(60056, "SummonSp2"),
                vec![151416],
                vec!["151416".to_owned()],
            ),
            TargetRequest::self_only(),
        )],
    });

    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SkillRequest {
            source_uid: -1,
            skill_id: 100,
        }
        .into(),
        Default::default(),
    )
    .unwrap();

    let entered_uid = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::EntityEntered { target_uid, .. } => Some(*target_uid),
            _ => None,
        })
        .expect("special entry event");
    assert!(managers.buff.has_buff_id(entered_uid, 11430021));
}

#[test]
fn entry_halos_share_the_event_rule_that_cast_the_summon() {
    let (pool, mut managers, catalog) = entry_halo_summon_fixture(6);
    let trigger = SkillOpTrigger::Event(BattleEvent::Kind(
        crate::engine::event::kind::EventKind::RoundEndEntitySettlement,
    ));
    let mut frames = Vec::new();
    let event_rule = push_root(&mut frames, FrameOwner::EventRule, frame_trigger(&trigger));
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Skill(entry_halo_summon()),
        trigger,
        skill_execution: None,
        frame_path: None,
        parent_path: Some(event_rule),
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);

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

    assert!(result.frames[0].items.iter().any(
        |item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::Skill { skill_id: 100, .. }))
    ));
    assert!(result.frames[0].items.iter().any(
        |item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. }))
    ));
}

#[test]
fn entry_halos_stay_in_a_nested_active_skill() {
    let (pool, mut managers, catalog) = entry_halo_summon_fixture(6);
    let mut frames = Vec::new();
    let setup = push_root(
        &mut frames,
        FrameOwner::SetupEntity { owner_uid: -1 },
        FrameTrigger::Setup {
            stage: SetupStage::EnterFight,
            priority: 0,
        },
    );
    let skill = push_child(
        &mut frames,
        &setup,
        FrameOwner::Skill {
            source_uid: -1,
            skill_id: 100,
            card_index: -1,
            target_uid: None,
        },
        FrameTrigger::Active,
    );
    let mut queue = VecDeque::from([QueuedOp {
        op: RuleOp::Skill(entry_halo_summon()),
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: Some(skill),
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }]);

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

    let crate::engine::runtime::record::FrameItem::Child(skill) = &result.frames[0].items[0] else {
        panic!("setup keeps the active summon skill");
    };
    assert!(skill.items.iter().any(
        |item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. }))
    ));
    assert!(!result.frames[0].items.iter().any(
        |item| matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::BuffRule { .. }))
    ));
}
