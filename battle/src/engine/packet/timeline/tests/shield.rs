use super::*;

#[test]
fn fully_absorbed_damage_projects_shield_then_zero_damage() {
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(123, "SkillDamage"),
    };
    let effects = project_change_for_test(&BattleChange::Hp(Box::new(HpChanges {
        origin,
        source_uid: 1,
        target_uid: 10,
        damage_immunity: None,
        publishes_hit: true,
        damage: Some(DamageRecord {
            amount: 40,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt_merge_flag: 0,
            hurt: HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: true,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 123,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Damage as i32,
                display_amount: None,
            },
        }),
        fake_hp_consumed: None,
        team_shared_shield_present: false,
        team_shared_shield_absorbed: None,
        team_shared_shield_removed: None,
        shield_broken: None,
        post_damage_expiry: None,
        shared_hurt: None,
        shield_absorbed: Some(ShieldChange {
            target_uid: 10,
            buff_uid: 77,
            before: 100,
            absorbed: 40,
            after: 60,
        }),
        shield_granted: None,
        max_hp: None,
        hp: None,
        requested_loss: None,
        toughness: None,
        kill: None,
        death: None,
        next_segment: None,
        leech: None,
    })))
    .unwrap();

    assert_eq!(effects.len(), 2);
    assert_eq!(effects[0].effect_type, Some(EffectType::Shield as i32));
    assert_eq!(effects[0].effect_num, Some(60));
    assert_eq!(effects[1].effect_type, Some(EffectType::Damage as i32));
    assert_eq!(effects[1].effect_num, Some(0));
    assert_eq!(effects[1].hurt_info.as_ref().unwrap().damage, Some(0));
}

#[test]
fn version_seven_embeds_shield_and_zero_fake_hp_consumption_in_hurt_info() {
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(123, "SkillDamage"),
    };
    let change = BattleChange::Hp(Box::new(HpChanges {
        origin,
        source_uid: 1,
        target_uid: 10,
        damage_immunity: None,
        publishes_hit: true,
        damage: Some(DamageRecord {
            amount: 40,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt_merge_flag: 0,
            hurt: HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 123,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Damage as i32,
                display_amount: None,
            },
        }),
        fake_hp_consumed: Some(crate::engine::manager::hp::FakeHpConsumption {
            buff_uid: 1072,
            consumed: 0,
        }),
        team_shared_shield_present: false,
        team_shared_shield_absorbed: None,
        team_shared_shield_removed: None,
        shield_broken: None,
        post_damage_expiry: None,
        shared_hurt: None,
        shield_absorbed: Some(ShieldChange {
            target_uid: 10,
            buff_uid: 77,
            before: 100,
            absorbed: 40,
            after: 60,
        }),
        shield_granted: None,
        max_hp: None,
        hp: None,
        requested_loss: None,
        toughness: None,
        kill: None,
        death: None,
        next_segment: None,
        leech: None,
    }));
    let effects = project_change(
        &change,
        true,
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::default(),
            ..WireProfile::default()
        },
    )
    .unwrap();

    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].effect_type, Some(EffectType::Damage as i32));
    assert_eq!(effects[0].effect_num, Some(0));
    assert_eq!(effects[0].hurt_info.as_ref().unwrap().damage, Some(40));
    assert_eq!(
        effects[0]
            .hurt_info
            .as_ref()
            .unwrap()
            .absorb_hurt_param
            .as_deref(),
        Some(
            r#"{"consumeFakeHpBuffMap":"1072#0","reduceTeamShareShieldBuffMap":"","reduceShieldBuffMap":"77#40"}"#
        )
    );

    let two_map = project_change(
        &change,
        true,
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::TwoMaps,
            ..WireProfile::default()
        },
    )
    .unwrap();
    assert_eq!(
        two_map[0]
            .hurt_info
            .as_ref()
            .unwrap()
            .absorb_hurt_param
            .as_deref(),
        Some(r#"{"reduceTeamShareShieldBuffMap":"","reduceShieldBuffMap":"77#40"}"#)
    );
}

