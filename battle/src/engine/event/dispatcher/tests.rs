use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    event::{
        bus::EventBus,
        payload::{EntityDiedEvent, HitEvent},
    },
    manager::buff::{BuffCommand, CommandOrigin},
    runtime::{determinism::RoundDeterminism, executor::execute_test_rule_op},
    skill::{
        condition::{ParsedCondition, ParsedConditionKind, parse::BuffAddedScope},
        effect::{ParsedBehavior, ParsedSkillEffect, SkillEffectSlot},
        rule::{DefinitionKey, RuleDomain, output::BattleCommand},
        target::TargetRequest,
    },
};

#[test]
fn reaction_timing_selects_subscribers_before_rule_outputs() {
    let skill = |timing| SkillSubscriber {
        owner_uid: 10,
        skill_id: 100,
        slot_index: Some(0),
        key: crate::engine::event::subscription::SubscriptionKey::new(
            EventKind::SkillAction,
            DefinitionKey::new(1, "StageTest"),
        )
        .with_timing(timing),
    };
    let mut subscribers = subscriber::EventSubscribers {
        skills: vec![
            skill(crate::engine::event::subscription::ReactionTiming::Immediate),
            skill(crate::engine::event::subscription::ReactionTiming::AfterSkill),
            skill(crate::engine::event::subscription::ReactionTiming::AfterHitSkills),
        ],
        buff_acts: Vec::new(),
    };

    retain_reaction_timing(
        &mut subscribers,
        crate::engine::event::subscription::ReactionTiming::AfterSkill,
        &BattleEvent::Kind(EventKind::SkillAction),
        false,
        false,
    );

    assert_eq!(subscribers.skills.len(), 1);
    assert_eq!(
        subscribers.skills[0].key.timing,
        crate::engine::event::subscription::ReactionTiming::AfterSkill
    );
}

#[test]
fn death_reactions_run_subscriber_frames_before_side_frames() {
    let skill = |skill_id, definition| SkillSubscriber {
        owner_uid: -1,
        skill_id,
        slot_index: Some(0),
        key: crate::engine::event::subscription::SubscriptionKey::new(
            EventKind::EntityDied,
            definition,
        ),
    };
    let passes = ordered_subscriber_passes(
        subscriber::EventSubscribers {
            skills: vec![
                skill(1, DefinitionKey::new(8, "Dead")),
                skill(4, DefinitionKey::new(86, "EnemyDead")),
                skill(5, DefinitionKey::new(17, "TeammateDead")),
                skill(2, DefinitionKey::new(648003, "SelfExit")),
                skill(3, DefinitionKey::new(812, "Dead")),
            ],
            buff_acts: Vec::new(),
        },
        &BattleEvent::EntityDied(EntityDiedEvent {
            source_uid: 10,
            target_uid: -1,
        }),
    );

    assert_eq!(
        passes
            .iter()
            .map(|pass| {
                pass.skills
                    .iter()
                    .map(|subscriber| subscriber.skill_id)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>(),
        vec![vec![2], vec![3], vec![1], vec![4, 5]]
    );
}

#[test]
fn heal_resolved_runs_buff_acts_before_skill_reactions() {
    let buff_act = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 100,
        buff_id: 31570001,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: crate::engine::event::subscription::SubscriptionKey::new(
            EventKind::HealResolved,
            DefinitionKey::new(1154, "NarcissusHealToCounter"),
        ),
        act_type: "NarcissusHealToCounter".to_owned(),
        effect_time: 0,
        effect_condition: 0,
        args: Vec::new(),
        raw: String::new(),
    };
    let skill = SkillSubscriber {
        owner_uid: 11,
        skill_id: 6304901,
        slot_index: Some(0),
        key: crate::engine::event::subscription::SubscriptionKey::new(
            EventKind::HealResolved,
            DefinitionKey::new(591, "None"),
        ),
    };
    let passes = ordered_subscriber_passes(
        subscriber::EventSubscribers {
            skills: vec![skill],
            buff_acts: vec![buff_act],
        },
        &BattleEvent::HealResolved(crate::engine::event::payload::HealResolvedEvent {
            source_uid: 10,
            target_uid: 11,
            amount: 1000,
            cast: None,
            from_buff: false,
        }),
    );

    assert_eq!(passes.len(), 2);
    assert!(passes[0].skills.is_empty());
    assert_eq!(passes[0].buff_acts.len(), 1);
    assert_eq!(passes[0].buff_acts[0].key.definition.opcode, 1154);
    assert_eq!(passes[1].skills.len(), 1);
    assert_eq!(passes[1].skills[0].skill_id, 6304901);
    assert!(passes[1].buff_acts.is_empty());
}

#[test]
fn life_threshold_reactions_observe_only_their_own_hp_loss() {
    let subscriber = |owner_uid, condition, slot_index| SkillSubscriber {
        owner_uid,
        skill_id: 109320108,
        slot_index: Some(slot_index),
        key: crate::engine::event::subscription::SubscriptionKey::new(
            EventKind::HpLost,
            DefinitionKey::new(condition, "LifeLess"),
        ),
    };
    let mut subscribers = subscriber::EventSubscribers {
        skills: vec![
            subscriber(-2, 1209, 6),
            subscriber(-2, 1209, 11),
            subscriber(-1, 1209, 6),
            subscriber(-1, 1209, 11),
        ],
        buff_acts: Vec::new(),
    };
    let event = BattleEvent::HpLost {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(30810341, "SkillDamage"),
        },
        source_uid: 10,
        skill_id: 30810341,
        target_uid: -1,
        amount: 30,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        buff_uid: None,
    };

    retain_observing_subscribers(
        &mut subscribers,
        &TargetPool::default(),
        &BattleManagers::default(),
        &SkillEffectCatalog::default(),
        &RoundDeterminism::default(),
        &event,
    );

    assert_eq!(subscribers.skills.len(), 2);
    assert!(subscribers.skills.iter().all(|entry| entry.owner_uid == -1));
}

