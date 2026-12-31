use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        action::SkillModifiers,
        behavior::classify::BehaviorSpec,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn scheduled_poison_settles_hags_bane_in_buff_order_and_preserves_duration_lock() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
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
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let buff_uids =
        [(31420000, None), (31040001, Some(3)), (31040005, None)].map(|(buff_id, amount)| {
            managers
                .execute_buff(BuffCommand::Grant(BuffGrant {
                    origin,
                    source_uid: 10,
                    target_uid: -1,
                    buff_id,
                    amount,
                    occurrences: 1,
                    child_uid_reservations: 0,
                }))
                .unwrap()
                .change
                .added
                .unwrap()
                .buff
                .uid
                .unwrap()
        });
    let pool = TargetPool::from_fight(&fight);
    let mut behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60083, "SettleDotAndCostDotDuration"),
        vec![2, 1, 4000],
        vec!["2".into(), "1".into(), "4000".into()],
    );
    behavior.effect_id = 109350230;
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 109350230,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert_eq!(ops.len(), 4);
    assert_eq!(
        ops.iter()
            .map(|op| match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
                    damage, ..
                })) => damage.amount,
                _ => 0,
            })
            .collect::<Vec<_>>(),
        [1_600, 800, 1_600, 800]
    );
    let first_group = match &ops[0] {
        RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage { merge_group, .. })) => {
            *merge_group
        }
        other => panic!("expected MergedDotDamage, got {other:?}"),
    };
    assert!(ops.iter().all(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
            damage,
            merge_group,
        })) if *merge_group == first_group
            && damage.config_effect == 60083
            && damage.hurt.display_amount.is_none()
            && damage.hurt.damage_from
                == crate::engine::manager::hp::HurtDamageFromType::SkillEffect
            && damage.hurt.skill_id == 109350230
            && damage.hurt.effect_id == 109350230
            && damage.hurt.buff_act_id == 0
            && damage.hurt.buff_uid == 0
            && damage.hurt.hurt_effect_type
                == sonettobuf::effect_type_enum::EffectType::Origindamage as i32
    )));
    for buff_uid in buff_uids {
        assert_eq!(
            managers.buff.snapshot(-1, buff_uid).unwrap().duration,
            Some(2)
        );
    }
    let cast = 30980151;
    let effect = 22100003;
    let mut scheduled = ParsedBehavior::from_spec(
        BehaviorSpec::new(60073, "SettleDotAndCostDotDuration"),
        vec![1, 0, 1000],
        vec!["1".into(), "0".into(), "1000".into()],
    );
    scheduled.effect_id = effect;
    assert!(supports_scheduled(&scheduled));
    let mut ignored_duration = scheduled.clone();
    ignored_duration.args[1] = 1;
    assert!(!supports_scheduled(&ignored_duration));

    for (batch_idx, locked) in [false, true].into_iter().enumerate() {
        if locked {
            managers
                .execute_buff(BuffCommand::Grant(BuffGrant {
                    origin,
                    source_uid: 10,
                    target_uid: -1,
                    buff_id: 30980131,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                }))
                .unwrap();
        }
        let ops = ScheduledHandler::emit_ops(
            BehaviorOpContext {
                source_uid: -1,
                source_team: 2,
                target_uid: -1,
                active_skill_id: cast,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &scheduled,
        )
        .unwrap();

        assert_eq!(ops.len(), 1);
        let result = crate::engine::runtime::drain::run(
            &mut managers,
            &pool,
            &crate::engine::skill::effect::SkillEffectCatalog::default(),
            &mut determinism,
            TargetContext::default(),
            ops,
        )
        .unwrap();
        let hits = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                crate::engine::runtime::executor::RuleOutcome::Hp(execution) => {
                    let change = execution.changes.hp?;
                    Some((
                        change.delta.saturating_abs(),
                        execution.changes.source_uid,
                        change.config_effect,
                        change.hurt_merge_flag,
                        change.hurt?,
                    ))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            hits.iter().map(|(amount, ..)| *amount).collect::<Vec<_>>(),
            [400, if locked { 840 } else { 600 }, 200]
        );
        let expected_merge_flag = (batch_idx + 1) as i32;
        assert!(
            hits.iter()
                .all(|(_, source_uid, config_effect, hurt_merge_flag, hurt)| {
                    *source_uid == 10
                        && *config_effect == 60073
                        && *hurt_merge_flag == expected_merge_flag
                        && hurt.from_uid == 10
                        && hurt.skill_id == cast
                        && hurt.effect_id == effect
                        && hurt.buff_act_id == 0
                        && hurt.buff_uid == 0
                        && hurt.damage_from
                            == crate::engine::manager::hp::HurtDamageFromType::SkillEffect
                })
        );
        for buff_uid in buff_uids {
            assert_eq!(
                managers.buff.snapshot(-1, buff_uid).unwrap().duration,
                Some(1)
            );
        }
    }
}

