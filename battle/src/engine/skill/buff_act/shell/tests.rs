use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    event::{kind::EventKind, payload::ShellChangeEvent, subscription::SubscriptionKey},
    manager::buff::CommandOrigin,
    skill::rule::{DefinitionKey, RuleDomain},
};

fn subscriber(
    owner_uid: i64,
    source_uid: i64,
    buff_id: i32,
    act_id: i32,
    act_type: &'static str,
    args: Vec<i32>,
) -> BuffActSubscriber {
    BuffActSubscriber {
        owner_uid,
        source_uid,
        buff_uid: 20,
        buff_id,
        team_type: 1,
        owner_alive: true,
        amount: 3,
        key: SubscriptionKey::new(EventKind::BeAttacked, DefinitionKey::new(act_id, act_type)),
        act_type: act_type.to_owned(),
        effect_time: 0,
        effect_condition: 0,
        args,
        raw: String::new(),
    }
}

#[test]
fn shell_pair_comes_from_the_stock_buffs_shell_process_feature() {
    crate::test_support::init_config();
    let catalog = BattleCatalog::try_global().unwrap();

    assert_eq!(deployed_buff_id(31090111), Some(31090112));
    assert_eq!(resolve_deployed_buff_id(catalog, 31090111), Some(31090112));
    assert_eq!(deployed_buff_id(31090113), Some(31090114));
    assert_eq!(
        process_spec(31090118),
        Some(ShellProcessSpec {
            stock_buff_id: 31090117,
            deployed_buff_id: 31090118,
            moxie_chance: 250,
            moxie_delta: 1,
            heal_attr_id: 102,
            heal_rate: 400,
        })
    );
}

#[test]
fn stock_shell_commits_one_deployment_per_received_hit_or_share() {
    use crate::engine::{
        runtime::{
            drain::{BattleAccess, run_action},
            executor::RuleOutcome,
        },
        skill::{
            action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
            effect::SkillEffectCatalog,
            target::TargetContext,
        },
    };

    crate::test_support::init_config();
    let stock = 31090111;
    let deployed = 31090112;
    let entity = |uid, position, buffs| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(100),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    for (skill_id, aim, holders, shared_hits, deployments) in [
        (22301711, 11, &[11][..], 1, 1),
        (22301711, 10, &[10][..], 0, 1),
        (109380001, 11, &[11, 12][..], 2, 3),
    ] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: (10..=13)
                    .map(|uid| {
                        let mut buffs = Vec::new();
                        if uid == 10 {
                            buffs.push(BuffInfo {
                                uid: Some(20),
                                buff_id: Some(stock),
                                from_uid: Some(10),
                                layer: Some(8),
                                ..Default::default()
                            });
                        }
                        if holders.contains(&uid) {
                            buffs.push(BuffInfo {
                                uid: Some(30 + uid),
                                buff_id: Some(31090121),
                                from_uid: Some(10),
                                layer: Some(1),
                                ..Default::default()
                            });
                        }
                        entity(uid, (uid - 9) as i32, buffs)
                    })
                    .collect(),
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, 1, Vec::new())],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], []);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: -1,
            skill_id,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(aim);
        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();
        let shares = result.events.iter().filter(|event| {
            matches!(
                event,
                BattleEvent::DamageShared { recipients, .. }
                    if recipients.iter().any(|recipient| recipient.uid == 10)
            )
        });
        assert_eq!(shares.count(), shared_hits, "skill {skill_id} aim {aim}");
        let shell_events = result.events.iter().filter_map(|event| match event {
            BattleEvent::ShellChanged(change) if change.kind == ShellChangeKind::Deployed => {
                Some(change)
            }
            _ => None,
        });
        assert_eq!(
            shell_events
                .map(|change| (change.source_uid, change.target_uid, change.amount))
                .collect::<Vec<_>>(),
            vec![(10, -1, 1); deployments as usize],
            "skill {skill_id} aim {aim}"
        );
        assert_eq!(managers.buff.buff_id_amount(10, stock), 8 - deployments);
        assert_eq!(managers.buff.buff_id_amount(-1, deployed), deployments);
        for outcome in result.outcomes {
            if let RuleOutcome::Shell(changes) = outcome {
                for change in changes.buffs {
                    assert_eq!(change.origin.key, DefinitionKey::new(870, "Shell"));
                }
            }
        }
    }
}

#[test]
fn stock_shell_deploys_after_a_skill_effect_hit_but_not_after_buff_damage() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31090111),
                    layer: Some(8),
                    ..Default::default()
                }],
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
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let deploys = |damage_from| {
        let event = BattleEvent::Hit(crate::engine::event::payload::HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(109380001, "SkillDamage"),
            },
            source_uid: -1,
            target_uid: 10,
            skill_id: 109380001,
            amount: 20,
            resolved_damage: 20,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: false,
            damage_from,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            action_receipts: Vec::new(),
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        });
        rule_ops(
            &managers,
            &pool,
            &mut RoundDeterminism::default(),
            &subscriber(10, 10, 31090111, 870, "Shell", vec![1]),
            &event,
        )
        .unwrap()
        .len()
    };

    // "After being attacked": an attack's additional skill-effect damage is still the attack.
    assert_eq!(deploys(HurtDamageFromType::SkillEffect), 1);
    assert_eq!(deploys(HurtDamageFromType::Buff), 0);
}

