use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute, HeroExAttribute};

use super::*;
use crate::engine::{
    runtime::determinism::RoundDeterminism,
    skill::{
        effect::SkillEffectCatalog,
        rule::{DefinitionKey, RuleDomain},
        subscriber::active_buffs_for_owners,
        target::TargetPool,
    },
};

fn fight() -> Fight {
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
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
                buffs: vec![BuffInfo {
                    uid: Some(30),
                    buff_id: Some(31040001),
                    from_uid: Some(10),
                    layer: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn repeated_settlements_compound_from_the_exact_buff_act_state() {
    crate::test_support::init_config();
    let fight = fight();
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let feature = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| buff_act::is_kind(feature, BuffActKind::DeadlyPoison))
        .unwrap();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60111, "ConsumePoisonSettleDeadlyPoison"),
    };

    let ops = settlement_ops(
        &managers,
        &pool,
        &crate::engine::skill::effect::SkillEffectCatalog::default(),
        &mut determinism,
        &feature,
        origin,
        2,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Hp(HpCommand::DeadlyPoisonLoss {
                loss: HpLoss { amount: 200, .. },
                settlement: DeadlyPoisonSettlement {
                    compound_index: 0,
                    induced: true,
                },
            })),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::AccumulateActValue(_))),
            RuleOp::Command(BattleCommand::Hp(HpCommand::DeadlyPoisonLoss {
                loss: HpLoss { amount: 280, .. },
                settlement: DeadlyPoisonSettlement {
                    compound_index: 1,
                    induced: true,
                },
            })),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::AccumulateActValue(_)))
        ]
    ));
}

#[test]
fn hag_compounding_restarts_without_removing_the_buff() {
    crate::test_support::init_config();
    let fight = fight();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let feature = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| buff_act::is_kind(feature, BuffActKind::DeadlyPoison))
        .unwrap();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60111, "ConsumePoisonSettleDeadlyPoison"),
    };
    let mut settlement = |managers: &BattleManagers| {
        let ops = settlement_ops(
            managers,
            &pool,
            &crate::engine::skill::effect::SkillEffectCatalog::default(),
            &mut determinism,
            &feature,
            origin,
            1,
        )
        .unwrap();
        let [
            RuleOp::Command(BattleCommand::Hp(HpCommand::DeadlyPoisonLoss { loss, .. })),
            RuleOp::Command(BattleCommand::Buff(compound)),
        ] = ops.as_slice()
        else {
            panic!("expected one Hag's Bane resolution");
        };
        (loss.amount, compound.clone())
    };

    let (first, compound) = settlement(&managers);
    assert_eq!(first, 200);
    managers.execute_buff(compound).unwrap();
    assert_eq!(settlement(&managers).0, 280);

    managers.begin_reaction_round();
    assert!(
        managers
            .buff
            .active_for(feature.owner_uid)
            .any(|buff| buff.uid == Some(feature.buff_uid))
    );
    assert_eq!(settlement(&managers).0, 200);
}

#[test]
fn consumed_poison_settlement_applies_periodic_genesis_poison_and_crit_modifiers() {
    crate::test_support::init_config();
    let mut fight = fight();
    fight.attacker.as_mut().unwrap().entitys[0]
        .buffs
        .push(BuffInfo {
            uid: Some(31),
            buff_id: Some(30980142), // Poison-can-crit aura
            from_uid: Some(10),
            duration: Some(2),
            ..Default::default()
        });
    fight.defender.as_mut().unwrap().entitys[0]
        .buffs
        .push(BuffInfo {
            uid: Some(32),
            buff_id: Some(30980121), // +15% RealHurtFix
            from_uid: Some(10),
            duration: Some(2),
            ..Default::default()
        });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(1_000),
            cri_dmg: Some(1_500),
            ..Default::default()
        },
    );
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_hidden_crits(844, 10, [true, false]);
    let feature = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| buff_act::is_kind(feature, BuffActKind::DeadlyPoison))
        .unwrap();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60111, "ConsumePoisonSettleDeadlyPoison"),
    };

    let ops = settlement_ops(
        &managers,
        &pool,
        &crate::engine::skill::effect::SkillEffectCatalog::default(),
        &mut determinism,
        &feature,
        origin,
        2,
    )
    .unwrap();

    // Base 200 * 1.15 (Genesis) * 1.5 (Crit) = 345 on offset 0 (crit);
    // Base 200 * 1.15 (Genesis) = 230, compounded 1.4x = 322 on offset 1 (non-crit).
    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Hp(HpCommand::DeadlyPoisonLoss {
                loss: first,
                settlement: DeadlyPoisonSettlement {
                    compound_index: 0,
                    induced: true,
                },
            })),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::AccumulateActValue(_))),
            RuleOp::Command(BattleCommand::Hp(HpCommand::DeadlyPoisonLoss {
                loss: second,
                settlement: DeadlyPoisonSettlement {
                    compound_index: 1,
                    induced: true,
                },
            })),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::AccumulateActValue(_))),
        ] if first.amount == 345
            && first.hurt.as_ref().is_some_and(|hurt| {
                hurt.is_crit && hurt.hurt_effect_type == EffectType::Deadlypoisonorigincrit as i32
            })
            && second.amount == 322
            && second.hurt.as_ref().is_some_and(|hurt| {
                !hurt.is_crit
                    && hurt.hurt_effect_type == EffectType::Deadlypoisonorigindamage as i32
            })
    ));
}

