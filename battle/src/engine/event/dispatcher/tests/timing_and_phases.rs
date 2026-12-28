use super::*;
use crate::engine::{
    event::payload::{EntityDiedEvent, HitEvent},
    manager::buff::CommandOrigin,
    runtime::determinism::RoundDeterminism,
    skill::rule::{DefinitionKey, RuleDomain},
};
use sonettobuf::{Fight, FightEntityInfo, FightTeam};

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
            action_receipts: Vec::new(),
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
fn condition_2081_dispatches_in_additional_damage_phase() {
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
        phase: crate::engine::skill::action::SkillPhase::AdditionalDamage,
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