#[test]
fn deployed_shell_retrieves_after_a_skill_effect_hit_but_not_after_buff_damage() {
    crate::test_support::init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let retrieves = |damage_from| {
        let event = BattleEvent::Hit(crate::engine::event::payload::HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(100002, "EzioBigSkillTyp2"),
            },
            source_uid: 10,
            target_uid: -1,
            skill_id: 312301333,
            amount: 20,
            resolved_damage: 20,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: false,
            damage_from,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            action_receipts: Vec::new(),
            defeat: None,
            assassinate: true,
            ignore_riposte: false,
        });
        rule_ops(
            &managers,
            &pool,
            &mut RoundDeterminism::default(),
            &subscriber(-1, 10, 31090112, 871, "ShellDebuff", vec![1]),
            &event,
        )
        .unwrap()
        .len()
    };

    assert_eq!(retrieves(HurtDamageFromType::SkillEffect), 1);
    assert_eq!(retrieves(HurtDamageFromType::Buff), 0);
}

#[test]
fn shell_lock_redeploys_only_retrievals_from_its_carrier() {
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let event = BattleEvent::ShellChanged(ShellChangeEvent {
        kind: ShellChangeKind::Retrieved,
        source_uid: 10,
        target_uid: -1,
        stock_buff_id: 31090111,
        deployed_buff_id: 31090112,
        amount: 3,
        transaction_amount: 3,
        settles_transaction: true,
    });
    let ops = rule_ops(
        &managers,
        &pool,
        &mut RoundDeterminism::default(),
        &subscriber(-1, 10, 31090131, 873, "ShellLock", Vec::new()),
        &event,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Shell(
            ShellCommand::Deploy {
                source_uid: 10,
                target_uid: -1,
                stock_buff_id: 31090111,
                amount: 3,
                ..
            }
        ))]
    ));
}

#[test]
fn deployed_shell_reads_each_configured_extra_action_attribute_per_layer() {
    let feature = crate::engine::manager::buff::ActiveBuffFeature {
        owner_uid: -1,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 31090118,
        amount: 4,
        team_type: 2,
        owner_alive: true,
        act_type: "ShellDebuff".into(),
        effect_time: 0,
        effect_condition: 0,
        raw: "871#1#203#60#205#60".into(),
        values: vec![871, 1, 203, 60, 205, 60],
    };

    assert_eq!(
        extra_action_attribute_delta(&feature, AttrId::CriticalDmg),
        240
    );
    assert_eq!(
        extra_action_attribute_delta(&feature, AttrId::DmgBonus),
        240
    );
    assert_eq!(extra_action_attribute_delta(&feature, AttrId::Attack), 0);
}

#[test]
fn linked_shell_attributes_keep_critical_damage_on_extra_actions() {
    use crate::engine::skill::condition::extra::ExtraSkillKind;

    for kind in [
        0,
        ExtraSkillKind::ExtraAction.id(),
        ExtraSkillKind::FollowUp.id(),
        ExtraSkillKind::Riposte.id(),
    ] {
        assert!(linked_damage_inherits_attribute(kind, AttrId::DmgBonus));
    }
    assert!(linked_damage_inherits_attribute(
        ExtraSkillKind::ExtraAction.id(),
        AttrId::CriticalDmg,
    ));
    for kind in [
        0,
        ExtraSkillKind::FollowUp.id(),
        ExtraSkillKind::Riposte.id(),
    ] {
        assert!(!linked_damage_inherits_attribute(kind, AttrId::CriticalDmg,));
    }
    assert!(!linked_damage_inherits_attribute(
        ExtraSkillKind::ExtraAction.id(),
        AttrId::Attack,
    ));
}

