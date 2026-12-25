use super::*;
use crate::engine::{
    event::{kind::EventKind, subscription::SubscriptionKey},
    skill::{action::ActionEvent, rule::DefinitionKey, subscriber::BuffActSubscriber},
};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

#[test]
fn exact_dodge_argument_domains_are_distinct() {
    assert!(supports_non_ultimate_damage_types(&[1, 2]));
    assert!(!supports_non_ultimate_damage_types(&[1, 2, 3]));
    assert!(!supports_non_ultimate_damage_types(&[]));
    assert!(supports_damage_types(&[1, 2, 3]));
    assert!(!supports_damage_types(&[3]));
    assert!(!supports_damage_types(&[2, 3]));
    assert!(!supports_damage_types(&[1, 4]));
}

#[test]
fn dodge_spec_skill_and_damage_type_dodges_are_not_collapsed() {
    crate::test_support::init_config();
    let entity = |uid, buff_id| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        buffs: vec![BuffInfo {
            uid: Some(uid.unsigned_abs() as i64),
            buff_id: Some(buff_id),
            from_uid: Some(uid),
            count: Some(1),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 710601),
                entity(-2, 3070),
                entity(-3, 3080),
                entity(-4, 90201),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);

    assert!(avoidance(&managers, -1, false, EntityDamageType::Mental).is_some());
    assert!(avoidance(&managers, -1, false, EntityDamageType::Reality).is_some());
    assert!(avoidance(&managers, -1, true, EntityDamageType::Reality).is_none());
    assert!(avoidance(&managers, -1, false, EntityDamageType::Unknown).is_none());
    assert!(avoidance(&managers, -2, false, EntityDamageType::Reality).is_some());
    assert!(avoidance(&managers, -2, false, EntityDamageType::Mental).is_none());
    assert!(avoidance(&managers, -2, true, EntityDamageType::Reality).is_none());
    assert!(avoidance(&managers, -3, false, EntityDamageType::Mental).is_some());
    assert!(avoidance(&managers, -4, true, EntityDamageType::Reality).is_some());
}

#[test]
fn riot_and_roll_dodges_non_card_non_ultimate_attack_and_not_ultimate() {
    use crate::engine::{
        runtime::{determinism::RoundDeterminism, drain},
        skill::{
            action::{SkillInvocation, SkillRequest, SkillTarget},
            target::{TargetContext, TargetPool},
        },
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                model_id: Some(3003),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    defense: Some(500),
                    mdefense: Some(500),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(200),
                    buff_id: Some(710601),
                    duration: Some(1),
                    from_uid: Some(-3),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-5),
                model_id: Some(117371020),
                entity_type: Some(2),
                team_type: Some(2),
                current_hp: Some(50_000),
                attr: Some(HeroAttribute {
                    hp: Some(50_000),
                    attack: Some(2_000),
                    defense: Some(500),
                    mdefense: Some(500),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = crate::engine::skill::effect::catalog::global();
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        current_round: 4,
        ..Default::default()
    };

    assert_eq!(pool.skill_slot(&managers, -5, 117371023), -1);
    let mut non_card_attack: SkillInvocation = SkillRequest {
        source_uid: -5,
        skill_id: 117371023,
    }
    .into();
    non_card_attack.target = SkillTarget::Explicit(-2);
    let result = drain::run(
        &mut managers,
        &pool,
        catalog,
        &mut determinism,
        context,
        [RuleOp::Skill(non_card_attack)],
    )
    .unwrap();
    assert_eq!(managers.hp.current(-2), 10_000);
    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::AttackAvoided {
            source_uid: -5,
            target_uid: -2,
        }
    )));

    let mut ultimate_attack: SkillInvocation = SkillRequest {
        source_uid: -5,
        skill_id: 117371035,
    }
    .into();
    ultimate_attack.target = SkillTarget::Explicit(-2);
    let ult_result = drain::run(
        &mut managers,
        &pool,
        catalog,
        &mut determinism,
        context,
        [RuleOp::Skill(ultimate_attack)],
    )
    .unwrap();
    assert!(managers.hp.current(-2) < 10_000);
    assert!(!ult_result.events.iter().any(|event| matches!(
        event,
        BattleEvent::AttackAvoided {
            source_uid: -5,
            target_uid: -2,
        }
    )));
}

#[test]
fn ignore_dodge_is_owned_by_the_attacker_buff() {
    crate::test_support::init_config();
    let managers = BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30860141),
                    from_uid: Some(10),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    assert!(ignored(&managers, 10));
    assert!(!ignored(&managers, 11));
}

#[test]
fn exact_dodge_acts_keep_distinct_wire_markers() {
    let feature = |act_id, act_type: &str| ActiveBuffFeature {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30,
        amount: 1,
        team_type: 1,
        owner_alive: true,
        act_type: act_type.to_owned(),
        effect_time: 207,
        effect_condition: 0,
        raw: format!("{act_id}#1#2"),
        values: vec![act_id, 1, 2],
    };

    assert_eq!(
        marker_effect_type(&feature(505, "DodgeSpecSkill")),
        Some(sonettobuf::effect_type_enum::EffectType::Dodgespecskill as i32)
    );
    assert_eq!(
        marker_effect_type(&feature(507, "DodgeSpecSkill2")),
        Some(sonettobuf::effect_type_enum::EffectType::Dodgespecskill2 as i32)
    );
}

