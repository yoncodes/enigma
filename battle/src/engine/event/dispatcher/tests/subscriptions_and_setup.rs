use super::*;
use crate::engine::{
    event::{bus::EventBus, payload::HitEvent},
    manager::buff::{BuffCommand, CommandOrigin},
    runtime::{determinism::RoundDeterminism, executor::execute_test_rule_op},
    skill::{
        condition::{ParsedCondition, ParsedConditionKind, parse::BuffAddedScope},
        effect::{ParsedBehavior, ParsedSkillEffect, SkillEffectSlot},
        rule::{DefinitionKey, RuleDomain, output::BattleCommand},
        target::TargetRequest,
    },
};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn team_skill_observer_sees_allied_nested_actions() {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1), entity(11, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let subscriber = SkillSubscriber {
        owner_uid: 10,
        skill_id: 1,
        slot_index: Some(0),
        key: crate::engine::event::subscription::SubscriptionKey::at_phase(
            EventKind::SkillAction,
            DefinitionKey::new(1001212, "Assassinate"),
            Some(crate::engine::skill::action::SkillPhase::AfterHit),
        ),
    };
    let action = |source_uid| crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid,
        card_index: 0,
        skill_id: 2,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: crate::engine::skill::action::SkillPhase::AfterHit,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 1,
        assassinate: true,
        ignore_riposte: false,
        damage_amount: 1,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: crate::engine::skill::condition::extra::ExtraSkillKind::Riposte.id(),
        mode: crate::engine::skill::action::SkillExecutionMode::Nested,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    };

    assert!(skill_subscriber_observes_action(
        &pool,
        &subscriber,
        &action(11)
    ));
    assert!(!skill_subscriber_observes_action(
        &pool,
        &subscriber,
        &action(-1)
    ));
}

#[test]
fn opposing_target_observer_matches_targeted_non_attack_debuff_from_opposing_team() {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(11, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2), entity(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let subscriber = SkillSubscriber {
        owner_uid: -1,
        skill_id: 72540408,
        slot_index: Some(0),
        key: crate::engine::event::subscription::SubscriptionKey::at_phase(
            EventKind::SkillAction,
            DefinitionKey::new(85209, "PerBuffTypeCountGroupByTypeId"),
            Some(crate::engine::skill::action::SkillPhase::HitPassives),
        ),
    };
    let debuff_action =
        |source_uid, targets: Vec<i64>| crate::engine::skill::action::SkillActionEvent {
            attack_afflatus: Default::default(),
            trigger: Default::default(),
            source_uid,
            card_index: 1,
            skill_id: 30980121,
            target_uid: targets[0],
            target_uids: targets,
            attacked_target_uids: Vec::new(),
            phase: crate::engine::skill::action::SkillPhase::HitPassives,
            skill_slot: 2,
            is_attack: false,
            rank: 1,
            skill_type: 1,
            effect_tag: 3,
            assassinate: false,
            ignore_riposte: false,
            damage_amount: 0,
            kill_count: 0,
            crit_count: 0,
            guard_break_count: 0,
            additional_moxie: 0,
            extra_skill_kind: 0,
            mode: Default::default(),
            teammate_injury_count: 0,
            teammate_injury_count_not_reset: 0,
            team_injury_count_round: 0,
            card_enchants: Vec::new(),
            buff_additions: Default::default(),
        };

    assert!(skill_subscriber_observes_action(
        &pool,
        &subscriber,
        &debuff_action(11, vec![-2, -1])
    ));
    assert!(!skill_subscriber_observes_action(
        &pool,
        &subscriber,
        &debuff_action(11, vec![-2])
    ));
    assert!(!skill_subscriber_observes_action(
        &pool,
        &subscriber,
        &debuff_action(-2, vec![-1])
    ));
}

#[test]
fn team_actor_buff_act_observes_an_allied_skill_action() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(433011),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 11,
        card_index: 0,
        skill_id: 100,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: crate::engine::skill::action::SkillPhase::AfterHit,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 1,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 1,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: crate::engine::skill::action::SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 1,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });

    let dispatched = dispatch_event(
        &TargetPool::from_fight(&fight),
        &managers,
        &catalog,
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        &event,
    )
    .unwrap();

    let trackers = dispatched
        .buff_acts
        .iter()
        .filter(|(subscriber, _)| {
            subscriber.key.definition == DefinitionKey::new(800, "TeammateInjuryCount")
        })
        .collect::<Vec<_>>();
    let [(subscriber, Ok(Some(ops)))] = trackers.as_slice() else {
        panic!("expected one injury tracker for the allied action");
    };
    assert_eq!(subscriber.owner_uid, 10);
    assert!(matches!(
        ops.as_slice(),
        [buff_act::BuffActRuleOp {
            op: RuleOp::Command(BattleCommand::ActionInjuryAccrual(accrual)),
            ..
        }] if accrual.source_uid == 11
    ));
}

