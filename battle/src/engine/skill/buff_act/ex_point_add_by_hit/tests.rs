use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use crate::engine::{
    event::{bus::EventBus, kind::EventKind, payload::HitEvent, subscription::SubscriptionKey},
    manager::BattleManagers,
    runtime::{change::BattleChange, executor::execute_test_rule_op},
    skill::{
        effect::SkillEffectCatalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
    },
};

use super::*;

#[test]
fn avoided_attack_spends_passion_drain_without_a_hit() {
    use crate::engine::{
        fight::defender::Defender,
        manager::hp::DamageEffectKind,
        runtime::{determinism::RoundDeterminism, drain, executor::RuleOutcome},
        skill::{
            action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
            target::{TargetContext, TargetPool},
        },
    };

    crate::test_support::init_config();
    let attacker = Defender::test_monster(100109, 10, 1, 1).unwrap();
    let mut defender = Defender::test_monster(100108, -1, 1, 2).unwrap();
    defender.buffs.extend([
        BuffInfo {
            uid: Some(21),
            buff_id: Some(90201),
            from_uid: Some(-1),
            count: Some(1),
            ..Default::default()
        },
        BuffInfo {
            uid: Some(22),
            buff_id: Some(30620111),
            from_uid: Some(10),
            layer: Some(1),
            ..Default::default()
        },
    ]);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let hp = managers.hp.current(-1);
    let invocation = SkillInvocation {
        mode: SkillExecutionMode::Active,
        target: SkillTarget::Explicit(-1),
        ..SkillRequest {
            source_uid: 10,
            skill_id: 30230112,
        }
        .into()
    };
    let result = drain::run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let miss = result.outcomes.iter().position(|outcome| match outcome {
        RuleOutcome::HpBatch(batch) => batch.iter().any(|execution| {
            execution
                .changes
                .damage
                .is_some_and(|record| record.effect_kind == DamageEffectKind::Avoided)
        }),
        _ => false,
    });
    let award = result
        .outcomes
        .iter()
        .position(|outcome| matches!(outcome, RuleOutcome::HitMoxieAward(..)));
    assert!(matches!((miss, award), (Some(miss), Some(award)) if miss < award));
    assert_eq!(managers.hp.current(-1), hp);
    assert_eq!(managers.ex_point.get(10), 1);
    assert!(managers.buff.snapshot(-1, 22).is_none());
    assert!(
        !result
            .events
            .iter()
            .any(|event| matches!(event, BattleEvent::Hit(_)))
    );
}

#[test]
fn hit_event_emits_manager_commands_with_exact_origin() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: [10, 11]
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30620111),
                    from_uid: Some(10),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: -1,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30620111,
        team_type: 2,
        owner_alive: true,
        amount: 2,
        key: SubscriptionKey::new(
            EventKind::BeAttacked,
            crate::engine::skill::rule::DefinitionKey::new(926, "ExPointAddByHit"),
        ),
        act_type: "ExPointAddByHit".to_owned(),
        effect_time: 209,
        effect_condition: 0,
        args: vec![1],
        raw: "926#1".to_owned(),
    };
    let event = BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "Damage"),
        },
        source_uid: 11,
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

    assert!(super::super::registry::has_destination(
        926,
        "ExPointAddByHit",
        &[1]
    ));
    let scoped = super::super::rule_ops(
        &managers,
        &crate::engine::skill::target::TargetPool::from_fight(&fight),
        &SkillEffectCatalog::default(),
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        &subscriber,
        Some(&event),
    )
    .unwrap();
    assert!(
        scoped
            .iter()
            .all(|entry| { entry.source == super::super::BuffActFrameSource::Applier })
    );
    let mut events = EventBus::default();
    let settle = |managers: &mut BattleManagers, events: &mut EventBus| {
        rule_ops(managers, &subscriber, &event)
            .unwrap()
            .into_iter()
            .flat_map(|op| {
                execute_test_rule_op(managers, events, op)
                    .unwrap()
                    .changes()
            })
            .collect::<Vec<_>>()
    };
    let changes = settle(&mut managers, &mut events);
    assert!(matches!(
        changes.as_slice(),
        [
            BattleChange::Buff(_),
            BattleChange::BuffFeatureMarker(marker),
            BattleChange::ExPoint(ExPointChanges::Value { change, .. }),
        ] if marker.target_uid == 11 && marker.buff_act_id == 926
            && change.applied_delta == 1
    ));

    assert_eq!(managers.buff.snapshot(-1, 20).unwrap().layer, Some(1));
    assert_eq!(managers.ex_point.get(10), 0);
    assert_eq!(managers.ex_point.get(11), 1);
    let mut finished = managers.clone();
    for op in rule_ops(&finished, &subscriber, &event).unwrap() {
        execute_test_rule_op(&mut finished, &mut events, op).unwrap();
    }
    assert!(finished.buff.snapshot(-1, 20).is_none());
    assert_eq!(finished.ex_point.get(11), 2);

    let mut capped = managers.clone();
    capped.ex_point.set(11, 11, 5, 0);
    let changes = settle(&mut capped, &mut events);
    assert!(
        !changes
            .iter()
            .any(|change| matches!(change, BattleChange::BuffFeatureMarker(_)))
    );
    assert!(capped.buff.snapshot(-1, 20).is_none());
    assert_eq!(capped.ex_point.get(11), 5);
    assert!(matches!(
        events.drain_kind(EventKind::ExPointOverflow).as_slice(),
        [BattleEvent::ExPointOverflow(change)] if change.target_uid == 11 && change.overflow == 1
    ));

    managers.hp.lose(-1, 100, 0, None);
    let dead_holder =
        crate::engine::skill::subscriber::for_active_buffs(&managers, EventKind::BeAttacked)
            .into_iter()
            .find(|subscriber| subscriber.buff_uid == 20)
            .unwrap();
    assert!(!dead_holder.owner_alive);
    assert!(
        rule_ops(&managers, &dead_holder, &event)
            .unwrap()
            .is_empty()
    );
    assert_eq!(managers.buff.snapshot(-1, 20).unwrap().layer, Some(1));
    assert_eq!(managers.ex_point.get(11), 1);
}

