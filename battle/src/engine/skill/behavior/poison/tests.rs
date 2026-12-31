use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    manager::BattleManagers,
    runtime::determinism::RoundDeterminism,
    skill::{action::SkillModifiers, target::TargetContext},
};

#[test]
fn catapult_grants_initial_instances_then_bounces() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2]
                .into_iter()
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(2),
                    current_hp: Some(100),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let catalog = crate::engine::skill::effect::SkillEffectCatalog::from_roots(
        config::configs::get(),
        [30980112],
        [],
    );
    let slot = &catalog.get(30980112).unwrap().slots[0];
    assert_eq!(
        slot.active_phases().unwrap(),
        [crate::engine::skill::action::SkillPhase::AfterDamage]
    );

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 30980112,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &slot.behavior,
    )
    .unwrap();

    let recipients = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(grant))) => {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(recipients, [-1, -1, -2, -1, -2]);
    let mut events = crate::engine::event::bus::EventBus::default();
    for op in ops {
        crate::engine::runtime::executor::execute_test_rule_op(&mut managers, &mut events, op)
            .unwrap();
    }
    assert_eq!(managers.buff.buff_id_amount(-1, 30980111), 3);
    assert_eq!(managers.buff.buff_id_amount(-2, 30980111), 2);

    let conversion = ParsedBehavior::new(60110, "PoisonConvertToTargetBuff", vec![1, 31040013]);
    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 2,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &conversion,
    )
    .unwrap();
    for op in ops {
        crate::engine::runtime::executor::execute_test_rule_op(&mut managers, &mut events, op)
            .unwrap();
    }
    assert_eq!(
        managers.buff.buff_act_amount(
            -1,
            crate::engine::skill::buff_act::registry::BuffActKind::Poison
        ),
        2
    );
    assert_eq!(managers.buff.buff_id_amount(-1, 31040013), 1);
}

#[test]
fn powerful_poison_conversion_removes_distinct_instances_before_aggregate_grant() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(1_000),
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
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let poison = ParsedBehavior::new(60074, "CatapultBuff", vec![1, 2, 0, 30980111, 1, 3]);
    let mut context = BehaviorOpContext {
        source_uid: 10,
        source_team: 1,
        target_uid: -1,
        active_skill_id: 1,
        transfer_count: 1,
        event: None,
        managers: &managers,
        pool: &pool,
        determinism: &mut determinism,
        modifiers: &mut modifiers,
        target: &mut target,
    };
    let mut events = crate::engine::event::bus::EventBus::default();
    for op in catapult::emit(&mut context, &poison).unwrap() {
        crate::engine::runtime::executor::execute_test_rule_op(&mut managers, &mut events, op)
            .unwrap();
    }
    let mut poison_uids = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid == -1
                && crate::engine::skill::buff_act::is_kind(
                    feature,
                    crate::engine::skill::buff_act::registry::BuffActKind::Poison,
                )
        })
        .map(|feature| feature.buff_uid)
        .collect::<Vec<_>>();
    poison_uids.sort_unstable();

    let conversion = ParsedBehavior::new(
        60284,
        "PoisonConvertToPowerfulPoisonBuff",
        vec![6, 31420003],
    );
    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 2,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &conversion,
    )
    .unwrap();

    assert_eq!(ops.len(), 4);
    for (op, expected_uid) in ops[..3].iter().zip(&poison_uids) {
        assert!(matches!(
            op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveConsumedPoison(
                BuffRemove {
                    target_uid: -1,
                    selector: BuffRemoveSelector::Uid(uid),
                    ..
                }
            ))) if uid == expected_uid
        ));
    }
    assert!(matches!(
        &ops[3],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantConvertedDot {
            grant: BuffGrant {
                target_uid: -1,
                buff_id: 31420003,
                amount: None,
                occurrences: 1,
                ..
            },
            dot_stacks: 3,
        }))
    ));
    events = crate::engine::event::bus::EventBus::default();
    for op in ops {
        crate::engine::runtime::executor::execute_test_rule_op(&mut managers, &mut events, op)
            .unwrap();
    }
    for poison_uid in poison_uids {
        assert!(managers.buff.snapshot(-1, poison_uid).is_none());
    }
    let output_uid = managers.buff.buff_id_uid(-1, 31420003).unwrap();
    let snapshot = managers.buff.snapshot(-1, output_uid).unwrap();
    assert_eq!(snapshot.duration, Some(2));
    assert_eq!(snapshot.layer, Some(0));
    assert_eq!(
        managers.buff.dot_damage_for_owner(-1, 1105, output_uid),
        Some(1_500)
    );
    let second = managers
        .execute_buff(BuffCommand::GrantConvertedDot {
            grant: BuffGrant {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(
                        60284,
                        "PoisonConvertToPowerfulPoisonBuff",
                    ),
                },
                source_uid: 10,
                target_uid: -1,
                buff_id: 31420003,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            },
            dot_stacks: 2,
        })
        .unwrap();
    assert_eq!(second.change.added.unwrap().buff.uid, Some(output_uid + 1));
}

