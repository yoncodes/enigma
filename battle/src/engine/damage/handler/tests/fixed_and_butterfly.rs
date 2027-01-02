use super::*;

#[test]
fn configured_attribute_damage_uses_the_targets_max_hp_as_genesis_damage() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(42, 1, 1, 1_000, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                current_hp: Some(2_000),
                attr: Some(HeroAttribute {
                    hp: Some(2_000),
                    ..Default::default()
                }),
                ..entity(-1, 2, 1, 100, 100)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext {
        active_skill_id: 100,
        ..Default::default()
    };
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(10006, "Damage"),
        vec![1, AttrId::Hp.id(), 100],
        Vec::new(),
    );

    assert!(matches!(
        crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 42,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 100,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        ),
        Some(ops) if matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(HpDamage {
                source_uid: 42,
                target_uid: -1,
                amount: 200,
                effect_kind: DamageEffectKind::Genesis,
                hurt: HurtInfoData {
                    skill_id: 100,
                    damage_from: HurtDamageFromType::SkillEffect,
                    ..
                },
                ..
            })))]
        )
    ));
}
#[test]
fn butterfly_damage_uses_allied_round_skill_damage_and_capped_lingering_glow() {
    use crate::engine::{
        manager::gauge::{GaugeCommand, GaugeOperation},
        mechanic::lingering_glow,
        skill::rule::{DefinitionKey, RuleDomain},
    };

    init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(1), entity(2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60282, "ButterflyDamage"),
    };
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            lingering_glow::key(1),
            GaugeOperation::Enable { max: Some(1_000) },
        ))
        .unwrap();
    let skill_damage = |source_uid, amount| {
        HpCommand::Damage(HpDamage {
            origin,
            source_uid,
            target_uid: -1,
            amount,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: source_uid,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 1,
                skill_id: 1,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Damage as i32,
                display_amount: None,
            },
            leech: None,
        })
    };
    managers.execute_hp(skill_damage(1, 1_000)).unwrap();
    managers.execute_hp(skill_damage(2, 500)).unwrap();
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext {
        active_skill_id: 31390118,
        ..Default::default()
    };
    for (glow, args, expected) in [
        (465_300, [30, 100_000, 7, 600_000], 93),
        (0, [50, 100, 50, 750], 600),
        (334_700, [30, 100_000, 7, 600_000], 108),
    ] {
        if glow > 0 {
            managers
                .execute_gauge(GaugeCommand::new(
                    origin,
                    lingering_glow::key(1),
                    GaugeOperation::AccumulateRawValue {
                        amount: glow,
                        stream: 60282,
                    },
                ))
                .unwrap();
        }
        let behavior = ParsedBehavior::from_spec(
            BehaviorSpec::new(60282, "ButterflyDamage"),
            args.to_vec(),
            Vec::new(),
        );
        let ops = crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 1,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 31390118,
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
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(HpDamage {
                amount,
                effect_kind: DamageEffectKind::Genesis,
                hurt: HurtInfoData {
                    damage_from: HurtDamageFromType::SkillEffect,
                    ..
                },
                ..
            })))] if *amount == expected
        ));
    }
}

#[test]
fn attribute_damage_uses_each_configured_basis_without_changing_kill_credit() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 1, 1, 400, 200),
                entity(11, 1, 1, 750, 100),
                entity(12, 1, 1, 900, 50),
            ],
            sp_entitys: vec![FightEntityInfo {
                position: Some(5),
                ..entity(14, 1, 1, 2200, 50)
            }],
            sub_entitys: vec![FightEntityInfo {
                position: Some(-1),
                ..entity(13, 1, 1, 1800, 50)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                current_hp: Some(2000),
                attr: Some(HeroAttribute {
                    hp: Some(2000),
                    attack: Some(5000),
                    ..Default::default()
                }),
                ..entity(-1, 2, 1, 5000, 200)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.lose(10, 200, 0, None);
    managers.hp.lose(12, 1000, 0, None);
    managers.hp.lose(-1, 800, 0, None);
    let pool = TargetPool::from_fight(&fight);
    assert!(pool.is_special(14));
    assert!(!pool.main_allies(10).iter().any(|ally| ally.uid == 14));
    let mut supported = fight.clone();
    supported.attacker.as_mut().unwrap().sp_entitys[0].skill_group1 = vec![30610111];
    let combatants = TargetPool::from_fight(&supported);
    assert!(combatants.main_allies(10).iter().any(|ally| ally.uid == 14));
    for (mode, attr, rate, expected) in [
        (0, 99, 50, 10),
        (0, 101, 80, 80),
        (0, 102, 500, 200),
        (0, 103, 750, 150),
        (1, 100, 200, 240),
        (1, 101, 200, 400),
        (2, 102, 2000, 1500),
    ] {
        let behavior = ParsedBehavior::new(10006, "Damage", vec![mode, attr, rate]);
        assert!(supports_attribute_damage(&behavior));
        let ops = crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 71600024,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut crate::engine::runtime::determinism::RoundDeterminism::with_seed(
                    421,
                ),
                modifiers: &mut crate::engine::skill::action::SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &behavior,
        )
        .unwrap();
        let [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(hit)))] = ops.as_slice() else {
            panic!("expected one hit")
        };
        assert_eq!(
            (hit.source_uid, hit.target_uid, hit.amount),
            (10, -1, expected),
            "{mode} {attr}"
        );
        assert_eq!(hit.effect_kind, DamageEffectKind::Genesis);
    }
}