#[test]
fn temporary_dodge_expires_when_its_owner_starts_an_active_skill() {
    use crate::engine::{
        event::payload::SkillEffectStartedEvent,
        skill::{
            action::{SkillActionEvent, SkillPhase},
            buff_act::{BuffActFrameOwner, BuffActFrameScope},
        },
    };

    let managers = BattleManagers::default();
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 11,
        buff_uid: 20,
        buff_id: 710601,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::SkillEffectStarted,
            DefinitionKey::new(505, "DodgeSpecSkill"),
        ),
        act_type: "DodgeSpecSkill".to_owned(),
        effect_time: 207,
        effect_condition: 0,
        args: vec![1, 2],
        raw: "505#1#2".to_owned(),
    };
    let started = |source_uid, target_uid, skill_id, phase| {
        BattleEvent::SkillEffectStarted(SkillEffectStartedEvent {
            action: Box::new(SkillActionEvent {
                attack_afflatus: Default::default(),
                trigger: Default::default(),
                source_uid,
                card_index: 0,
                skill_id,
                target_uid,
                target_uids: vec![target_uid],
                attacked_target_uids: Vec::new(),
                phase,
                skill_slot: 0,
                is_attack: true,
                rank: 1,
                skill_type: 1,
                effect_tag: 0,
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
                buff_additions: Box::new([]),
            }),
            hand_settlement: None,
        })
    };

    assert!(
        rule_ops(
            &managers,
            &subscriber,
            &BattleEvent::AllyAction(ActionEvent {
                source_uid: 10,
                ..Default::default()
            })
        )
        .unwrap()
        .is_empty()
    );
    assert!(
        rule_ops(
            &managers,
            &subscriber,
            &started(11, -5, 30250122, SkillPhase::Immediate)
        )
        .unwrap()
        .is_empty()
    );
    assert!(
        rule_ops(
            &managers,
            &subscriber,
            &started(10, -5, 30250122, SkillPhase::AfterHit)
        )
        .unwrap()
        .is_empty()
    );
    assert!(matches!(
        rule_ops(
            &managers,
            &subscriber,
            &started(10, -5, 30250122, SkillPhase::Immediate)
        )
        .unwrap()
        .as_slice(),
        [scoped]
            if scoped.scope == BuffActFrameScope::ActionFrame
                && scoped.frame_owner
                    == BuffActFrameOwner::SkillActionEffect {
                        source_uid: 10,
                        target_uid: -5,
                        skill_id: 30250122,
                    }
                && matches!(
                    &scoped.op,
                    RuleOp::Command(BattleCommand::Buff(
                        crate::engine::manager::buff::BuffCommand::ExpireAction(remove)
                    )) if remove.target_uid == 10
                        && remove.selector
                            == crate::engine::manager::buff::BuffRemoveSelector::Uid(20)
                )
    ));
}

#[test]
fn riot_and_roll_survives_granting_cast_and_dispels_at_next_skill_start() {
    use crate::engine::{
        fight::versions::WireProfile,
        packet::timeline::project,
        runtime::{
            determinism::RoundDeterminism,
            drain,
            record::{FrameItem, FrameOwner},
        },
        skill::{
            action::{SkillInvocation, SkillRequest, SkillTarget},
            effect::SkillEffectCatalog,
            target::{TargetContext, TargetPool},
        },
    };
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-3),
                model_id: Some(3025),
                team_type: Some(1),
                current_hp: Some(10_000),
                ex_point: Some(5),
                ex_skill: Some(30250131),
                skill_group2: vec![30250122],
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    defense: Some(500),
                    mdefense: Some(500),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-5),
                model_id: Some(117371010),
                team_type: Some(2),
                current_hp: Some(50_000),
                attr: Some(HeroAttribute {
                    hp: Some(50_000),
                    attack: Some(500),
                    defense: Some(500),
                    mdefense: Some(500),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        current_round: 1,
        ..Default::default()
    };

    let mut grant_cast: SkillInvocation = SkillRequest {
        source_uid: -3,
        skill_id: 30250131,
    }
    .into();
    grant_cast.target = SkillTarget::Explicit(-5);
    drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        [RuleOp::Skill(grant_cast)],
    )
    .unwrap();
    assert!(
        managers.buff.has_buff_id(-3, 710601),
        "granting cast must not dispel 710601 from the caster"
    );

    let mut next_cast: SkillInvocation = SkillRequest {
        source_uid: -3,
        skill_id: 30250122,
    }
    .into();
    next_cast.target = SkillTarget::Explicit(-5);
    let result = drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        [RuleOp::Skill(next_cast)],
    )
    .unwrap();
    assert!(
        !managers.buff.has_buff_id(-3, 710601),
        "subsequent active skill must dispel 710601"
    );

    let skill_frame = result
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::Skill {
                    skill_id: 30250122,
                    ..
                }
            )
        })
        .expect("next cast emits a skill frame");
    let first_child = skill_frame.items.first().expect("skill frame has items");
    assert!(matches!(
        first_child,
        FrameItem::Child(child)
            if child.owner
                == FrameOwner::SkillActionEffect {
                    source_uid: -3,
                    target_uid: -5,
                    skill_id: 30250122,
                }
    ));

    let steps = project(&result.frames, WireProfile::default()).unwrap();
    let first_effect = steps[0].act_effect.first().expect("rendered first effect");
    let nested = first_effect
        .fight_step
        .as_ref()
        .expect("first effect wraps a child fight step");
    assert_eq!(
        nested.act_type,
        Some(sonettobuf::fight_step::ActType::Effect as i32)
    );
    assert_eq!(nested.from_id, Some(-3));
    assert_eq!(nested.to_id, Some(-5));
    assert_eq!(nested.act_id, Some(30250122));
    assert_eq!(
        nested.act_effect[0].effect_type,
        Some(EffectType::Buffdel as i32)
    );
    assert_eq!(
        nested.act_effect[0]
            .buff
            .as_ref()
            .and_then(|buff| buff.buff_id),
        Some(710601)
    );
}