#[test]
fn round_end_hags_bane_uses_its_appliers_team_crit_permission() {
    crate::test_support::init_config();
    let run = |attacker_has_permission: bool, replay_crit, duplicate| {
        let mut fight = fight();
        if duplicate {
            let holder = &mut fight.defender.as_mut().unwrap().entitys[0];
            let mut second = holder.buffs[0].clone();
            second.uid = Some(32);
            holder.buffs.push(second);
        }
        let team = if attacker_has_permission {
            fight.attacker.as_mut().unwrap()
        } else {
            fight.defender.as_mut().unwrap()
        };
        let entity = &mut team.entitys[0];
        entity.buffs.push(BuffInfo {
            uid: Some(31),
            buff_id: Some(30980142),
            from_uid: entity.uid,
            ..Default::default()
        });
        let mut managers = BattleManagers::seeded(&fight);
        managers.attribute.override_ex(
            10,
            &HeroExAttribute {
                cri_dmg: Some(1_500),
                ..Default::default()
            },
        );
        let pool = TargetPool::from_fight(&fight);
        assert!(!poison_can_crit(&managers, &pool, 900));
        let subscriber = active_buffs_for_owners(&managers, EventKind::RoundEnd, &[-1])
            .into_iter()
            .find(|subscriber| {
                subscriber.buff_uid == 30
                    && buff_act::subscriber_is_kind(subscriber, BuffActKind::DeadlyPoison)
            })
            .unwrap();
        let mut determinism = RoundDeterminism::default();
        determinism.replace_periodic_origin_crits([((31040001, 10, -1), replay_crit)]);
        let ops = runtime_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &SkillEffectCatalog::default(),
            determinism: &mut determinism,
            subscriber: &subscriber,
            event: Some(&BattleEvent::Kind(EventKind::RoundEnd)),
            paid_assist_grants: &[],
        })
        .unwrap();
        let [
            RuleOp::Command(BattleCommand::Hp(HpCommand::DeadlyPoisonLoss { loss, settlement })),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::AccumulateActValue(compound))),
        ] = ops.as_slice()
        else {
            panic!("expected one damage command and one compound update: {ops:?}");
        };
        assert_eq!(
            settlement,
            &DeadlyPoisonSettlement {
                compound_index: 0,
                induced: false,
            }
        );
        assert_eq!(
            (
                loss.source_uid,
                loss.target_uid,
                compound.buff_uid,
                compound.delta
            ),
            (10, -1, 30, 1)
        );
        let hurt = loss.hurt.unwrap();
        assert_eq!(hurt.buff_act_id, 844);
        assert_eq!(hurt.buff_uid, 30);
        (loss.amount, hurt.is_crit, hurt.hurt_effect_type)
    };
    let normal = (200, false, EffectType::Deadlypoisonorigindamage as i32);
    assert_eq!(run(false, true, false), normal);
    assert_eq!(run(true, false, false), normal);
    assert_eq!(
        run(true, true, false),
        (300, true, EffectType::Deadlypoisonorigincrit as i32)
    );
    assert_eq!(run(true, true, true), run(true, false, true));
}

#[test]
fn round_end_hags_bane_rounds_each_layer_after_damage_modifiers() {
    for (attack, layers, compounds, genesis, poison, critical, expected) in [
        (1850, 4, 0, 1150, 1200, Some(1377), 2808),
        (1535, 3, 1, 1000, 1000, None, 1287),
        (2102, 3, 1, 998, 1020, None, 1791),
        (2102, 1, 1, 770, 1020, None, 460),
        (2102, 1, 1, 998, 1020, Some(1488), 889),
        (2102, 1, 1, 998, 1020, Some(1489), 889),
        (1385, 3, 3, 1000, 1000, None, 2280),
        (1385, 2, 3, 1000, 1000, Some(1488), 2260),
        (505, 3, 3, 1000, 1000, None, 831),
    ] {
        let damage = PeriodicDamage {
            genesis,
            poison,
            critical,
        };
        assert_eq!(
            damage.amount(DeadlyPoisonFormulaInput {
                source_attack: attack,
                base_rate: 200,
                stacks: layers,
                compound_count: compounds,
                compound_rate: 400,
            }),
            expected
        );
    }
}

#[test]
fn compounding_keeps_the_integer_result_at_large_counts() {
    assert_eq!(compound(267, 25, 400), 1201467);
    assert_eq!(compound(1, i32::MAX as u32, 1), i32::MAX);
}

