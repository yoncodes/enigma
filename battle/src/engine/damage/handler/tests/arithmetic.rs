use super::*;

#[test]
fn action_bonus_nets_with_damage_taken_reduction_before_the_floor() {
    assert_eq!(regular_multiplier(935, 1_020), 915);
    assert_eq!(regular_multiplier(0, 600), 400);
    assert_eq!(regular_multiplier(0, 1_020), 300);
    assert_eq!(regular_multiplier(830, -525), 2_355);
}

#[test]
fn critical_technique_uses_the_targets_level_without_an_extra_scale() {
    assert_eq!(technique_bonus(600, 20, 150, 300, 5), 225);
}

#[test]
fn retribution_uses_one_baseline_and_sums_its_configured_bonuses() {
    let bonus = DamageRateTerm {
        opcode: 1,
        rate: 100,
        career_scaled: true,
        composition: crate::engine::damage::DamageRateComposition::RetributionLane,
    };
    let per_stack = DamageRateTerm {
        opcode: 1025,
        rate: 20,
        career_scaled: true,
        composition: crate::engine::damage::DamageRateComposition::RetributionLane,
    };

    assert_eq!(composed_damage_rates(1300, &[bonus]), (2400, 0));
    assert_eq!(composed_damage_rates(1300, &[bonus, per_stack]), (2420, 0));
    assert_eq!(
        composed_damage_rates(750, &[per_stack, per_stack]),
        (1790, 0)
    );
}

#[test]
fn linked_retribution_modifier_scales_the_existing_damage_producer() {
    let linked = DamageRateTerm {
        opcode: 1025,
        rate: 100,
        career_scaled: true,
        composition: crate::engine::damage::DamageRateComposition::ProducerMultiplier,
    };

    assert_eq!(composed_damage_rates(1200, &[linked]), (1320, 0));
    assert_eq!(composed_damage_rates(750, &[linked]), (825, 0));
}

#[test]
fn noncritical_heal_remains_owned_by_its_declaring_skill() {
    let definition = crate::engine::skill::behavior::registry::find_key(20016, "HealCantCrit")
        .expect("the exact heal behavior is registered");

    assert_eq!(
        definition.output_owner,
        crate::engine::skill::behavior::registry::OutputOwner::Skill
    );
}

#[test]
fn repeated_missing_hp_heals_use_the_preceding_settlement() {
    use crate::engine::{
        event::bus::EventBus,
        runtime::{determinism::RoundDeterminism, executor},
        skill::action::SkillModifiers,
    };

    crate::test_support::init_config();
    for (current_hp, expected) in [
        (7241, &[283, 269, 255, 242, 230][..]),
        (476, &[621, 590, 560, 532, 506, 481][..]),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(current_hp),
                    attr: Some(HeroAttribute {
                        hp: Some(12905),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut behavior = ParsedBehavior::new(20016, "HealCantCrit", vec![0, 99, 50]);
        behavior.config_effect = 20016;
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 31260131,
                transfer_count: i32::try_from(expected.len()).unwrap(),
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut RoundDeterminism::default(),
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &behavior,
        )
        .unwrap();

        let mut events = EventBus::default();
        let amounts = ops
            .into_iter()
            .map(|op| {
                let executor::RuleOutcome::Hp(settled) =
                    executor::execute_test_rule_op(&mut managers, &mut events, op).unwrap()
                else {
                    panic!("heal should settle HP");
                };
                let hp = settled.changes.hp.unwrap();
                assert_eq!(hp.config_effect, 20016);
                hp.delta
            })
            .collect::<Vec<_>>();
        assert_eq!(amounts, expected);
        assert_eq!(
            managers.hp.current(10),
            current_hp + expected.iter().sum::<i32>()
        );
    }
}

#[test]
fn burn_reduces_ordinary_healing_but_not_full_restores() {
    crate::test_support::init_config();
    let burn_type = 4150001;
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    buff_id: Some(burn_type),
                    duration: Some(0),
                    count: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    managers.attribute.override_sp(
        10,
        &HeroSpAttribute {
            heal: Some(500),
            ..Default::default()
        },
    );

    assert!(managers.buff.has_active_buff_id_or_type(-1, burn_type));
    assert_eq!(super::heal::modified(1_000, 10, -1, &managers, &[]), 1_275);

    let full_from_source = ParsedBehavior::new(20001, "Heal", vec![0, AttrId::Hp.id(), 1000]);
    let full_from_target = ParsedBehavior::new(20001, "Heal", vec![1, AttrId::Hp.id(), 1000]);
    let partial = ParsedBehavior::new(20001, "Heal", vec![1, AttrId::Hp.id(), 500]);

    assert_eq!(
        super::heal::amount(10, -1, &pool, &managers, &[], false, &full_from_source),
        Some(1_000)
    );
    assert_eq!(
        super::heal::amount(10, -1, &pool, &managers, &[], false, &full_from_target),
        Some(1_000)
    );
    assert_eq!(
        super::heal::amount(10, -1, &pool, &managers, &[], true, &full_from_target),
        Some(1_000)
    );
    assert_eq!(
        super::heal::amount(10, -1, &pool, &managers, &[], false, &partial),
        Some(637)
    );
}

#[test]
fn injury_rate_does_not_scale_with_the_owning_buffs_layer() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    buff_id: Some(116330001),
                    uid: Some(20),
                    layer: Some(5),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);

    assert_eq!(super::heal::modified(1_000, 10, -1, &managers, &[]), 700);
}