#[test]
fn target_buff_conversion_interleaves_by_duration_and_rate_with_refresh_markers() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(1_000),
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
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let origin = crate::engine::skill::rule::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
    };
    let mut events = crate::engine::event::bus::EventBus::default();
    // Grant 300901412 (dur 2, 30%), 31040005 (dur 2, 20%), and 30980145 (dur 1, 20%).
    for buff_id in [300901412, 31040005, 30980145] {
        crate::engine::runtime::executor::execute_test_rule_op(
            &mut managers,
            &mut events,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: 10,
                target_uid: -1,
                buff_id,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))),
        )
        .unwrap();
    }
    let dur1_uid = managers.buff.buff_id_uid(-1, 30980145).unwrap();
    let dur2_weak_uid = managers.buff.buff_id_uid(-1, 31040005).unwrap();

    let conversion = ParsedBehavior::new(60110, "PoisonConvertToTargetBuff", vec![2, 31040001]);
    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 31040111,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &conversion,
    )
    .unwrap();

    assert_eq!(ops.len(), 4);
    assert!(matches!(
        &ops[0],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveConsumedPoison(
            BuffRemove {
                target_uid: -1,
                selector: BuffRemoveSelector::Uid(uid),
                ..
            }
        ))) if *uid == dur1_uid
    ));
    assert!(matches!(
        &ops[1],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantConverted(
            BuffGrant {
                target_uid: -1,
                buff_id: 31040001,
                amount: Some(1),
                ..
            }
        )))
    ));
    assert!(matches!(
        &ops[2],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveConsumedPoison(
            BuffRemove {
                target_uid: -1,
                selector: BuffRemoveSelector::Uid(uid),
                ..
            }
        ))) if *uid == dur2_weak_uid
    ));
    assert!(matches!(
        &ops[3],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantConverted(
            BuffGrant {
                target_uid: -1,
                buff_id: 31040001,
                amount: Some(1),
                ..
            }
        )))
    ));

    let mut deadly_markers = 0;
    for op in ops {
        let outcome =
            crate::engine::runtime::executor::execute_test_rule_op(&mut managers, &mut events, op)
                .unwrap();
        if let crate::engine::runtime::executor::RuleOutcome::Buff(changes) = outcome {
            for removed in &changes.change.removed {
                assert_eq!(removed.config_effect, 0);
                assert_eq!(removed.buff.duration, Some(0));
            }
            if let Some(added) = &changes.change.added {
                deadly_markers += added
                    .markers
                    .iter()
                    .filter(|marker| {
                        marker.effect_type
                            == sonettobuf::effect_type_enum::EffectType::Deadlypoison as i32
                    })
                    .count();
            }
            deadly_markers += changes
                .refresh_wire
                .iter()
                .flat_map(|wire| &wire.markers)
                .filter(|marker| {
                    marker.effect_type
                        == sonettobuf::effect_type_enum::EffectType::Deadlypoison as i32
                })
                .count();
        }
    }
    assert_eq!(deadly_markers, 2);
    assert_eq!(managers.buff.buff_id_amount(-1, 31040001), 2);
    assert!(managers.buff.buff_id_uid(-1, 300901412).is_some());
}

#[test]
fn consume_poison_settle_deadly_poison_prioritizes_duration_and_rate() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(1_000),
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
                current_hp: Some(10_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let origin = crate::engine::skill::rule::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
    };
    let mut events = crate::engine::event::bus::EventBus::default();
    // Active Hag's Bane plus 300901412 (dur 2, 30%), 31040005 (dur 2, 20%), 30980145 (dur 1, 20%).
    for buff_id in [31040001, 300901412, 31040005, 30980145] {
        crate::engine::runtime::executor::execute_test_rule_op(
            &mut managers,
            &mut events,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: 10,
                target_uid: -1,
                buff_id,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))),
        )
        .unwrap();
    }
    let dur1_uid = managers.buff.buff_id_uid(-1, 30980145).unwrap();
    let dur2_weak_uid = managers.buff.buff_id_uid(-1, 31040005).unwrap();

    let consume = ParsedBehavior::new(60111, "ConsumePoisonSettleDeadlyPoison", vec![2]);
    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 31040121,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &consume,
    )
    .unwrap();

    assert!(matches!(
        &ops[0],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveConsumedPoison(
            BuffRemove {
                target_uid: -1,
                selector: BuffRemoveSelector::Uid(uid),
                ..
            }
        ))) if *uid == dur1_uid
    ));
    assert!(matches!(
        &ops[1],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveConsumedPoison(
            BuffRemove {
                target_uid: -1,
                selector: BuffRemoveSelector::Uid(uid),
                ..
            }
        ))) if *uid == dur2_weak_uid
    ));
}

#[test]
fn powerful_poison_conversion_prioritizes_lower_rate_before_shorter_duration() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(sonettobuf::HeroAttribute {
                    attack: Some(1_000),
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
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let origin = crate::engine::skill::rule::CommandOrigin {
        domain: crate::engine::skill::rule::RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
    };
    let mut events = crate::engine::event::bus::EventBus::default();
    // 31423000 (50%, dur 2), 30091134 (40%, dur 6), 31420000 (40%, dur 2), 300901412 (30%, dur 2).
    for buff_id in [31423000, 30091134, 31420000, 300901412] {
        crate::engine::runtime::executor::execute_test_rule_op(
            &mut managers,
            &mut events,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: 10,
                target_uid: -1,
                buff_id,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))),
        )
        .unwrap();
    }
    let expected = [300901412, 31420000, 30091134, 31423000]
        .into_iter()
        .map(|buff_id| managers.buff.buff_id_uid(-1, buff_id).unwrap())
        .collect::<Vec<_>>();

    let conversion = ParsedBehavior::new(
        60284,
        "PoisonConvertToPowerfulPoisonBuff",
        vec![6, 31420003],
    );
    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 31421131,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &conversion,
    )
    .unwrap();

    let removed_uids = ops[..4]
        .iter()
        .map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveConsumedPoison(
                BuffRemove {
                    target_uid: -1,
                    selector: BuffRemoveSelector::Uid(uid),
                    ..
                },
            ))) => *uid,
            other => panic!("expected RemoveConsumedPoison, got {other:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(removed_uids, expected);
}