#[test]
fn committed_buff_addition_selects_its_registered_subscriber() {
    crate::test_support::init_config();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(20002, "AddExPoint", vec![1]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 583004,
        type_name: "AccTeamAddBuffCountByBuffId".to_owned(),
        kind: ParsedConditionKind::AccBuffAddedCount {
            buff_ids: vec![101],
            threshold: 1,
            scope: BuffAddedScope::Team,
        },
        raw_args: vec!["101".to_owned(), "1".to_owned()],
    }];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                passive_skill: vec![100],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    execute_test_rule_op(
        &mut managers,
        &mut events,
        crate::engine::skill::rule::output::RuleOp::Command(BattleCommand::Buff(
            BuffCommand::Grant(crate::engine::manager::buff::BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 101,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )),
    )
    .unwrap();
    let event = events.pop().expect("committed buff event");

    let dispatched = dispatch_event(
        &pool,
        &managers,
        &catalog,
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        &event,
    )
    .unwrap();

    assert_eq!(event.kind(), EventKind::BuffAdded);
    assert!(matches!(
        dispatched.skills.as_slice(),
        [(subscriber, RuleOp::Skill(invocation))] if subscriber.skill_id == 100
            && subscriber.key.event == EventKind::BuffAdded
            && invocation.condition_key
                == Some(DefinitionKey::new(583004, "AccTeamAddBuffCountByBuffId"))
    ));
}

#[test]
fn exact_linked_buff_act_emits_a_skill_output() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30880131),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());

    let dispatched = dispatch(
        &TargetPool::from_fight(&fight),
        &managers,
        &catalog,
        EventKind::RoundEnd,
    );

    assert!(matches!(
        dispatched.buff_acts.as_slice(),
        [(
            subscriber,
            Ok(Some(ops))
        )] if subscriber.key.definition == DefinitionKey::new(759, "UseSkillToEnemy")
            && matches!(ops.as_slice(), [buff_act::BuffActRuleOp {
                op: RuleOp::Skill(
                crate::engine::skill::action::SkillInvocation {
                    plan: crate::engine::skill::action::SkillRequest {
                        source_uid: 10,
                        skill_id: 30880171,
                    },
                    ..
                }
            ),
                ..
            }])
    ));
}

#[test]
fn setup_stage_is_not_encoded_as_a_runtime_event() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1),
                passive_skill: vec![31340141],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());

    let dispatched = dispatch_setup(&pool, &managers, &catalog, SetupStage::RoundStart, 1);

    assert!(matches!(
        dispatched.as_slice(),
        [(
            SetupSubscriber {
                owner_uid: 10,
                skill_id: 31340141,
                occurrence: 0,
                enemy_array_side_uid: None,
                slot_index: 1,
                stage: SetupStage::RoundStart,
                priority: 1,
                key: setup_key,
                ..
            },
            RuleOp::Skill(SkillInvocation {
                condition_key: Some(condition_key),
                ..
            }),
        )] if *setup_key == DefinitionKey::new(103, "None")
            && *condition_key == DefinitionKey::new(103, "None")
    ));
}

#[test]
fn compiled_setup_keeps_exact_routes_independent() {
    let subscribers = vec![
        SetupSubscriber {
            owner_uid: 10,
            skill_id: 100,
            passive_source: Default::default(),
            occurrence: 0,
            enemy_array_side_uid: None,
            slot_index: 0,
            stage: SetupStage::EnterFight,
            priority: 0,
            key: DefinitionKey::new(5, "EnterFight"),
        },
        SetupSubscriber {
            owner_uid: 10,
            skill_id: 100,
            passive_source: Default::default(),
            occurrence: 0,
            enemy_array_side_uid: None,
            slot_index: 1,
            stage: SetupStage::EnterFight,
            priority: 0,
            key: DefinitionKey::new(573002, "PerTeamOtherEntityDmgType"),
        },
    ];

    let outputs = compiled_setup_outputs(subscribers);

    assert!(matches!(
        outputs.as_slice(),
        [
            (
                SetupSubscriber { key: first_key, .. },
                RuleOp::Skill(SkillInvocation {
                    condition_key: Some(first_condition),
                    ..
                })
            ),
            (
                SetupSubscriber { key: second_key, .. },
                RuleOp::Skill(SkillInvocation {
                    condition_key: Some(second_condition),
                    ..
                })
            )
        ] if *first_key == DefinitionKey::new(5, "EnterFight")
            && *first_condition == *first_key
            && *second_key == DefinitionKey::new(573002, "PerTeamOtherEntityDmgType")
            && *second_condition == *second_key
    ));
}

