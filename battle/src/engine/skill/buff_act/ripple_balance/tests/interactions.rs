use crate::engine::{
    fight::versions::{FightVersion, FightWireSchema, WireProfile},
    manager::{
        BattleManagers,
        hp::{
            DamageEffectKind, DamageImmunity, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData,
        },
    },
    packet::timeline,
    runtime::{
        change::BattleChange,
        record::{FrameOwner, FrameTrigger, push_change, push_root},
    },
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};
use sonettobuf::{
    BuffActInfo, BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute,
    fight_hurt_info::ImmunityFromType,
};

#[test]
fn ripple_balance_mitigates_poison_origin_damage_tick() {
    crate::test_support::init_config();
    use crate::engine::manager::hp::{DamageEffectKind, HpDamage};
    use sonettobuf::effect_type_enum::EffectType;

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(100),
                    buff_id: Some(31570001),
                    from_uid: Some(20),
                    act_info: vec![BuffActInfo {
                        act_id: Some(1153),
                        param: vec![453],
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let poison_damage = |amount| {
        HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(803, "Poison"),
            },
            source_uid: -1,
            target_uid: 10,
            amount,
            effect_kind: DamageEffectKind::Genesis,
            config_effect: 0,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: -1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: 803,
                buff_uid: 1177,
                hurt_effect_type: EffectType::Origindamage as i32,
                display_amount: None,
            },
            leech: None,
        })
    };
    let project = |changes: &crate::engine::manager::hp::HpChanges| {
        let mut frames = Vec::new();
        let frame = push_root(&mut frames, FrameOwner::Command, FrameTrigger::Active);
        push_change(
            &mut frames,
            &frame,
            BattleChange::Hp(Box::new(changes.clone())),
        );
        timeline::project(
            &frames,
            WireProfile {
                version: FightVersion::V7,
                schema: FightWireSchema::V3_9,
                ..Default::default()
            },
        )
        .unwrap()
    };

    // Below threshold (393 < 453): negated to 0 with Narcissus immunity and Ripple preserved.
    let mut managers = BattleManagers::seeded(&fight);
    let mitigated = managers.execute_rule_hp(poison_damage(393)).unwrap();
    assert_eq!(mitigated.changes.applied_damage(), 0);
    assert_eq!(
        mitigated.changes.damage_immunity,
        Some(DamageImmunity::RippleBalance)
    );
    assert_eq!(managers.hp.current(10), 10_000);
    assert_eq!(
        managers.buff.snapshot(10, 100).unwrap().act_info[0].param,
        [453]
    );
    let steps = project(&mitigated.changes);
    let effect = &steps[0].act_effect[0];
    let hurt = effect.hurt_info.as_ref().unwrap();
    assert_eq!(effect.effect_type, Some(EffectType::Origindamage as i32));
    assert_eq!(effect.buff_act_id, Some(803));
    assert_eq!(effect.effect_num, Some(0));
    assert_eq!(hurt.damage, Some(0));
    assert_eq!(hurt.reduce_hp, Some(0));
    assert_eq!(
        hurt.immunity_from_type,
        Some(ImmunityFromType::Narcissus as i32)
    );

    // Break-through (>= 453): 1873 reduced by 30% to 1312 and Ripple removed.
    let mut managers = BattleManagers::seeded(&fight);
    let broken = managers.execute_rule_hp(poison_damage(1873)).unwrap();
    assert_eq!(broken.changes.applied_damage(), 1312);
    assert_eq!(managers.hp.current(10), 10_000 - 1312);
    assert!(managers.buff.snapshot(10, 100).is_none());
    let steps = project(&broken.changes);
    let effect = &steps[0].act_effect[0];
    let hurt = effect.hurt_info.as_ref().unwrap();
    assert_eq!(effect.effect_type, Some(EffectType::Origindamage as i32));
    assert_eq!(effect.buff_act_id, Some(803));
    assert_eq!(effect.effect_num, Some(1312));
    assert_eq!(hurt.damage, Some(1312));
    assert_eq!(hurt.reduce_hp, Some(-1312));
}