#[test]
fn nasty_wound_reduces_healing_taken_by_its_configured_value() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    buff_id: Some(5112),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);

    assert_eq!(super::heal::modified(1_000, 10, -1, &managers, &[]), 500);
}

#[test]
fn missing_hp_healing_uses_the_configured_base_bucket_and_cap() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![
                sonettobuf::FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(5_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(31200124),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(12),
                    current_hp: Some(500),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(31200124),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(13),
                    current_hp: Some(5_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(31200121),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);

    assert_eq!(super::heal::modified(1_000, 10, 11, &managers, &[]), 1_575);
    assert_eq!(super::heal::modified(1_000, 10, 12, &managers, &[]), 1_800);
    // Lower tier: +10% base and +5% per 10% missing HP.
    assert_eq!(super::heal::modified(1_000, 10, 13, &managers, &[]), 1_350);
}

fn healing_taken_fight(buff_ids: &[i32]) -> Fight {
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: buff_ids
                    .iter()
                    .zip(20..)
                    .map(|(&buff_id, uid)| BuffInfo {
                        buff_id: Some(buff_id),
                        uid: Some(uid),
                        duration: Some(0),
                        count: Some(1),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn scorch_reduces_healing_taken_like_burn_without_stacking() {
    crate::test_support::init_config();
    for buff_ids in [&[119391012][..], &[4150001, 119391012]] {
        let managers =
            crate::engine::manager::BattleManagers::seeded(&healing_taken_fight(buff_ids));
        assert_eq!(
            super::heal::modified(1_000, 10, -1, &managers, &[]),
            850,
            "{buff_ids:?}"
        );
    }
}

#[test]
fn noncritical_heal_on_entity_died_skips_healing_modifiers() {
    use crate::engine::{
        event::payload::{BattleEvent, EntityDiedEvent},
        manager::hp::HpCommand,
        runtime::determinism::RoundDeterminism,
        skill::{
            action::SkillModifiers,
            rule::output::{BattleCommand, RuleOp},
        },
    };

    crate::test_support::init_config();
    let fight = healing_taken_fight(&[4150001]);
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let mut behavior = ParsedBehavior::new(20016, "HealCantCrit", vec![1, 101, 300]);
    behavior.config_effect = 20016;

    let emit_amount = |event: Option<&BattleEvent>| {
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: -1,
                source_team: 2,
                target_uid: -1,
                active_skill_id: 22301843,
                transfer_count: 1,
                event,
                managers: &managers,
                pool: &pool,
                determinism: &mut RoundDeterminism::default(),
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &behavior,
        )
        .unwrap();
        match ops.as_slice() {
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal)))] => heal.amount,
            other => panic!("expected one Heal command, got {other:?}"),
        }
    };

    // Regular non-death HealCantCrit applies Burn (-15% healing taken).
    assert_eq!(emit_amount(None), 255);

    // EntityDied HealCantCrit bypasses healing modifiers.
    let died = BattleEvent::EntityDied(EntityDiedEvent {
        source_uid: 10,
        target_uid: -1,
    });
    assert_eq!(emit_amount(Some(&died)), 300);
}