#[test]
fn counted_damage_type_dodge_removes_its_depleted_buff() {
    crate::test_support::init_config();
    let managers = BattleManagers::seeded(&Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(90201),
                    from_uid: Some(-1),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let feature = managers
        .buff
        .active_features(&crate::engine::manager::hp::HpManager::default())
        .into_iter()
        .next()
        .unwrap();

    assert!(matches!(
        trigger_rule_ops(&feature).unwrap().as_slice(),
        [RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult {
            effect_type,
            buff_act_id: 507,
            ..
        })] if *effect_type
            == sonettobuf::effect_type_enum::EffectType::Dodgespecskill2 as i32
    ));
    let subscriber =
        super::super::subscriber_from_feature(feature.clone(), EventKind::BuffFeatureTriggered)
            .unwrap();
    let event = BattleEvent::BuffFeatureTriggered(
        crate::engine::event::payload::BuffFeatureTriggeredEvent {
            action_skill_id: 0,
            owner_uid: -1,
            source_uid: -1,
            target_uid: -1,
            buff_uid: 20,
            buff_id: 90201,
            act_id: 507,
        },
    );
    assert!(matches!(
        rule_ops(&managers, &subscriber, &event).unwrap().as_slice(),
        [scoped]
            if scoped.scope == super::super::BuffActFrameScope::SubscriberFrame
                && scoped.source == super::super::BuffActFrameSource::Applier
                && matches!(
                    &scoped.op,
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeCount(
                        BuffConsume {
                            selector: BuffSelector::Uid(20),
                            amount: 1,
                            depleted: DepletedBuff::Remove,
                            ..
                        }
                    )))
                )
    ));
}

#[test]
fn configured_owner_attack_expiry_is_not_consumed_on_dodge() {
    crate::test_support::init_config();
    let managers = BattleManagers::default();
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 2220010,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::AllyAction,
            DefinitionKey::new(507, "DodgeSpecSkill2"),
        ),
        act_type: "DodgeSpecSkill2".to_owned(),
        effect_time: 207,
        effect_condition: 0,
        args: vec![1, 2],
        raw: "507#1#2".to_owned(),
    };
    let feature = ActiveBuffFeature {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 2220010,
        amount: 1,
        team_type: 1,
        owner_alive: true,
        act_type: "DodgeSpecSkill2".to_owned(),
        effect_time: 207,
        effect_condition: 0,
        raw: "507#1#2".to_owned(),
        values: vec![507, 1, 2],
    };

    assert_eq!(trigger_rule_ops(&feature).unwrap().len(), 1);
    assert!(
        rule_ops(
            &managers,
            &subscriber,
            &BattleEvent::AllyAction(ActionEvent {
                source_uid: 10,
                is_attack: false,
                ..Default::default()
            })
        )
        .unwrap()
        .is_empty()
    );
    assert!(matches!(
        rule_ops(
            &managers,
            &subscriber,
            &BattleEvent::AllyAction(ActionEvent {
                source_uid: 10,
                is_attack: true,
                ..Default::default()
            })
        )
        .unwrap()
        .as_slice(),
        [scoped] if matches!(
            &scoped.op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::ExpireAction(_)))
        )
    ));
}

#[test]
fn counted_damage_type_dodge_is_a_supported_noop_on_owner_action() {
    crate::test_support::init_config();
    let managers = BattleManagers::default();
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 90201,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::AllyAction,
            DefinitionKey::new(507, "DodgeSpecSkill2"),
        ),
        act_type: "DodgeSpecSkill2".to_owned(),
        effect_time: 207,
        effect_condition: 0,
        args: vec![1, 2, 3],
        raw: "507#1#2#3".to_owned(),
    };

    assert!(
        rule_ops(
            &managers,
            &subscriber,
            &BattleEvent::AllyAction(ActionEvent {
                source_uid: 10,
                is_attack: true,
                ..Default::default()
            })
        )
        .unwrap()
        .is_empty()
    );
}