#[test]
fn hit_runs_passion_drain_after_be_attacked_passive() {
    use crate::engine::{
        fight::defender::Defender,
        runtime::{determinism::RoundDeterminism, drain, executor::RuleOutcome},
        skill::{
            action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
            target::{TargetContext, TargetPool},
        },
    };

    crate::test_support::init_config();
    let attacker = Defender::test_monster(100109, 10, 1, 1).unwrap();
    let mut defender = Defender::test_monster(100108, -1, 1, 2).unwrap();
    defender.current_hp = Some(100_000);
    if let Some(attr) = defender.attr.as_mut() {
        attr.hp = Some(100_000);
    }
    defender.passive_skill.push(109390013);
    defender.buffs.push(BuffInfo {
        uid: Some(22),
        buff_id: Some(30620111),
        from_uid: Some(10),
        layer: Some(1),
        ..Default::default()
    });
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let invocation = SkillInvocation {
        mode: SkillExecutionMode::Active,
        target: SkillTarget::Explicit(-1),
        ..SkillRequest {
            source_uid: 10,
            skill_id: 30230112,
        }
        .into()
    };
    let result = drain::run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let corrode = result.outcomes.iter().position(|outcome| match outcome {
        RuleOutcome::Buff(change) => change
            .change
            .added
            .as_ref()
            .is_some_and(|added| added.buff.buff_id == Some(420404)),
        _ => false,
    });
    let award = result
        .outcomes
        .iter()
        .position(|outcome| matches!(outcome, RuleOutcome::HitMoxieAward(..)));
    assert!(matches!((corrode, award), (Some(corrode), Some(award)) if corrode < award));
    assert_eq!(managers.ex_point.get(10), 1);
    assert!(managers.buff.snapshot(-1, 22).is_none());
}

#[test]
fn non_entity_hit_source_zero_skips_passion_drain_without_consuming() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30620111),
                    from_uid: Some(10),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: -1,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30620111,
        team_type: 2,
        owner_alive: true,
        amount: 2,
        key: SubscriptionKey::new(
            EventKind::BeAttacked,
            DefinitionKey::new(926, "ExPointAddByHit"),
        ),
        act_type: "ExPointAddByHit".to_owned(),
        effect_time: 209,
        effect_condition: 0,
        args: vec![1],
        raw: "926#1".to_owned(),
    };
    let event = BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(30014, "OriginDamage"),
        },
        source_uid: 0,
        target_uid: -1,
        skill_id: 104331022,
        amount: 50,
        resolved_damage: 50,
        shield_absorbed: 0,
        is_crit: false,
        career_restraint: false,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::SkillEffect,
        typed_attack: None,
        share_count: 0,
        received_share_count: 0,
        action_receipts: Vec::new(),
        defeat: None,
        assassinate: false,
        ignore_riposte: false,
    });

    assert!(rule_ops(&managers, &subscriber, &event).unwrap().is_empty());
    assert_eq!(managers.buff.snapshot(-1, 20).unwrap().layer, Some(2));
}
