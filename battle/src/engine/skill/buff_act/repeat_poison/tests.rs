use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
        hp::HpCommand,
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{self, BuffActFrameSource},
        effect::SkillEffectCatalog,
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        subscriber::active_buffs_for_owners,
        target::TargetPool,
    },
};
use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

#[test]
fn repeats_each_poison_per_layer_without_spending_duration_or_changing_credit() {
    crate::test_support::init_config();
    let entity = |uid, hp, attack| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1_000, 1_000), entity(11, 1_000, 2_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 10_000, 1_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let mut grant = |source_uid, buff_id, occurrences| {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid,
                target_uid: -1,
                buff_id,
                amount: None,
                occurrences,
                child_uid_reservations: 0,
            }))
            .unwrap()
            .change
            .added
            .unwrap()
            .buff
            .uid
            .unwrap()
    };
    let poison_uids = [grant(10, 31420000, 1), grant(11, 31420000, 1)];
    let repeat_uid = grant(11, 31420002, 2);
    let subscribers = active_buffs_for_owners(&managers, EventKind::RoundEnd, &[-1]);
    let carrier = subscribers
        .iter()
        .find(|entry| entry.buff_uid == repeat_uid)
        .expect("Spirit Repellent should subscribe at round end");
    let ops = buff_act::rule_ops(
        &managers,
        &TargetPool::from_fight(&fight),
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        carrier,
        Some(&BattleEvent::Kind(EventKind::RoundEnd)),
    )
    .unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].source, BuffActFrameSource::Applier);
    let RuleOp::RepeatPoison(scheduled) = &ops[0].op else {
        panic!("expected RuleOp::RepeatPoison");
    };
    let mut hits = Vec::new();
    let mut merge_flags = Vec::new();
    let mut next_step = Some((**scheduled).clone());
    while let Some(step) = next_step.take() {
        let expanded = super::expand_step(
            &managers,
            &TargetPool::from_fight(&fight),
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            step,
        );
        for op in expanded {
            match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
                    damage,
                    merge_group,
                })) => {
                    assert_eq!(damage.hurt.from_uid, damage.source_uid);
                    assert_eq!(
                        (damage.hurt.buff_act_id, damage.hurt.buff_uid),
                        (1110, repeat_uid)
                    );
                    hits.push((damage.source_uid, damage.amount));
                    let changes = managers
                        .hp
                        .execute_command(HpCommand::MergedDotDamage {
                            damage,
                            merge_group,
                        })
                        .unwrap();
                    merge_flags.push(changes.hp.unwrap().hurt_merge_flag);
                }
                RuleOp::RepeatPoison(remaining) => {
                    next_step = Some(*remaining);
                }
                other => panic!("unexpected repeat poison op: {other:?}"),
            }
        }
    }

    assert_eq!(merge_flags, [1, 1, 2, 2]);
    hits.sort_unstable();
    assert_eq!(hits, [(10, 400), (10, 400), (11, 800), (11, 800)]);
    assert_eq!(managers.hp.current(-1), 7_600);
    for uid in poison_uids {
        assert_eq!(managers.buff.snapshot(-1, uid).unwrap().duration, Some(2));
    }
}