#[test]
fn committed_hit_discovers_target_attacked_skill_and_be_attacked_buff_act() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                passive_skill: vec![530000151],
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(530000111),
                        layer: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(30620111),
                        layer: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let event = BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "Damage"),
        },
        source_uid: 10,
        target_uid: -1,
        skill_id: 100,
        amount: 50,
        resolved_damage: 50,
        shield_absorbed: 0,
        is_crit: false,
        career_restraint: false,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        typed_attack: None,
        share_count: 0,
        received_share_count: 0,
        action_receipts: Vec::new(),
        defeat: None,
        assassinate: false,
        ignore_riposte: false,
    });

    let dispatched = dispatch_event(
        &TargetPool::from_fight(&fight),
        &managers,
        &catalog,
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        &event,
    )
    .unwrap();

    assert!(
        dispatched
            .skills
            .iter()
            .any(|(subscriber, _)| subscriber.owner_uid == -1
                && subscriber.skill_id == 530000151
                && subscriber.key.event == EventKind::TargetAttacked)
    );
    assert!(dispatched.buff_acts.iter().any(|(subscriber, ops)| {
        subscriber.owner_uid == -1
            && subscriber.key.event == EventKind::BeAttacked
            && subscriber.key.definition == DefinitionKey::new(926, "ExPointAddByHit")
            && matches!(ops, Ok(Some(ops)) if matches!(
                ops.as_slice(),
                [
                    buff_act::BuffActRuleOp {
                        op: RuleOp::Command(
                            crate::engine::skill::rule::output::BattleCommand::Buff(_)
                        ),
                        ..
                    },
                    buff_act::BuffActRuleOp {
                        op: RuleOp::Command(
                            crate::engine::skill::rule::output::BattleCommand::HitMoxieAward(_)
                        ),
                        ..
                    }
                ]
            ))
    }));
}

#[test]
fn condition_19004_observes_only_direct_buff_additions_and_non_layer_increases() {
    use crate::engine::event::payload::{BuffChangeEvent, BuffExpiry};

    crate::test_support::init_config();
    let condition = ParsedCondition {
        opcode: 19004,
        type_name: "HasBuffId".to_owned(),
        kind: ParsedConditionKind::DirectBuffAdded {
            buff_ids: vec![30860131],
        },
        raw_args: vec!["30860131".to_owned()],
    };
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(60037, "NotifyUpgradeHero", vec![308665]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![condition.clone()];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    passive_skill: vec![100],
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(30860131),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let change = |target_uid, buff_uid, buff_id, before_amount, after_amount| BuffChangeEvent {
        source_uid: 10,
        target_uid,
        buff_uid,
        buff_id,
        before_amount,
        after_amount,
        added_totals: None,
        act_id: 0,
        act_value: 0,
        replaced_fixed_max_hp: None,
        replaced_buff_id: None,
        depleted_by: None,
        expiry: BuffExpiry::None,
    };
    let matches_19004 = |managers: &BattleManagers, event: &BattleEvent| {
        let dispatched = dispatch_event(
            &pool,
            managers,
            &catalog,
            &mut RoundDeterminism::default(),
            event,
        )
        .unwrap()
        .skills
        .iter()
        .any(|(subscriber, _)| {
            subscriber.skill_id == 100
                && subscriber.key.definition == DefinitionKey::new(19004, "HasBuffId")
        });
        if !dispatched {
            return false;
        }
        let mut context = TargetContext {
            direct_buff_addition: match event {
                BattleEvent::BuffAdded(ev) => managers.buff.direct_buff_addition(ev, false),
                BattleEvent::BuffChanged(ev) => managers.buff.direct_buff_addition(ev, true),
                _ => None,
            },
            ..Default::default()
        };
        if let BattleEvent::BuffAdded(ev) | BattleEvent::BuffChanged(ev) = event {
            context.added_buff_id = ev.buff_id;
            context.added_buff_target_uid = ev.target_uid;
        }
        crate::engine::skill::condition::evaluate::condition_matches(
            &condition,
            10,
            &[10],
            Some(managers),
            &pool,
            context,
        )
    };

    // Non-buff events still evaluate HasBuffId presence cleanly when the target holds the buff.
    assert!(
        crate::engine::skill::condition::evaluate::condition_matches(
            &condition,
            10,
            &[10],
            Some(&managers),
            &pool,
            TargetContext::default(),
        )
    );

    // Direct BuffAdded (including includeTypes=11 Loop Chain) and non-layer BuffChanged increase evaluate true for 19004.
    assert!(matches_19004(
        &managers,
        &BattleEvent::BuffAdded(change(10, 500, 31430155, 0, 1))
    ));
    assert!(matches_19004(
        &managers,
        &BattleEvent::BuffChanged(change(10, 501, 90071, 10, 15))
    ));

    // Layer decrease (Dynamo 20 -> 5) and includeTypes=11 layer refresh (Loop Chain 1 -> 2) evaluate false for 19004.
    assert!(!matches_19004(
        &managers,
        &BattleEvent::BuffChanged(change(10, 501, 90071, 20, 5))
    ));
    assert!(!matches_19004(
        &managers,
        &BattleEvent::BuffChanged(change(10, 500, 31430155, 1, 2))
    ));

    // Halo carrier grant emits carrier BuffAdded (direct -> true) and fanout child BuffAdded (excluded -> false).
    let mut events = EventBus::default();
    execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            crate::engine::manager::buff::BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 109320111,
                amount: Some(1),
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))),
    )
    .unwrap();
    let buff_events = events.drain_kind(EventKind::BuffAdded);
    let carrier_added = buff_events
        .iter()
        .find(|event| {
            matches!(
                event,
                BattleEvent::BuffAdded(ev) if ev.buff_id == 109320111 && ev.target_uid == 10
            )
        })
        .expect("halo carrier BuffAdded event");
    let fanout_added = buff_events
        .iter()
        .find(|event| {
            matches!(
                event,
                BattleEvent::BuffAdded(ev) if ev.buff_id == 109320111 && ev.target_uid == 11
            )
        })
        .expect("halo fanout BuffAdded event");
    assert!(matches_19004(&managers, carrier_added));
    assert!(!matches_19004(&managers, fanout_added));
}