#[test]
fn version_seven_embeds_team_shared_shield_consumption_in_hurt_info() {
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(123, "SkillDamage"),
    };
    let effects = project_change(
        &BattleChange::Hp(Box::new(HpChanges {
            origin,
            source_uid: 1,
            target_uid: 10,
            damage_immunity: None,
            publishes_hit: true,
            damage: Some(DamageRecord {
                amount: 418,
                config_effect: -1,
                effect_kind: DamageEffectKind::Normal,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt_merge_flag: 0,
                hurt: HurtInfoData {
                    from_uid: 1,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 123,
                    damage_from: HurtDamageFromType::Skill,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: EffectType::Damage as i32,
                    display_amount: None,
                },
            }),
            fake_hp_consumed: None,
            team_shared_shield_present: true,
            team_shared_shield_absorbed: Some(
                crate::engine::manager::hp::TeamSharedShieldAbsorption {
                    buff_uid: 77,
                    owner_uid: 11,
                    buff_act_id: 1125,
                    before: 1_000,
                    consumed: 349,
                    absorbed: 418,
                    after: 651,
                },
            ),
            team_shared_shield_removed: None,
            shield_broken: None,
            post_damage_expiry: None,
            shared_hurt: None,
            shield_absorbed: None,
            shield_granted: None,
            max_hp: None,
            hp: None,
            requested_loss: None,
            toughness: None,
            kill: None,
            death: None,
            next_segment: None,
            leech: None,
        })),
        true,
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::default(),
            ..WireProfile::default()
        },
    )
    .unwrap();

    assert_eq!(effects.len(), 1);
    assert_eq!(
        effects[0]
            .hurt_info
            .as_ref()
            .unwrap()
            .absorb_hurt_param
            .as_deref(),
        Some(
            r#"{"consumeFakeHpBuffMap":"","reduceTeamShareShieldBuffMap":"77#349","reduceShieldBuffMap":""}"#
        )
    );
}

#[test]
fn reduce_hp_wire_value_is_gated_by_fight_protocol_version() {
    let change = BattleChange::Hp(Box::new(HpChanges {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(123, "SkillDamage"),
        },
        source_uid: 1,
        target_uid: 10,
        damage_immunity: None,
        publishes_hit: true,
        damage: None,
        fake_hp_consumed: None,
        team_shared_shield_present: false,
        team_shared_shield_absorbed: None,
        team_shared_shield_removed: None,
        shield_broken: None,
        post_damage_expiry: None,
        shared_hurt: None,
        shield_absorbed: None,
        shield_granted: None,
        max_hp: None,
        hp: Some(HpChange {
            target_uid: 10,
            before: 100,
            delta: -40,
            after: 60,
            max: 100,
            config_effect: -1,
            hurt: Some(HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: -40,
                effect_id: 0,
                skill_id: 123,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Damage as i32,
                display_amount: Some(40),
            }),
            assassinate: false,
            effect_type: 0,
            display_amount: Some(40),
            hurt_merge_flag: 0,
            deadly_poison: None,
        }),
        requested_loss: None,
        toughness: None,
        kill: None,
        death: None,
        next_segment: None,
        leech: None,
    }));

    let v6 = project_change_with_reduce_hp(&change, FightVersion::V6.writes_reduce_hp()).unwrap();
    let v7 = project_change_with_reduce_hp(&change, FightVersion::V7.writes_reduce_hp()).unwrap();

    assert_eq!(v6[0].hurt_info.as_ref().unwrap().reduce_hp, Some(0));
    assert_eq!(v7[0].hurt_info.as_ref().unwrap().reduce_hp, Some(-40));

    let v6 = project_change(
        &change,
        FightVersion::V6.writes_reduce_hp(),
        WireProfile {
            version: FightVersion::V6,
            absorb: AbsorbHurtMapLayout::default(),
            ..WireProfile::default()
        },
    )
    .unwrap();
    let v7 = project_change(
        &change,
        FightVersion::V7.writes_reduce_hp(),
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::default(),
            ..WireProfile::default()
        },
    )
    .unwrap();
    assert_eq!(v6[0].hurt_info.as_ref().unwrap().absorb_hurt_param, None);
    assert_eq!(v6[0].hurt_info.as_ref().unwrap().toughness_value, None);
    assert_eq!(v6[0].hurt_info.as_ref().unwrap().toughness_point, None);
    assert_eq!(v6[0].hurt_info.as_ref().unwrap().broken, None);
    assert_eq!(v6[0].hurt_info.as_ref().unwrap().hurt_merge_flag, None);
    assert_eq!(v6[0].hurt_info.as_ref().unwrap().critical, None);
    assert_eq!(v6[0].hurt_info.as_ref().unwrap().reduce_shield, Some(0));
    assert_eq!(v7[0].hurt_info.as_ref().unwrap().toughness_value, Some(0));
    assert_eq!(v7[0].hurt_info.as_ref().unwrap().toughness_point, Some(0));
    assert_eq!(v7[0].hurt_info.as_ref().unwrap().broken, Some(false));
    assert_eq!(v7[0].hurt_info.as_ref().unwrap().hurt_merge_flag, Some(0));
    assert_eq!(v7[0].hurt_info.as_ref().unwrap().critical, None);
    assert_eq!(v7[0].hurt_info.as_ref().unwrap().reduce_shield, None);
    assert_eq!(
        v7[0]
            .hurt_info
            .as_ref()
            .unwrap()
            .absorb_hurt_param
            .as_deref(),
        Some(
            r#"{"consumeFakeHpBuffMap":"","reduceTeamShareShieldBuffMap":"","reduceShieldBuffMap":""}"#
        )
    );
    let v7_two_map = project_change(
        &change,
        FightVersion::V7.writes_reduce_hp(),
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::TwoMaps,
            ..WireProfile::default()
        },
    )
    .unwrap();
    assert_eq!(
        v7_two_map[0]
            .hurt_info
            .as_ref()
            .unwrap()
            .absorb_hurt_param
            .as_deref(),
        Some(r#"{"reduceTeamShareShieldBuffMap":"","reduceShieldBuffMap":""}"#)
    );
}