#[test]
fn repeat_poison_1110_stops_when_target_dies_and_dead_buff_damage_emits_no_record() {
    crate::test_support::init_config();
    let entity = |uid, hp, attack| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1_000, 1_000), entity(11, 1_000, 2_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1_000, 1_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let mut grant = |source_uid, buff_id, occurrences| {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid,
                target_uid: -1,
                buff_id,
                amount: None,
                occurrences,
                child_uid_reservations: 0,
            }))
            .unwrap()
            .change
            .added
            .unwrap()
            .buff
            .uid
            .unwrap()
    };
    let poison_uid = grant(10, 31420000, 1);
    grant(11, 31420000, 1);
    let repeat_uid = grant(11, 31420002, 3);
    let subscribers = active_buffs_for_owners(&managers, EventKind::RoundEnd, &[-1]);
    let carrier = subscribers
        .iter()
        .find(|entry| entry.buff_uid == repeat_uid)
        .expect("Spirit Repellent should subscribe at round end");
    let ops = buff_act::rule_ops(
        &managers,
        &TargetPool::from_fight(&fight),
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        carrier,
        Some(&BattleEvent::Kind(EventKind::RoundEnd)),
    )
    .unwrap();
    let RuleOp::RepeatPoison(scheduled) = &ops[0].op else {
        panic!("expected RuleOp::RepeatPoison");
    };

    let mut applied_hits = 0;
    let mut immediate_death = false;
    let mut next_step = Some((**scheduled).clone());
    while let Some(step) = next_step.take() {
        let expanded = super::expand_step(
            &managers,
            &TargetPool::from_fight(&fight),
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            step,
        );
        for op in expanded {
            match op {
                RuleOp::Command(BattleCommand::Hp(cmd)) => {
                    let mut bus = crate::engine::event::bus::EventBus::default();
                    let outcome = crate::engine::runtime::executor::execute_rule_op(
                        &mut managers,
                        &mut bus,
                        &mut RoundDeterminism::default(),
                        RuleOp::Command(BattleCommand::Hp(cmd)),
                    )
                    .unwrap();
                    let crate::engine::runtime::executor::RuleOutcome::Hp(ref execution) = outcome
                    else {
                        panic!("expected RuleOutcome::Hp");
                    };
                    if execution.changes.damage.is_some() {
                        applied_hits += 1;
                    }
                    if execution.changes.death.is_some() {
                        immediate_death = outcome.settles_death_immediately();
                    }
                }
                RuleOp::RepeatPoison(remaining) => {
                    next_step = Some(*remaining);
                }
                other => panic!("unexpected repeat poison op: {other:?}"),
            }
        }
    }

    // Target has 1,000 HP: 400 + 800 kills on tick 2; remaining 4 ticks must not run.
    assert_eq!(applied_hits, 2);
    assert!(immediate_death);
    assert_eq!(managers.hp.current(-1), 0);

    // Subsequent queued 803 Poison HpCommand::Damage on the dead target must emit no DamageRecord.
    let poison_sub = subscribers
        .iter()
        .find(|entry| entry.buff_uid == poison_uid)
        .expect("Poison subscriber");
    let RuleOp::Command(BattleCommand::Hp(poison_cmd)) =
        buff_act::damage_over_time::damage_rule_op(
            &managers,
            &TargetPool::from_fight(&fight),
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            poison_sub,
            false,
        )
        .expect("poison damage op")
    else {
        panic!("expected HpCommand::Damage from 803 Poison");
    };
    let dead_result = managers.hp.execute_command(poison_cmd).unwrap();
    assert!(dead_result.damage.is_none());
    assert!(dead_result.hp.is_none());
}

#[test]
fn repeat_poison_1110_emits_untagged_none_marker_on_grant_and_refresh() {
    use crate::engine::skill::buff_act::wire::{WirePhase, find};
    use sonettobuf::effect_type_enum::EffectType;

    let wire = find(1110, "SettleDotAndCostDotDuration").unwrap();
    assert_eq!(wire.markers(WirePhase::Add), &[EffectType::None as i32]);
    assert_eq!(wire.markers(WirePhase::Refresh), &[EffectType::None as i32]);
    assert!(wire.markers(WirePhase::Static).is_empty());
}

#[test]
fn repeat_poison_1110_latches_origin_crit_per_merge_group_and_resets_next_round() {
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let entity = |uid, team_type, hp, attack| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1_000, 1_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 20_000, 1_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    // Enable Poison crits via Tuesday's 30980141 (812:PoisonSettleCanCrit).
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id: 30980141,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let mut grant_enemy = |buff_id, occurrences| {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: 10,
                target_uid: -1,
                buff_id,
                amount: None,
                occurrences,
                child_uid_reservations: 0,
            }))
            .unwrap()
            .change
            .added
            .unwrap()
            .buff
            .uid
            .unwrap()
    };
    grant_enemy(31420000, 1);
    grant_enemy(31420000, 1);
    let repeat_uid = grant_enemy(31420002, 2);

    let subscribers = active_buffs_for_owners(&managers, EventKind::RoundEnd, &[-1]);
    let carrier = subscribers
        .iter()
        .find(|entry| entry.buff_uid == repeat_uid)
        .expect("Spirit Repellent subscriber");
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_scheduled_dot_crits([
        ((31420002, 10, -1), true),
        ((31420002, 10, -1), false),
        ((31420002, 10, -1), false),
        ((31420002, 10, -1), false),
    ]);

    let ops = buff_act::rule_ops(
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        carrier,
        Some(&BattleEvent::Kind(EventKind::RoundEnd)),
    )
    .unwrap();
    let RuleOp::RepeatPoison(scheduled) = &ops[0].op else {
        panic!("expected RuleOp::RepeatPoison");
    };

    let mut observed = Vec::new();
    let mut next_step = Some((**scheduled).clone());
    while let Some(step) = next_step.take() {
        for op in super::expand_step(&managers, &pool, &catalog, &mut determinism, step) {
            match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
                    damage,
                    merge_group,
                })) => {
                    let changes = managers
                        .hp
                        .execute_command(HpCommand::MergedDotDamage {
                            damage: damage.clone(),
                            merge_group,
                        })
                        .unwrap();
                    observed.push((
                        changes.hp.unwrap().hurt_merge_flag,
                        damage.amount,
                        damage.hurt.is_crit,
                        damage.hurt.hurt_effect_type,
                    ));
                }
                RuleOp::RepeatPoison(remaining) => next_step = Some(*remaining),
                other => panic!("unexpected repeat poison op: {other:?}"),
            }
        }
    }

    assert_eq!(observed.len(), 4);
    assert_eq!(observed[0].0, 1);
    assert!(observed[0].2);
    assert_eq!(observed[0].3, EffectType::Origincrit as i32);

    // Tick 2 in merge_group 1 did not crit (non-crit amount preserved) but latches Origincrit.
    assert_eq!(observed[1].0, 1);
    assert!(!observed[1].2);
    assert!(observed[1].1 < observed[0].1);
    assert_eq!(observed[1].3, EffectType::Origincrit as i32);

    // Round 2 starts merge_group 2 with a reset latch: non-crit ticks stay Origindamage.
    assert_eq!(observed[2].0, 2);
    assert!(!observed[2].2);
    assert_eq!(observed[2].1, observed[1].1);
    assert_eq!(observed[2].3, EffectType::Origindamage as i32);

    assert_eq!(observed[3].0, 2);
    assert!(!observed[3].2);
    assert_eq!(observed[3].1, observed[1].1);
    assert_eq!(observed[3].3, EffectType::Origindamage as i32);
}