#[test]
fn deadly_poison_settlement_applies_active_magic_circle_poison_bonus() {
    crate::test_support::init_config();
    let mut fight = fight();
    fight
        .attacker
        .as_mut()
        .unwrap()
        .entitys
        .push(FightEntityInfo {
            uid: Some(11),
            team_type: Some(1),
            passive_skill: vec![433311],
            ..Default::default()
        });
    let pool = TargetPool::from_fight(&fight);
    let catalog = crate::engine::skill::effect::SkillEffectCatalog::from_roots(
        config::configs::get(),
        [433311],
        [],
    );
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .field
        .execute_command(crate::engine::manager::field::FieldCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: 1,
            operation: crate::engine::manager::field::FieldOperation::DeployIfAbsent {
                definition: crate::engine::manager::field::FieldDefinition {
                    field_id: 22100003,
                    duration: 3,
                },
                create_uid: 11,
                initial_level: 1,
                thresholds: Vec::new(),
            },
        })
        .unwrap();
    let mut determinism = RoundDeterminism::default();
    let feature = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| buff_act::is_kind(feature, BuffActKind::DeadlyPoison))
        .unwrap();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60111, "ConsumePoisonSettleDeadlyPoison"),
    };

    // Base 200 * 1.04 (ally scope 2 from 433311) = 208.
    let ops = settlement_ops(
        &managers,
        &pool,
        &catalog,
        &mut determinism,
        &feature,
        origin,
        1,
    )
    .unwrap();
    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Hp(HpCommand::DeadlyPoisonLoss {
                loss: HpLoss { amount: 208, .. },
                settlement: DeadlyPoisonSettlement {
                    compound_index: 0,
                    induced: true,
                },
            })),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::AccumulateActValue(_))),
        ]
    ));
}

#[test]
fn deadly_poison_projects_unclamped_compound_index_and_induced_vfx_flag() {
    use crate::engine::{
        fight::versions::{AbsorbHurtMapLayout, FightVersion},
        packet::effect::EffectPacket,
    };

    crate::test_support::init_config();
    let fight = fight();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60111, "ConsumePoisonSettleDeadlyPoison"),
    };
    // Advance act_value to 4 (at compound_cap=4) so induced settlements emit compound_index 4 and 5
    // while damage remains capped at compound_count=4.
    managers
        .execute_buff(BuffCommand::AccumulateActValue(BuffAccumulateActValue {
            origin,
            target_uid: -1,
            buff_uid: 30,
            act_id: 844,
            delta: 4,
        }))
        .unwrap();
    let feature = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| buff_act::is_kind(feature, BuffActKind::DeadlyPoison))
        .unwrap();

    let induced_ops = settlement_ops(
        &managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        &feature,
        origin,
        2,
    )
    .unwrap();
    let mut induced_effects = Vec::new();
    for op in induced_ops {
        match op {
            RuleOp::Command(BattleCommand::Hp(cmd)) => {
                let change = managers.execute_hp(cmd).unwrap().hp.unwrap();
                induced_effects.push(EffectPacket::damage_by_buff_act_with_hurt_info_layout(
                    change,
                    844,
                    FightVersion::V7,
                    AbsorbHurtMapLayout::ThreeMaps,
                ));
            }
            RuleOp::Command(BattleCommand::Buff(cmd)) => {
                managers.execute_buff(cmd).unwrap();
            }
            other => panic!("unexpected op: {other:?}"),
        }
    }
    assert_eq!(induced_effects.len(), 2);
    assert_eq!(induced_effects[0].effect_num, induced_effects[1].effect_num);
    assert_eq!(induced_effects[0].reserve_id, Some(4));
    assert_eq!(induced_effects[0].reserve_str.as_deref(), Some("1"));
    assert_eq!(induced_effects[1].reserve_id, Some(5));
    assert_eq!(induced_effects[1].reserve_str.as_deref(), Some("1"));

    // Subsequent periodic 844 round-end settlement carries unclamped index 6 and no reserve_str.
    let subscriber = active_buffs_for_owners(&managers, EventKind::RoundEnd, &[-1])
        .into_iter()
        .find(|subscriber| {
            subscriber.buff_uid == 30
                && buff_act::subscriber_is_kind(subscriber, BuffActKind::DeadlyPoison)
        })
        .unwrap();
    let periodic_ops = runtime_rule_ops(&mut RuntimeContext {
        managers: &managers,
        pool: &pool,
        catalog: &SkillEffectCatalog::default(),
        determinism: &mut determinism,
        subscriber: &subscriber,
        event: Some(&BattleEvent::Kind(EventKind::RoundEnd)),
        paid_assist_grants: &[],
    })
    .unwrap();
    let RuleOp::Command(BattleCommand::Hp(cmd)) = periodic_ops[0].clone() else {
        panic!("expected periodic HpCommand");
    };
    let periodic_change = managers.execute_hp(cmd).unwrap().hp.unwrap();
    let periodic_effect = EffectPacket::damage_by_buff_act_with_hurt_info_layout(
        periodic_change,
        844,
        FightVersion::V7,
        AbsorbHurtMapLayout::ThreeMaps,
    );
    assert_eq!(periodic_effect.reserve_id, Some(6));
    assert_eq!(periodic_effect.reserve_str, None);
}