#[test]
fn shield_transaction_projects_only_changed_carrier_and_shield_values() {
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
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let command = ShieldCommand {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60183, "SupplyShield2"),
        },
        source_uid: 10,
        target_uid: 10,
        buff_id: 31170002,
        attribute_owner: crate::engine::manager::shield::ShieldAttributeOwner::Source,
        amount_attr: crate::engine::entity::attr::AttrId::Attack,
        amount_rate: 1_500,
        multiplier_bonus: None,
        cap: crate::engine::manager::shield::ShieldCap::Attribute {
            attr: crate::engine::entity::attr::AttrId::Attack,
            rate: 6_500,
        },
        scope: crate::engine::manager::shield::ShieldScope::Entity,
        carrier_uid: crate::engine::manager::shield::ShieldCarrierUid::Definition,
        carrier_duration: crate::engine::manager::shield::ShieldCarrierDuration::Refresh,
    };
    let changes = crate::engine::manager::shield::execute(&mut managers, command).unwrap();

    let effects = project_change_for_test(&BattleChange::Shield(Box::new(changes))).unwrap();

    assert_eq!(effects.len(), 4);
    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            EffectType::Buffadd as i32,
            EffectType::Shield as i32,
            EffectType::Attr as i32,
            EffectType::Attr as i32,
        ]
    );
    assert_eq!(effects[1].effect_num, Some(1_500));

    let changes = crate::engine::manager::shield::execute(&mut managers, command).unwrap();
    let effects = project_change_for_test(&BattleChange::Shield(Box::new(changes))).unwrap();
    assert_eq!(effects.len(), 1);
    assert_eq!(
        effects[0].effect_type,
        Some(EffectType::Changeshield as i32)
    );
    assert_eq!(effects[0].effect_num, Some(1_500));

    managers.hp.set_shield(10, 6_500);
    let changes = crate::engine::manager::shield::execute(&mut managers, command).unwrap();
    let effects = project_change_for_test(&BattleChange::Shield(Box::new(changes))).unwrap();
    assert!(effects.is_empty());
}

#[test]
fn team_shared_shield_projects_buff_state_then_stack_updates() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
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
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let command = ShieldCommand {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60290, "SupplyTeamShareShield"),
        },
        source_uid: 10,
        target_uid: 10,
        buff_id: 31430144,
        attribute_owner: crate::engine::manager::shield::ShieldAttributeOwner::Source,
        amount_attr: crate::engine::entity::attr::AttrId::Attack,
        amount_rate: 2_800,
        multiplier_bonus: None,
        cap: crate::engine::manager::shield::ShieldCap::Attribute {
            attr: crate::engine::entity::attr::AttrId::Attack,
            rate: 12_500,
        },
        scope: crate::engine::manager::shield::ShieldScope::TeamShared,
        carrier_uid: crate::engine::manager::shield::ShieldCarrierUid::Definition,
        carrier_duration: crate::engine::manager::shield::ShieldCarrierDuration::Refresh,
    };

    let changes = crate::engine::manager::shield::execute(&mut managers, command).unwrap();
    let effects = project_change_for_test(&BattleChange::Shield(Box::new(changes))).unwrap();
    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            EffectType::Buffactinfoupdate as i32,
            EffectType::Buffadd as i32,
            EffectType::None as i32,
            EffectType::None as i32,
        ]
    );
    assert_eq!(effects[2].effect_num, Some(2_800));
    assert_eq!(effects[3].effect_num, Some(0));

    let changes = crate::engine::manager::shield::execute(&mut managers, command).unwrap();
    let effects = project_change_for_test(&BattleChange::Shield(Box::new(changes))).unwrap();
    assert_eq!(effects.len(), 1);
    assert_eq!(
        effects[0].effect_type,
        Some(EffectType::Buffactinfoupdate as i32)
    );
    assert_eq!(
        effects[0].buff_act_info.as_ref().unwrap().param,
        vec![5_600]
    );
}