#[test]
fn shared_hit_delay_is_owned_by_the_subscription_timing() {
    use crate::engine::event::subscription::ReactionTiming;

    let subscriber = |timing| SkillSubscriber {
        owner_uid: 10,
        skill_id: 100,
        slot_index: Some(0),
        key: crate::engine::event::subscription::SubscriptionKey::new(
            EventKind::TargetAttacked,
            DefinitionKey::new(22209, "BeAttacked"),
        )
        .with_timing(timing),
    };
    let hit = |share_count| {
        BattleEvent::Hit(HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(1, "SkillDamage"),
            },
            source_uid: -1,
            target_uid: 10,
            skill_id: 1,
            amount: 100,
            resolved_damage: 100,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: false,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
            typed_attack: None,
            share_count,
            received_share_count: 0,
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        })
    };

    for declared in [
        ReactionTiming::AfterSharedHit,
        ReactionTiming::ReleasedTargetHit,
    ] {
        let subscribers = subscriber::EventSubscribers {
            skills: vec![subscriber(declared)],
            buff_acts: Vec::new(),
        };
        let mut normal = subscribers.clone();
        retain_reaction_timing(&mut normal, ReactionTiming::Immediate, &hit(0), true, false);
        assert_eq!(normal.skills.len(), 1);

        let mut immediate_shared = subscribers.clone();
        retain_reaction_timing(
            &mut immediate_shared,
            ReactionTiming::Immediate,
            &hit(3),
            true,
            false,
        );
        assert!(immediate_shared.skills.is_empty());

        let mut shared = subscribers;
        retain_reaction_timing(
            &mut shared,
            ReactionTiming::AfterSharedHit,
            &hit(3),
            true,
            false,
        );
        assert_eq!(shared.skills.len(), 1);
    }
}