#[test]
fn ripple_immune_skill_hit_engages_personal_shield_and_earns_riposte_credit() {
    crate::test_support::init_config();
    use crate::engine::{
        fight::versions::AbsorbHurtMapLayout, manager::hp::ShieldChange,
        skill::buff_act::shield_counter,
    };

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                shield_value: Some(500),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        uid: Some(100),
                        buff_id: Some(31570001),
                        from_uid: Some(10),
                        act_info: vec![BuffActInfo {
                            act_id: Some(1153),
                            param: vec![800],
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(101),
                        buff_id: Some(30941151),
                        from_uid: Some(10),
                        duration: Some(2),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(102),
                        buff_id: Some(30941181),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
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
    let immune = managers
        .execute_rule_hp(HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(40211111, "A Plant"),
            },
            source_uid: -1,
            target_uid: 10,
            amount: 799,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: -1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: -1,
                skill_id: 40211111,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 2,
                display_amount: None,
            },
            leech: None,
        }))
        .unwrap();
    assert_eq!(
        immune.changes.shield_absorbed,
        Some(ShieldChange {
            target_uid: 10,
            buff_uid: 101,
            before: 500,
            after: 500,
            absorbed: 0,
        })
    );
    assert_eq!(managers.hp.shield(10), 500);

    assert_eq!(immune.shield_counter_credits.len(), 1);
    assert_eq!(immune.shield_counter_credits[0].owner_uid, 10);
    assert_eq!(immune.shield_counter_credits[0].buff_uid, 102);
    assert_eq!(immune.shield_counter_credits[0].buff_id, 30941181);

    let credits = shield_counter::credits(&managers, &immune.changes);
    assert_eq!(credits.len(), 1);
    assert_eq!(credits[0].owner_uid, 10);
    assert_eq!(credits[0].buff_uid, 102);
    assert_eq!(credits[0].buff_id, 30941181);

    let mut frames = Vec::new();
    let frame = push_root(&mut frames, FrameOwner::Command, FrameTrigger::Active);
    push_change(
        &mut frames,
        &frame,
        BattleChange::Hp(Box::new(immune.changes.clone())),
    );
    let steps = timeline::project(
        &frames,
        WireProfile {
            version: FightVersion::V7,
            schema: FightWireSchema::V3_9,
            absorb: AbsorbHurtMapLayout::ThreeMaps,
        },
    )
    .unwrap();
    let hurt = steps[0].act_effect[0].hurt_info.as_ref().unwrap();
    assert_eq!(
        hurt.absorb_hurt_param.as_deref(),
        Some(
            r#"{"consumeFakeHpBuffMap":"","reduceTeamShareShieldBuffMap":"","reduceShieldBuffMap":"101#0"}"#
        )
    );
}