#[test]
fn scheduled_poison_settles_death_immediately_and_skips_remaining_dots() {
    use crate::engine::{
        runtime::{
            change::BattleChange,
            record::{FrameItem, FrameOwner, SemanticFrame},
        },
        skill::rule::SetupStage,
    };

    crate::test_support::init_config();
    let definition =
        crate::engine::skill::behavior::registry::find_key(60073, "SettleDotAndCostDotDuration")
            .unwrap();
    assert_eq!(
        definition.death_settlement,
        crate::engine::skill::behavior::registry::DeathSettlement::Immediate
    );

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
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
                current_hp: Some(500),
                attr: Some(HeroAttribute {
                    hp: Some(500),
                    ..Default::default()
                }),
                passive_skill: vec![30980151],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id: 106315012,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let buff_uids =
        [(31420000, None), (31040001, Some(3)), (31040005, None)].map(|(buff_id, amount)| {
            managers
                .execute_buff(BuffCommand::Grant(BuffGrant {
                    origin,
                    source_uid: 10,
                    target_uid: -1,
                    buff_id,
                    amount,
                    occurrences: 1,
                    child_uid_reservations: 0,
                }))
                .unwrap()
                .change
                .added
                .unwrap()
                .buff
                .uid
                .unwrap()
        });
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30980151], []);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_scheduled_dot_crits([
        ((30980151, 10, -1), false),
        ((30980151, 10, -1), false),
        ((30980151, 10, -1), true),
    ]);
    // Round-end 803:Poison hidden crits must remain untouched by 60073 scheduled ticks.
    determinism.enqueue_hidden_crits(31420000, 10, [true]);
    determinism.enqueue_hidden_crits(31040001, 10, [true]);
    determinism.enqueue_hidden_crits(31040005, 10, [true]);

    let result = crate::engine::runtime::drain::run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        SetupStage::RoundStartCondition,
        101,
    )
    .unwrap();

    let hits = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            crate::engine::runtime::executor::RuleOutcome::Hp(execution) => execution
                .changes
                .hp
                .map(|change| change.delta.saturating_abs()),
            _ => None,
        })
        .collect::<Vec<_>>();
    // Dot 0 (400) leaves 100 HP; Dot 1 (600) kills at -100 HP; Dot 2 (200) must not run.
    assert_eq!(hits, [400, 100]);
    assert_eq!(managers.hp.current(-1), 0);
    // Dot 0 decremented duration while target was alive; killing Dot 1 and skipped Dot 2 did not.
    assert_eq!(
        managers.buff.snapshot(-1, buff_uids[0]).unwrap().duration,
        Some(1)
    );
    assert_eq!(
        managers.buff.snapshot(-1, buff_uids[1]).unwrap().duration,
        Some(2)
    );
    assert_eq!(
        managers.buff.snapshot(-1, buff_uids[2]).unwrap().duration,
        Some(2)
    );
    // Skipped Dot 2 must not consume its queued scheduled-DoT crit roll, and 60073 must
    // leave RoundEnd 803:Poison hidden crit queues completely untouched.
    assert!(determinism.roll_scheduled_dot_crit(30980151, 10, -1, 0));
    assert!(determinism.roll_hidden_crit(31420000, 10, -1, 0));
    assert!(determinism.roll_hidden_crit(31040001, 10, -1, 0));
    assert!(determinism.roll_hidden_crit(31040005, 10, -1, 0));

    fn find_skill_frame(frames: &[SemanticFrame], skill_id: i32) -> Option<&SemanticFrame> {
        for frame in frames {
            if matches!(frame.owner, FrameOwner::Skill { skill_id: id, .. } if id == skill_id) {
                return Some(frame);
            }
            for item in &frame.items {
                if let FrameItem::Child(child) = item
                    && let Some(found) = find_skill_frame(std::slice::from_ref(child), skill_id)
                {
                    return Some(found);
                }
            }
        }
        None
    }
    fn count_deaths(frames: &[SemanticFrame], uid: i64) -> usize {
        frames
            .iter()
            .flat_map(|frame| &frame.items)
            .map(|item| match item {
                FrameItem::Change(change) => usize::from(matches!(
                    change.as_ref(),
                    BattleChange::Death(death) if death.target_uid == uid
                )),
                FrameItem::Child(child) => count_deaths(std::slice::from_ref(child), uid),
                FrameItem::Cue(_) => 0,
            })
            .sum()
    }

    // Death settles once, inside the 30980151 skill frame right after the killing hit.
    assert_eq!(count_deaths(&result.frames, -1), 1);
    let skill_frame = find_skill_frame(&result.frames, 30980151).expect("30980151 skill frame");
    let labels = skill_frame
        .items
        .iter()
        .map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                BattleChange::Hp(changes) => {
                    format!("HP({})", changes.hp.unwrap().delta)
                }
                BattleChange::Buff(_) => "BUFF".to_string(),
                BattleChange::Death(death) => format!("DEAD@{}", death.target_uid),
                _ => "OTHER".to_string(),
            },
            FrameItem::Child(_) => "CHILD".to_string(),
            FrameItem::Cue(_) => "CUE".to_string(),
        })
        .collect::<Vec<_>>();
    assert_eq!(labels, ["HP(-400)", "BUFF", "HP(-100)", "DEAD@-1"]);
}