#[test]
fn repeat_poison_1110_breaks_current_pass_on_lethal_save_and_restarts_next_pass() {
    crate::test_support::init_config();
    let entity = |uid, team_type, current_hp, max_hp, attack| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(max_hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 10_000, 10_000, 1_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 10_000, 1_000)],
            ..Default::default()
        }),
        ..Default::default()
    };

    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let mut grant_enemy = |buff_id, occurrences| {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: 10,
                target_uid: -1,
                buff_id,
                amount: None,
                occurrences,
                child_uid_reservations: 0,
            }))
            .unwrap()
            .change
            .added
            .unwrap()
            .buff
            .uid
            .unwrap()
    };
    grant_enemy(31423000, 1);
    grant_enemy(300704, 1);
    let repeat_uid = grant_enemy(31425002, 2);

    let carrier = active_buffs_for_owners(&managers, EventKind::RoundEnd, &[-1])
        .into_iter()
        .find(|subscriber| subscriber.buff_uid == repeat_uid)
        .expect("Spirit Repellent subscriber");
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::default();
    let mut determinism = RoundDeterminism::default();

    let ops = buff_act::rule_ops(
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &carrier,
        Some(&BattleEvent::Kind(EventKind::RoundEnd)),
    )
    .unwrap();
    let RuleOp::RepeatPoison(scheduled) = &ops[0].op else {
        panic!("expected RuleOp::RepeatPoison");
    };

    let mut observed = Vec::new();
    let mut healed_once = false;
    let mut next_step = Some((**scheduled).clone());
    while let Some(step) = next_step.take() {
        for op in super::expand_step(&managers, &pool, &catalog, &mut determinism, step) {
            match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
                    damage,
                    merge_group,
                })) => {
                    let changes = managers
                        .hp
                        .execute_command(HpCommand::MergedDotDamage {
                            damage: damage.clone(),
                            merge_group,
                        })
                        .unwrap();
                    observed.push((
                        changes.hp.unwrap().hurt_merge_flag,
                        damage.amount,
                        changes.death.is_some(),
                    ));
                    if changes.death.is_some() && !healed_once {
                        healed_once = true;
                        managers
                            .hp
                            .execute_command(HpCommand::Heal(crate::engine::manager::hp::HpHeal {
                                origin: damage.origin,
                                source_uid: -1,
                                target_uid: -1,
                                amount: 10_000,
                                config_effect: 0,
                                kind: crate::engine::manager::hp::HpHealKind::Normal,
                            }))
                            .unwrap();
                    }
                }
                RuleOp::RepeatPoison(remaining) => next_step = Some(*remaining),
                other => panic!("unexpected repeat poison op: {other:?}"),
            }
        }
    }

    // Pass 1 (flag 1) hit lethal on poison 0 (31423000) and skipped poison 1 (300704).
    // Pass 2 (flag 2) started fresh from poison 0 and ran both poisons cleanly.
    assert_eq!(observed.len(), 3);
    assert_eq!(observed[0].0, 1);
    assert!(observed[0].2);
    assert_eq!(observed[1].0, 2);
    assert_eq!(observed[1].1, observed[0].1);
    assert!(!observed[1].2);
    assert_eq!(observed[2].0, 2);
    assert_ne!(observed[2].1, observed[1].1);
    assert!(!observed[2].2);
}