#[test]
fn entity_transformed_orders_entry_passives_by_setup_stage() {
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
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                // Intentionally reverse setup-stage order:
                // 119401150 (55, EnterBattleStatic), 119401151 (5, EnterFight), 70018 (5021, BattleStart).
                passive_skill: vec![119401150, 119401151, 70018],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let event = BattleEvent::EntityTransformed {
        target_uid: -2,
        entry: crate::engine::event::payload::TransformEntry::Sibling,
    };

    let dispatched = dispatch_event(
        &TargetPool::from_fight(&fight),
        &managers,
        &catalog,
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        &event,
    )
    .unwrap();

    let skill_ids: Vec<i32> = dispatched
        .skills
        .iter()
        .map(|(subscriber, _)| subscriber.skill_id)
        .collect();
    assert_eq!(skill_ids, vec![70018, 119401151, 119401150]);
}

#[test]
fn reserve_and_wave_entry_order_all_slots_by_stage_preserving_peers() {
    use crate::engine::{
        event::{payload::EntityEntry, subscription::SubscriptionKey},
        skill::condition::registry::{BATTLE_START_KEY, ENTER_FIGHT_KEY},
    };
    let db = crate::test_support::game_data();
    let fight = Fight {
        version: Some(7),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    for (entry, activation) in [
        (EntityEntry::Reserve, EventKind::ReserveEntry),
        (EntityEntry::Wave, EventKind::WaveEntry),
    ] {
        let slot = |skill_id, index, event, key| SkillSubscriber {
            owner_uid: 10,
            skill_id,
            slot_index: Some(index),
            key: SubscriptionKey::at_phase(event, key, None),
        };
        let enter = slot(1, 0, EventKind::EntityEntered, ENTER_FIGHT_KEY);
        let first = slot(2, 0, activation, BATTLE_START_KEY);
        let second = slot(2, 1, activation, BATTLE_START_KEY);
        let next = slot(3, 0, EventKind::EntityEntered, ENTER_FIGHT_KEY);
        let last = slot(4, 0, activation, BATTLE_START_KEY);
        let mut subscribers = subscriber::EventSubscribers {
            skills: vec![enter, first, second, next, last],
            ..Default::default()
        };
        retain_observing_subscribers(
            &mut subscribers,
            &pool,
            &managers,
            &catalog,
            &RoundDeterminism::default(),
            &BattleEvent::EntityEntered {
                target_uid: 10,
                entry,
            },
        );
        assert_eq!(subscribers.skills, [first, second, last, enter, next]);
    }
}