#[test]
fn scheduled_dot_batch_allocates_monotonic_merge_flag_and_latches_origincrit_per_batch() {
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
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
                current_hp: Some(20_000),
                attr: Some(HeroAttribute {
                    hp: Some(20_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    // Grant poison-crit-enabling buff on attacker and three DoTs on defender.
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id: 106315012,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    for (buff_id, amount) in [(31420000, None), (31040001, Some(3)), (31040005, None)] {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: 10,
                target_uid: -1,
                buff_id,
                amount,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
    }

    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();
    // Batch 1: tick 0 non-crit, tick 1 crit, tick 2 non-crit (latched to ORIGINCRIT, non-crit amount).
    // Batch 2: tick 0 non-crit (latch reset to ORIGINDAMAGE), tick 1 non-crit, tick 2 crit.
    determinism.enqueue_scheduled_dot_crits([
        ((30980151, 10, -1), false),
        ((30980151, 10, -1), true),
        ((30980151, 10, -1), false),
        ((30980151, 10, -1), false),
        ((30980151, 10, -1), false),
        ((30980151, 10, -1), true),
    ]);

    let mut scheduled = ParsedBehavior::from_spec(
        BehaviorSpec::new(60073, "SettleDotAndCostDotDuration"),
        vec![1, 0, 1000],
        vec!["1".into(), "0".into(), "1000".into()],
    );
    scheduled.effect_id = 22100003;

    let run_batch = |managers: &mut BattleManagers, determinism: &mut RoundDeterminism| {
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext::default();
        let ops = ScheduledHandler::emit_ops(
            BehaviorOpContext {
                source_uid: -1,
                source_team: 2,
                target_uid: -1,
                active_skill_id: 30980151,
                transfer_count: 1,
                event: None,
                managers,
                pool: &pool,
                determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &scheduled,
        )
        .unwrap();
        let result = crate::engine::runtime::drain::run(
            managers,
            &pool,
            &catalog,
            determinism,
            TargetContext::default(),
            ops,
        )
        .unwrap();
        result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                crate::engine::runtime::executor::RuleOutcome::Hp(execution) => {
                    let change = execution.changes.hp?;
                    let hurt = change.hurt?;
                    Some((
                        change.delta.saturating_abs(),
                        change.hurt_merge_flag,
                        hurt.hurt_effect_type,
                    ))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let batch1 = run_batch(&mut managers, &mut determinism);
    assert_eq!(
        batch1,
        vec![
            (400, 1, EffectType::Origindamage as i32),
            (660, 1, EffectType::Origincrit as i32),
            (200, 1, EffectType::Origincrit as i32),
        ]
    );

    let batch2 = run_batch(&mut managers, &mut determinism);
    assert_eq!(
        batch2,
        vec![
            (400, 2, EffectType::Origindamage as i32),
            (840, 2, EffectType::Origindamage as i32),
            (220, 2, EffectType::Origincrit as i32),
        ]
    );
}

#[test]
fn settle_dot_60083_assigns_monotonic_merge_flag_even_when_fully_shield_absorbed() {
    use crate::engine::{
        fight::versions::{AbsorbHurtMapLayout, FightVersion},
        manager::hp::{HpCommand, ShieldGrant},
        packet::effect::EffectPacket,
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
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
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    managers
        .execute_hp(HpCommand::GrantShield(ShieldGrant {
            origin,
            source_uid: -1,
            target_uid: -1,
            amount: 50_000,
            max: 50_000,
            new_carrier_uid: None,
        }))
        .unwrap();
    for buff_id in [31420000, 31040005] {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: 10,
                target_uid: -1,
                buff_id,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
    }

    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();
    let mut behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60083, "SettleDotAndCostDotDuration"),
        vec![1, 1, 1000],
        vec!["1".into(), "1".into(), "1000".into()],
    );
    behavior.effect_id = 31424122;

    for expected_flag in [1, 2] {
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext::default();
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 31424122,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();
        let result = crate::engine::runtime::drain::run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            ops,
        )
        .unwrap();
        let records = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                crate::engine::runtime::executor::RuleOutcome::Hp(execution) => {
                    assert!(execution.changes.hp.is_none());
                    execution.changes.damage
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(records.len(), 2);
        for record in records {
            assert_eq!(record.hurt_merge_flag, expected_flag);
            let packet = EffectPacket::fully_absorbed_damage_with_toughness_layout(
                -1,
                record,
                None,
                FightVersion::V7,
                AbsorbHurtMapLayout::ThreeMaps,
            );
            let hurt = packet.hurt_info.unwrap();
            assert_eq!(hurt.hurt_merge_flag, Some(expected_flag));
            assert_eq!(hurt.skill_id, Some(31424122));
            assert_eq!(hurt.effect_id, Some(31424122));
            assert_eq!(hurt.buff_act_id, Some(0));
        }
    }
}

#[test]
fn settle_dot_60083_resolves_powerful_poison_at_rate_without_incrementing_rounds_lasted() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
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
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let grant = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: -1,
            buff_id: 31420003,
            amount: Some(2),
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let buff_uid = grant.change.added.unwrap().buff.uid.unwrap();
    managers
        .execute_buff(BuffCommand::AccumulateActValue(
            crate::engine::manager::buff::BuffAccumulateActValue {
                origin,
                target_uid: -1,
                buff_uid,
                act_id: 1105,
                delta: 1,
            },
        ))
        .unwrap();

    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60083, "SettleDotAndCostDotDuration"),
        vec![1, 1, 1600],
        vec!["1".into(), "1".into(), "1600".into()],
    );
    behavior.effect_id = 31420123;

    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 31420123,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    // 1000 ATK * 500/1000 * 2 transformed = 1000 base; rounds_lasted=1 (+25%) => 1250; * 1600/1000 => 2000.
    assert_eq!(ops.len(), 1);
    match &ops[0] {
        RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage { damage, .. })) => {
            assert_eq!(damage.amount, 2000);
            assert_eq!(damage.config_effect, 60083);
            assert_eq!(damage.hurt.effect_id, 31420123);
        }
        other => panic!("expected MergedDotDamage, got {other:?}"),
    }
    // Act value and duration are untouched by 60083.
    assert_eq!(managers.buff.act_value(buff_uid, 1105), 1);
    let active = managers
        .buff
        .active_for(-1)
        .find(|buff| buff.uid == Some(buff_uid))
        .unwrap();
    assert_eq!(active.duration, Some(2));
}