#[test]
fn shell_process_uses_configured_retrieval_total_to_heal_each_living_ally_once() {
    crate::test_support::init_config();
    let entity = |uid, buff: Option<BuffInfo>| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(500),
        attr: Some(HeroAttribute {
            hp: Some(2_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs: buff.into_iter().collect(),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(
                    10,
                    Some(BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31090111),
                        from_uid: Some(10),
                        layer: Some(8),
                        ..Default::default()
                    }),
                ),
                entity(11, None),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let event = BattleEvent::ShellChanged(ShellChangeEvent {
        kind: ShellChangeKind::Retrieved,
        source_uid: 10,
        target_uid: -1,
        stock_buff_id: 31090111,
        deployed_buff_id: 31090112,
        amount: 2,
        transaction_amount: 2,
        settles_transaction: true,
    });
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_indirect_heal_crits([
        ((999, 10, 10), false),
        ((31090112, 10, 10), true),
        ((31090112, 10, 11), false),
    ]);

    let ops = rule_ops(
        &managers,
        &pool,
        &mut determinism,
        &subscriber(
            10,
            10,
            31090111,
            869,
            "ShellProcess",
            vec![31090111, 31090112, 200, 1, 102, 300],
        ),
        &event,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::HpBatch(heals))]
            if matches!(
                heals.as_slice(),
                [
                    crate::engine::manager::hp::HpCommand::Heal(
                        crate::engine::manager::hp::HpHeal {
                            target_uid: 10,
                            kind: crate::engine::manager::hp::HpHealKind::Critical,
                            ..
                        }
                    ),
                    crate::engine::manager::hp::HpCommand::Heal(
                        crate::engine::manager::hp::HpHeal {
                            target_uid: 11,
                            amount: 600,
                            kind: crate::engine::manager::hp::HpHealKind::Normal,
                            ..
                        }
                    )
                ]
            )
    ));
}

#[test]
fn deployed_shell_rolls_the_configured_moxie_gain_from_the_shared_rng() {
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let event = BattleEvent::ShellChanged(ShellChangeEvent {
        kind: ShellChangeKind::Deployed,
        source_uid: 10,
        target_uid: -1,
        stock_buff_id: 31090111,
        deployed_buff_id: 31090112,
        amount: 3,
        transaction_amount: 3,
        settles_transaction: true,
    });
    let process = |owner_uid, buff_id| {
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_permille_rolls([0]);
        rule_ops(
            &managers,
            &pool,
            &mut determinism,
            &subscriber(
                owner_uid,
                10,
                buff_id,
                869,
                "ShellProcess",
                vec![31090111, 31090112, 200, 1, 102, 300],
            ),
            &event,
        )
        .unwrap()
    };

    // A fully deployed stock is removed, so the shells that received the stacks answer.
    assert!(process(10, 31090111).is_empty());
    let ops = process(-1, 31090112);

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::ExPoint(
            crate::engine::manager::ex_point::ExPointCommand::Change(
                crate::engine::manager::ex_point::ExPointChange {
                    target_uid: 10,
                    delta: 1,
                    ..
                }
            )
        ))]
    ));
}

#[test]
fn retrieved_shell_suppresses_zero_amount_heals() {
    crate::test_support::init_config();
    let entity = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        position: Some((uid - 9) as i32),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(
                    10,
                    vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31090111),
                        from_uid: Some(10),
                        layer: Some(8),
                        ..Default::default()
                    }],
                ),
                entity(
                    11,
                    vec![
                        BuffInfo {
                            uid: Some(21),
                            buff_id: Some(70021),
                            duration: Some(2),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(22),
                            buff_id: Some(5112),
                            duration: Some(2),
                            ..Default::default()
                        },
                    ],
                ),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let event = BattleEvent::ShellChanged(ShellChangeEvent {
        kind: ShellChangeKind::Retrieved,
        source_uid: 10,
        target_uid: -1,
        stock_buff_id: 31090111,
        deployed_buff_id: 31090112,
        amount: 2,
        transaction_amount: 2,
        settles_transaction: true,
    });
    let mut determinism = RoundDeterminism::default();
    let ops = rule_ops(
        &managers,
        &pool,
        &mut determinism,
        &subscriber(
            10,
            10,
            31090111,
            869,
            "ShellProcess",
            vec![31090111, 31090112, 200, 1, 102, 300],
        ),
        &event,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::HpBatch(heals))]
            if matches!(
                heals.as_slice(),
                [crate::engine::manager::hp::HpCommand::Heal(
                    crate::engine::manager::hp::HpHeal {
                        target_uid: 10,
                        amount: 600,
                        ..
                    }
                )]
            )
    ));
}

#[test]
fn dodged_attack_retrieves_shell_debuff_for_matching_target() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(30),
                    buff_id: Some(31090112),
                    from_uid: Some(10),
                    layer: Some(4),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let sub = subscriber(
        -1,
        10,
        31090112,
        871,
        "ShellDebuff",
        vec![1, 203, 50, 205, 50],
    );

    let avoided = BattleEvent::AttackAvoided {
        source_uid: 10,
        target_uid: -1,
    };
    let ops = rule_ops(&managers, &pool, &mut determinism, &sub, &avoided).unwrap();
    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Shell(
            ShellCommand::Retrieve {
                source_uid: 10,
                target_uid: -1,
                stock_buff_id: 31090111,
                amount: 1,
                ..
            }
        ))]
    ));

    let other_target = BattleEvent::AttackAvoided {
        source_uid: 10,
        target_uid: -2,
    };
    assert_eq!(
        rule_ops(&managers, &pool, &mut determinism, &sub, &other_target),
        Some(Vec::new())
    );
}