#[test]
fn leech_skips_ripple_immune_and_fully_shielded_hits_but_keeps_post_shield_and_overkill_damage() {
    crate::test_support::init_config();
    let damage_cmd = |target_uid, amount| {
        HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(100, "Skill"),
            },
            source_uid: 10,
            target_uid,
            amount,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: 10,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: -1,
                skill_id: 100,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 2,
                display_amount: None,
            },
            leech: Some(crate::engine::manager::hp::HpLeech {
                rate: 500,
                efficacy: 1_000,
                hit_amount: amount,
            }),
        })
    };

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(31570001),
                        from_uid: Some(-1),
                        act_info: vec![BuffActInfo {
                            act_id: Some(1153),
                            param: vec![800],
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    shield_value: Some(1_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    team_type: Some(2),
                    current_hp: Some(200),
                    attr: Some(HeroAttribute {
                        hp: Some(200),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);

    // 1. RippleBalance-immune hit emits no leech.
    let immune = managers.execute_rule_hp(damage_cmd(-1, 799)).unwrap();
    assert!(immune.pending_leech.is_none());
    assert_eq!(managers.hp.current(10), 1_000);

    // 2. Fully shielded hit emits no leech.
    let fully_shielded = managers.execute_rule_hp(damage_cmd(-2, 600)).unwrap();
    assert!(fully_shielded.pending_leech.is_none());
    assert_eq!(managers.hp.current(10), 1_000);

    // 3. Partially shielded hit (400 shield left vs 1000 damage -> 600 post-shield) leeches from 600 -> 300.
    let partially_shielded = managers.execute_rule_hp(damage_cmd(-2, 1_000)).unwrap();
    assert_eq!(managers.hp.current(10), 1_000);
    let leech = managers
        .commit_hit_leech(partially_shielded.pending_leech.expect("leech"))
        .expect("committed leech");
    assert_eq!(leech.hp.map(|hp| hp.delta), Some(300));
    assert_eq!(managers.hp.current(10), 1_300);

    // 4. Unshielded overkill (2000 vs 200 HP) leeches from full 2000 -> 1000.
    let overkill = managers.execute_rule_hp(damage_cmd(-3, 2_000)).unwrap();
    assert_eq!(managers.hp.current(10), 1_300);
    let leech = managers
        .commit_hit_leech(overkill.pending_leech.expect("leech"))
        .expect("committed leech");
    assert_eq!(leech.hp.map(|hp| hp.delta), Some(1_000));
    assert_eq!(managers.hp.current(10), 2_300);
}

#[test]
fn ripple_balance_mitigates_skill_effect_origin_damage_and_preserves_shield() {
    crate::test_support::init_config();
    use sonettobuf::effect_type_enum::EffectType;

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                shield_value: Some(2_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        buff_id: Some(30941121),
                        uid: Some(1161),
                        from_uid: Some(10),
                        duration: Some(2),
                        ..Default::default()
                    },
                    BuffInfo {
                        buff_id: Some(31570001),
                        uid: Some(100),
                        from_uid: Some(20),
                        act_info: vec![sonettobuf::BuffActInfo {
                            act_id: Some(1153),
                            param: vec![2_500],
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-9),
                team_type: Some(2),
                current_hp: Some(50_000),
                attr: Some(HeroAttribute {
                    hp: Some(50_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let origin_damage = |amount| {
        HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(30014, "OriginDamage"),
            },
            source_uid: -9,
            target_uid: 10,
            amount,
            effect_kind: DamageEffectKind::Genesis,
            config_effect: 30014,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: -9,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 6302242,
                skill_id: 40211111,
                damage_from: HurtDamageFromType::SkillEffect,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Origindamage as i32,
                display_amount: Some(amount),
            },
            leech: None,
        })
    };

    // Below threshold (1_222 < 2_500): negated to 0 with Narcissus immunity, shield untouched (1161#0), Ripple kept.
    let mut managers = BattleManagers::seeded(&fight);
    let immune = managers.execute_rule_hp(origin_damage(1_222)).unwrap();
    assert_eq!(immune.changes.applied_damage(), 0);
    assert_eq!(
        immune.changes.damage_immunity,
        Some(DamageImmunity::RippleBalance)
    );
    assert_eq!(managers.hp.shield(10), 2_000);
    assert_eq!(managers.hp.current(10), 10_000);
    assert_eq!(
        managers.buff.snapshot(10, 100).unwrap().act_info[0].param,
        [2_500]
    );
    let mut frames = Vec::new();
    let frame = push_root(&mut frames, FrameOwner::Command, FrameTrigger::Active);
    push_change(
        &mut frames,
        &frame,
        BattleChange::Hp(Box::new(immune.changes.clone())),
    );
    let steps = timeline::project(
        &frames,
        WireProfile {
            version: FightVersion::V7,
            schema: FightWireSchema::V3_9,
            ..Default::default()
        },
    )
    .unwrap();
    let hurt = steps[0].act_effect[0].hurt_info.as_ref().unwrap();
    assert_eq!(hurt.damage, Some(0));
    assert_eq!(hurt.reduce_hp, Some(0));
    assert_eq!(
        hurt.immunity_from_type,
        Some(ImmunityFromType::Narcissus as i32)
    );
    assert_eq!(
        hurt.absorb_hurt_param.as_deref(),
        Some(
            r#"{"consumeFakeHpBuffMap":"","reduceTeamShareShieldBuffMap":"","reduceShieldBuffMap":"1161#0"}"#
        )
    );

    // Break-through (>= 2_500): 3_000 reduced by 30% to 2_100 (2_000 shield + 100 HP), Ripple consumed.
    let mut managers = BattleManagers::seeded(&fight);
    let broken = managers.execute_rule_hp(origin_damage(3_000)).unwrap();
    assert_eq!(broken.changes.applied_damage(), 2_100);
    assert_eq!(managers.hp.shield(10), 0);
    assert_eq!(managers.hp.current(10), 9_900);
    assert!(managers.buff.snapshot(10, 100).is_none());
}
