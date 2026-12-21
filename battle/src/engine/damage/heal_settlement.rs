use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        hp::{HpCommand, HpHeal, HpHealKind},
    },
    skill::rule::{
        CommandOrigin, DefinitionKey, RuleDomain,
        output::{BattleCommand, RuleOp},
    },
};

const ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(1, "DamageHealSettlement"),
};

pub fn take_settlement_rule_ops(managers: &mut BattleManagers, team: i32) -> Vec<RuleOp> {
    let damage_taken = managers
        .hp
        .take_damage_taken_for(|uid| managers.entity.team_type(uid) == Some(team));
    damage_taken
        .into_iter()
        .filter_map(|(target_uid, damage)| {
            let rate = managers
                .origin_attribute(target_uid, AttrId::DmgHeal)
                .max(0);
            let base = damage.saturating_mul(rate) / 1000;
            let amount =
                super::handler::heal::modified(base, target_uid, target_uid, managers, &[]);
            (managers.hp.current(target_uid) > 0 && amount > 0).then_some(RuleOp::Command(
                BattleCommand::Hp(HpCommand::Heal(HpHeal {
                    origin: ORIGIN,
                    source_uid: target_uid,
                    target_uid,
                    amount,
                    config_effect: 0,
                    kind: HpHealKind::Normal,
                })),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute, HeroSpAttribute};

    use super::*;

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

        let ops = take_settlement_rule_ops(&mut managers, 1);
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
        assert!(take_settlement_rule_ops(&mut managers, 1).is_empty());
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

        let defender_ops = take_settlement_rule_ops(&mut managers, 2);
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
        assert!(take_settlement_rule_ops(&mut managers, 2).is_empty());

        let attacker_ops = take_settlement_rule_ops(&mut managers, 1);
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
        assert!(take_settlement_rule_ops(&mut managers, 1).is_empty());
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

        let ops = take_settlement_rule_ops(&mut managers, 2);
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
}