#[test]
fn buff_act_subscription_selects_declared_reaction_timing_before_rule_outputs() {
    let subscriber = |opcode, type_name: &'static str| BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: i64::from(opcode),
        buff_id: opcode,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: crate::engine::event::subscription::SubscriptionKey::new(
            EventKind::SkillAction,
            DefinitionKey::new(opcode, type_name),
        )
        .with_timing(crate::engine::skill::buff_act::registry::reaction_timing(
            opcode, type_name,
        )),
        act_type: type_name.to_owned(),
        effect_time: 0,
        effect_condition: 0,
        args: Vec::new(),
        raw: String::new(),
    };
    let buff_acts = vec![
        subscriber(800, "TeammateInjuryCount"),
        subscriber(1023, "LostHpAddExtraBloodPoolValue"),
        subscriber(302, "BeatBack"),
        subscriber(870, "Shell"),
        subscriber(871, "ShellDebuff"),
    ];
    for (timing, expected) in [
        (
            crate::engine::event::subscription::ReactionTiming::Immediate,
            DefinitionKey::new(800, "TeammateInjuryCount"),
        ),
        (
            crate::engine::event::subscription::ReactionTiming::AfterSettlement,
            DefinitionKey::new(1023, "LostHpAddExtraBloodPoolValue"),
        ),
        (
            crate::engine::event::subscription::ReactionTiming::AfterAction,
            DefinitionKey::new(302, "BeatBack"),
        ),
        (
            crate::engine::event::subscription::ReactionTiming::AfterHitShell,
            DefinitionKey::new(870, "Shell"),
        ),
        (
            crate::engine::event::subscription::ReactionTiming::BeforeAfterHitObservers,
            DefinitionKey::new(871, "ShellDebuff"),
        ),
    ] {
        let mut subscribers = subscriber::EventSubscribers {
            skills: Vec::new(),
            buff_acts: buff_acts.clone(),
        };

        retain_reaction_timing(
            &mut subscribers,
            timing,
            &BattleEvent::Kind(EventKind::SkillAction),
            false,
            false,
        );

        assert_eq!(
            subscribers
                .buff_acts
                .iter()
                .map(|subscriber| subscriber.key.definition)
                .collect::<Vec<_>>(),
            vec![expected]
        );
    }
}

#[test]
fn completed_action_routes_same_and_opposing_team_thresholds_separately() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![30660191],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.eureka.add_max(10, 1, 5);
    managers.eureka.set(10, 1, 5);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let dispatch_action = |source_uid| {
        dispatch_event(
            &pool,
            &managers,
            &catalog,
            &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
            &BattleEvent::AllyAction(crate::engine::skill::action::ActionEvent {
                source_uid,
                ..Default::default()
            }),
        )
        .unwrap()
    };

    let allied = dispatch_action(10);
    assert!(matches!(
        allied.skills.as_slice(),
        [(subscriber, _)]
            if subscriber.key.definition
                == DefinitionKey::new(180212999, "PowerCompare")
    ));

    let opposing = dispatch_action(-1);
    assert!(matches!(
        opposing.skills.as_slice(),
        [(subscriber, _)]
            if subscriber.key.definition
                == DefinitionKey::new(180213999, "PowerCompare")
    ));
}

#[test]
fn derived_skill_cast_does_not_require_a_skill_action_phase() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            assist_boss: Some(FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(999_999),
                passive_skill: vec![12_720_012],
                ..Default::default()
            }),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: -1,
        card_index: 0,
        skill_id: 370_001_002,
        target_uid: -2,
        target_uids: vec![-2],
        attacked_target_uids: vec![-2],
        phase: crate::engine::skill::action::SkillPhase::HitPassives,
        skill_slot: -1,
        is_attack: true,
        rank: 1,
        skill_type: 0,
        effect_tag: 2,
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
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });

    let dispatched = dispatch_event(
        &pool,
        &managers,
        &catalog,
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        &event,
    )
    .unwrap();

    assert!(dispatched.skills.iter().any(|(subscriber, _)| {
        subscriber.owner_uid == -1 && subscriber.skill_id == 12_720_012
    }));
}

#[test]
fn ally_attacked_observer_uses_primary_hit_targets_once_per_action() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11), entity(12)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let subscriber = |owner_uid| SkillSubscriber {
        owner_uid,
        skill_id: 1,
        slot_index: Some(0),
        key: crate::engine::event::subscription::SubscriptionKey::at_phase(
            EventKind::SkillAction,
            DefinitionKey::new(22213, "BeAttacked"),
            Some(crate::engine::skill::action::SkillPhase::AfterHit),
        ),
    };
    let mut action = crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: -1,
        card_index: 0,
        skill_id: 2,
        target_uid: 10,
        target_uids: vec![10, 11],
        attacked_target_uids: vec![10, 11],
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
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    };

    assert!(skill_subscriber_observes_action(
        &pool,
        &subscriber(12),
        &action
    ));
    assert!(skill_subscriber_observes_action(
        &pool,
        &subscriber(10),
        &action
    ));
    assert!(!skill_subscriber_observes_action(
        &pool,
        &subscriber(-1),
        &action
    ));

    action.attacked_target_uids = vec![10];
    assert!(skill_subscriber_observes_action(
        &pool,
        &subscriber(10),
        &action
    ));
}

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