#[test]
fn depleted_team_shared_shield_projects_its_committed_removal() {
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
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(50),
                    buff_id: Some(31430144),
                    from_uid: Some(10),
                    act_info: vec![sonettobuf::BuffActInfo {
                        act_id: Some(1125),
                        param: vec![100],
                        str_param: Some(String::new()),
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1_000),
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
    let changes = managers
        .execute_hp(crate::engine::manager::hp::HpCommand::Damage(
            crate::engine::manager::hp::HpDamage {
                origin: CommandOrigin {
                    domain: RuleDomain::Skill,
                    key: DefinitionKey::new(1, "Damage"),
                },
                source_uid: -1,
                target_uid: 10,
                amount: 120,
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
                    effect_id: 0,
                    skill_id: 1,
                    damage_from: HurtDamageFromType::Skill,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: EffectType::Damage as i32,
                    display_amount: None,
                },
                leech: None,
            },
        ))
        .unwrap();

    let effects = project_change_for_test(&BattleChange::Hp(Box::new(changes))).unwrap();
    assert_eq!(
        effects.last().and_then(|effect| effect.effect_type),
        Some(EffectType::Buffdel as i32)
    );
}

#[test]
fn partial_personal_shield_projects_incoming_skill_damage_without_mutating_hp_change() {
    let base = HpChanges {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(123, "SkillDamage"),
        },
        source_uid: 1,
        target_uid: 10,
        damage_immunity: None,
        publishes_hit: true,
        damage: Some(DamageRecord {
            amount: 100,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt_merge_flag: 0,
            hurt: HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 123,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Damage as i32,
                display_amount: None,
            },
        }),
        fake_hp_consumed: None,
        team_shared_shield_present: false,
        team_shared_shield_absorbed: None,
        team_shared_shield_removed: None,
        shield_broken: None,
        post_damage_expiry: None,
        shared_hurt: None,
        shield_absorbed: Some(ShieldChange {
            target_uid: 10,
            buff_uid: 77,
            before: 30,
            absorbed: 30,
            after: 0,
        }),
        shield_granted: None,
        max_hp: None,
        hp: Some(HpChange {
            target_uid: 10,
            before: 200,
            delta: -70,
            after: 130,
            max: 200,
            config_effect: -1,
            hurt: Some(HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: -70,
                effect_id: 0,
                skill_id: 123,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Damage as i32,
                display_amount: Some(70),
            }),
            assassinate: false,
            effect_type: 0,
            display_amount: Some(70),
            hurt_merge_flag: 0,
            deadly_poison: None,
        }),
        requested_loss: None,
        toughness: None,
        kill: None,
        death: None,
        next_segment: None,
        leech: None,
    };

    let effects = project_change_for_test(&BattleChange::Hp(Box::new(base.clone()))).unwrap();
    let dmg = effects
        .iter()
        .find(|effect| effect.hurt_info.is_some())
        .unwrap();
    assert_eq!(dmg.effect_num, Some(70));
    assert_eq!(dmg.hurt_info.as_ref().unwrap().damage, Some(100));
    assert_eq!(
        crate::engine::packet::timeline::projected_hurt_display_amount(&base),
        Some(100)
    );

    for damage_from in [
        HurtDamageFromType::SkillEffect,
        HurtDamageFromType::Buff,
        HurtDamageFromType::Additional,
    ] {
        let mut from_other = base.clone();
        from_other.damage.as_mut().unwrap().hurt.damage_from = damage_from;
        from_other
            .hp
            .as_mut()
            .unwrap()
            .hurt
            .as_mut()
            .unwrap()
            .damage_from = damage_from;
        let effects =
            project_change_for_test(&BattleChange::Hp(Box::new(from_other.clone()))).unwrap();
        let dmg = effects
            .iter()
            .find(|effect| effect.hurt_info.is_some())
            .unwrap();
        assert_eq!(dmg.effect_num, Some(70));
        assert_eq!(dmg.hurt_info.as_ref().unwrap().damage, Some(100));
        assert_eq!(
            crate::engine::packet::timeline::projected_hurt_display_amount(&from_other),
            Some(100)
        );
    }

    let mut team_shield_present = base.clone();
    team_shield_present.team_shared_shield_present = true;
    assert_eq!(
        crate::engine::packet::timeline::projected_hurt_display_amount(&team_shield_present),
        Some(70)
    );

    let mut accumulated = base.clone();
    accumulated.publishes_hit = false;
    assert_eq!(
        crate::engine::packet::timeline::projected_hurt_display_amount(&accumulated),
        Some(70)
    );

    let mut authored = base.clone();
    authored.damage.as_mut().unwrap().hurt.display_amount = Some(85);
    authored
        .hp
        .as_mut()
        .unwrap()
        .hurt
        .as_mut()
        .unwrap()
        .display_amount = Some(85);
    assert_eq!(
        crate::engine::packet::timeline::projected_hurt_display_amount(&authored),
        Some(85)
    );
}
