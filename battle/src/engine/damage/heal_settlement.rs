use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        hp::{HpCommand, HpHeal, HpHealKind},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        behavior::rate::{RateRuntime, damage_heal_attribute_delta},
        effect::SkillEffectCatalog,
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        target::{TargetContext, TargetPool},
    },
};

const ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(1, "DamageHealSettlement"),
};

pub fn take_settlement_rule_ops(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    team: i32,
) -> Vec<RuleOp> {
    let damage_taken = managers
        .hp
        .take_damage_taken_for(|uid| managers.entity.team_type(uid) == Some(team));
    damage_taken
        .into_iter()
        .filter_map(|(target_uid, damage)| {
            let passive_delta = damage_heal_attribute_delta(
                target_uid,
                RateRuntime {
                    effects: catalog,
                    managers,
                    pool,
                    context,
                },
                determinism,
            );
            let rate = managers
                .origin_attribute(target_uid, AttrId::DmgHeal)
                .saturating_add(passive_delta)
                .max(0);
            let base = damage.saturating_mul(rate) / 1000;
            let amount =
                super::handler::heal::modified_for(base, 0, target_uid, managers, &[], None);
            (managers.hp.current(target_uid) > 0 && amount > 0).then_some(RuleOp::Command(
                BattleCommand::Hp(HpCommand::Heal(HpHeal {
                    origin: ORIGIN,
                    source_uid: target_uid,
                    target_uid,
                    amount,
                    config_effect: 0,
                    kind: HpHealKind::DamageHeal,
                })),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute, HeroSpAttribute};

    use super::*;

    fn take_ops(managers: &mut BattleManagers, fight: &Fight, team: i32) -> Vec<RuleOp> {
        let pool = TargetPool::from_fight(fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        take_settlement_rule_ops(
            managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            team,
        )
    }

    #[test]
    fn damage_heal_settlement_uses_all_damage_taken_then_clears_the_round_total() {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(500),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers.attribute.override_sp(
            10,
            &HeroSpAttribute {
                revive: Some(100),
                ..Default::default()
            },
        );
        managers.hp.set_shield(10, 600);
        assert_eq!(managers.hp.absorb_shield(10, 600).unwrap().absorbed, 600);
        assert_eq!(managers.hp.lose(10, 50, 0, None).unwrap().delta, -50);

        let ops = take_ops(&mut managers, &fight, 1);
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(
                HpHeal {
                    target_uid: 10,
                    amount: 65,
                    ..
                }
            )))]
        ));
        assert!(take_ops(&mut managers, &fight, 1).is_empty());
    }

    #[test]
    fn damage_heal_settlement_drains_only_the_starting_side() {
        let entity = |uid| FightEntityInfo {
            uid: Some(uid),
            current_hp: Some(500),
            attr: Some(HeroAttribute {
                hp: Some(1_000),
                ..Default::default()
            }),
            ..Default::default()
        };
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![entity(10)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-4)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        for uid in [10, -4] {
            managers.attribute.override_sp(
                uid,
                &HeroSpAttribute {
                    revive: Some(100),
                    ..Default::default()
                },
            );
        }
        assert_eq!(managers.hp.lose(10, 200, 0, None).unwrap().delta, -200);
        assert_eq!(managers.hp.lose(-4, 300, 0, None).unwrap().delta, -300);

        let defender_ops = take_ops(&mut managers, &fight, 2);
        assert!(matches!(
            defender_ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(
                HpHeal {
                    target_uid: -4,
                    amount: 30,
                    ..
                }
            )))]
        ));
        assert!(take_ops(&mut managers, &fight, 2).is_empty());

        let attacker_ops = take_ops(&mut managers, &fight, 1);
        assert!(matches!(
            attacker_ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(
                HpHeal {
                    target_uid: 10,
                    amount: 20,
                    ..
                }
            )))]
        ));
        assert!(take_ops(&mut managers, &fight, 1).is_empty());
    }

    #[test]
    fn damage_heal_settlement_applies_burn_healing_taken_modifier() {
        crate::test_support::init_config();
        let fight = Fight {
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-4),
                    current_hp: Some(257_463),
                    attr: Some(HeroAttribute {
                        hp: Some(257_463),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(1105),
                        buff_id: Some(4_150_001),
                        duration: Some(0),
                        count: Some(1),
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
        managers.attribute.override_sp(
            -4,
            &HeroSpAttribute {
                revive: Some(100),
                ..Default::default()
            },
        );
        assert_eq!(
            managers.hp.lose(-4, 213_021, 0, None).unwrap().delta,
            -213_021
        );

        let ops = take_ops(&mut managers, &fight, 2);
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(
                HpHeal {
                    target_uid: -4,
                    amount: 18_106,
                    ..
                }
            )))]
        ));
    }

    #[test]
    fn damage_heal_settlement_applies_round_start_status_category_type_penalty() {
        crate::test_support::init_config();
        let run = |extra_buffs: &[i32]| {
            let mut buffs = vec![BuffInfo {
                uid: Some(100),
                buff_id: Some(23421),
                duration: Some(-1),
                count: Some(1),
                ..Default::default()
            }];
            for (index, &buff_id) in extra_buffs.iter().enumerate() {
                buffs.push(BuffInfo {
                    uid: Some(101 + index as i64),
                    buff_id: Some(buff_id),
                    duration: Some(2),
                    count: Some(1),
                    ..Default::default()
                });
            }
            let fight = Fight {
                defender: Some(FightTeam {
                    entitys: vec![FightEntityInfo {
                        uid: Some(-4),
                        team_type: Some(2),
                        current_hp: Some(500),
                        attr: Some(HeroAttribute {
                            hp: Some(1_000),
                            ..Default::default()
                        }),
                        passive_skill: vec![2342],
                        buffs,
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            };
            let pool = TargetPool::from_fight(&fight);
            let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
            assert!(
                catalog.issues(2342).is_empty(),
                "2342 should parse cleanly: {:?}",
                catalog.issues(2342)
            );
            let mut managers = BattleManagers::seeded(&fight);
            let mut determinism = RoundDeterminism::default();
            assert_eq!(managers.hp.lose(-4, 400, 0, None).unwrap().delta, -400);
            let ops = take_settlement_rule_ops(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext::default(),
                2,
            );
            match ops.as_slice() {
                [] => 0,
                [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal)))] => heal.amount,
                other => panic!("unexpected heal ops: {other:?}"),
            }
        };

        // Base +30% DMG Heal on 400 damage = 120; Stats Up (with includeTypes=4) does not reduce it.
        assert_eq!(run(&[]), 120);
        assert_eq!(run(&[52720301]), 120);
        // 1 debuff type (-15% -> +15% = 60); two buffs sharing typeId 2001 still count as 1 type.
        assert_eq!(run(&[710801]), 60);
        assert_eq!(run(&[710801, 710802]), 60);
        // 2 distinct debuff types (-30% -> 0%) and 3 distinct types (-45% clamped to 0%) heal nothing.
        assert_eq!(run(&[710801, 4081]), 0);
        assert_eq!(run(&[710801, 4081, 4021]), 0);
    }

    #[test]
    fn damage_heal_settlement_ignores_holder_healing_done() {
        crate::test_support::init_config();
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(11_035),
                    attr: Some(HeroAttribute {
                        hp: Some(11_373),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(1067),
                        buff_id: Some(30870302),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers.attribute.override_sp(
            10,
            &HeroSpAttribute {
                revive: Some(100),
                heal: Some(380),
                ..Default::default()
            },
        );
        assert_eq!(managers.hp.lose(10, 338, 0, None).unwrap().delta, -338);

        let ops = take_ops(&mut managers, &fight, 1);
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(
                HpHeal {
                    target_uid: 10,
                    amount: 33,
                    kind: HpHealKind::DamageHeal,
                    ..
                }
            )))]
        ));
    }

    #[test]
    fn damage_heal_settlement_does_not_emit_heal_resolved_event() {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(500),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers.attribute.override_sp(
            10,
            &HeroSpAttribute {
                revive: Some(100),
                ..Default::default()
            },
        );
        assert_eq!(managers.hp.lose(10, 400, 0, None).unwrap().delta, -400);

        let ops = take_ops(&mut managers, &fight, 1);
        let [RuleOp::Command(BattleCommand::Hp(command))] = ops.as_slice() else {
            panic!("expected single HpCommand::Heal, got {ops:?}");
        };
        let execution = managers.execute_rule_hp(*command).unwrap();
        assert_eq!(execution.changes.hp.unwrap().effect_type, 0);
        assert!(!execution.events().iter().any(|event| matches!(
            event,
            crate::engine::event::payload::BattleEvent::HealResolved(_)
        )));
    }
}
