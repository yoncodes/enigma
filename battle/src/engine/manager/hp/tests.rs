use super::*;
use crate::engine::skill::rule::{DefinitionKey, RuleDomain};

#[test]
fn action_start_snapshot_is_stable_per_skill() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 80,
            max: 100,
            base_max: 100,
        },
    );

    hp.capture_action_start(10, 1001);
    hp.lose(10, 30, 0, None).unwrap();
    hp.capture_action_start(10, 1002);

    assert_eq!(hp.action_start(10, 1001).unwrap().current, 80);
    assert_eq!(hp.action_start(10, 1002).unwrap().current, 50);
}

#[test]
fn hp_loss_against_a_defeated_target_is_a_noop() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 0,
            max: 100,
            base_max: 100,
        },
    );

    let changes = hp
        .execute_command(HpCommand::Lose(HpLoss {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(726, "Burn"),
            },
            source_uid: 1,
            target_uid: 10,
            amount: 50,
            config_effect: 0,
            hurt: None,
        }))
        .unwrap();

    assert!(changes.hp.is_none());
    assert!(changes.events().is_empty());
}

#[test]
fn damage_command_commits_shield_hp_crit_and_death_once() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 50,
            max: 100,
            base_max: 100,
        },
    );
    hp.set_shield(10, 20);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "Damage"),
    };

    let changes = hp
        .execute_command(HpCommand::Damage(HpDamage {
            origin,
            source_uid: 1,
            target_uid: 10,
            amount: 80,
            config_effect: 7,
            effect_kind: DamageEffectKind::Critical,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: true,
            hurt: HurtInfoData {
                from_uid: 0,
                is_crit: false,
                career_restraint: true,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            },
            leech: None,
        }))
        .unwrap();

    assert_eq!(changes.origin, origin);
    assert_eq!(changes.shield_absorbed.unwrap().absorbed, 20);
    assert_eq!(changes.hp.unwrap().delta, -50);
    assert_eq!(changes.hp.unwrap().hurt.unwrap().reduce_hp, -50);
    assert_eq!(changes.applied_damage(), 70);
    assert!(changes.hp.unwrap().hurt.unwrap().is_crit);
    assert_eq!(changes.death.unwrap().transition().target_uid, 10);
    assert_eq!(
        changes.events(),
        vec![
            BattleEvent::HpLost {
                origin,
                source_uid: 1,
                skill_id: 0,
                target_uid: 10,
                amount: 50,
                requested_loss: None,
                damage_from: HurtDamageFromType::Skill,
                buff_uid: None,
            },
            BattleEvent::Hit(HitEvent {
                origin,
                source_uid: 1,
                target_uid: 10,
                skill_id: 0,
                amount: 50,
                resolved_damage: 80,
                shield_absorbed: 20,
                is_crit: true,
                career_restraint: true,
                damage_from: HurtDamageFromType::Skill,
                typed_attack: None,
                share_count: 0,
                received_share_count: 0,
                action_receipts: Vec::new(),
                defeat: changes.death,
                assassinate: false,
                ignore_riposte: true,
            }),
            BattleEvent::EntityDied(EntityDiedEvent {
                source_uid: 1,
                target_uid: 10,
            }),
        ]
    );
    assert_eq!(hp.current(10), 0);
    assert_eq!(hp.total_damage_dealt(1), 80);
    assert_eq!(hp.total_damage_taken(10), 70);
}

#[test]
fn accumulated_damage_settlement_changes_hp_without_publishing_a_second_hit() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 100,
            max: 100,
            base_max: 100,
        },
    );
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(100003, "EzioBigSkillEnd"),
    };

    let changes = hp
        .execute_command(HpCommand::SettleAccumulatedDamage(HpDamage {
            origin,
            source_uid: 1,
            target_uid: 10,
            amount: 25,
            config_effect: 100003,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: true,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: true,
                reduce_hp: 0,
                effect_id: 12,
                skill_id: 12,
                damage_from: HurtDamageFromType::SkillEffect,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 2,
                display_amount: None,
            },
            leech: None,
        }))
        .unwrap();

    assert_eq!(changes.hp.unwrap().delta, -25);
    assert_eq!(hp.current(10), 75);
    assert!(
        changes
            .events()
            .iter()
            .all(|event| !matches!(event, BattleEvent::Hit(_)))
    );
}

#[test]
fn shield_only_damage_is_a_hit_but_not_hp_loss() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 50,
            max: 100,
            base_max: 100,
        },
    );
    hp.set_shield(10, 20);

    let changes = hp
        .execute_command(HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "Damage"),
            },
            source_uid: 1,
            target_uid: 10,
            amount: 10,
            config_effect: 7,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: 0,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 123,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            },
            leech: None,
        }))
        .unwrap();

    assert_eq!(
        changes.events(),
        vec![BattleEvent::Hit(HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "Damage"),
            },
            source_uid: 1,
            target_uid: 10,
            skill_id: 123,
            amount: 0,
            resolved_damage: 10,
            shield_absorbed: 10,
            is_crit: false,
            career_restraint: false,
            damage_from: HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            action_receipts: Vec::new(),
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        })]
    );
}

#[test]
fn avoided_damage_projects_zero_without_publishing_a_hit() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 50,
            max: 100,
            base_max: 100,
        },
    );
    let changes = hp
        .execute_command(
            crate::engine::damage::handler::resolve_avoided_attack_command(
                1,
                10,
                CommandOrigin {
                    domain: RuleDomain::Skill,
                    key: DefinitionKey::new(1, "SkillDamage"),
                },
            ),
        )
        .unwrap();

    assert_eq!(changes.damage.unwrap().amount, 0);
    assert_eq!(
        changes.damage.unwrap().effect_kind,
        DamageEffectKind::Avoided
    );
    assert_eq!(hp.current(10), 50);
    assert!(changes.events().is_empty());
}

#[test]
fn round_skill_damage_ledger_counts_committed_skill_damage_only() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 1_000,
            max: 1_000,
            base_max: 1_000,
        },
    );
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "Damage"),
    };
    let damage = |source_uid, amount, damage_from| {
        HpCommand::Damage(HpDamage {
            origin,
            source_uid,
            target_uid: 10,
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
                damage_from,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            },
            leech: None,
        })
    };

    hp.execute_command(damage(1, 200, HurtDamageFromType::Skill))
        .unwrap();
    hp.execute_command(damage(2, 300, HurtDamageFromType::Skill))
        .unwrap();
    hp.execute_command(damage(1, 100, HurtDamageFromType::SkillEffect))
        .unwrap();

    assert_eq!(hp.skill_damage_from_sources(10, &[1, 2]), 500);
    assert_eq!(hp.skill_damage_from_sources(10, &[1]), 200);
    hp.begin_round();
    assert_eq!(hp.skill_damage_from_sources(10, &[1, 2]), 0);
}

#[test]
fn shielded_buff_damage_does_not_publish_another_hit() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 50,
            max: 100,
            base_max: 100,
        },
    );
    hp.set_shield(10, 20);

    let changes = hp
        .execute_command(HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(721, "DotNoLimit"),
            },
            source_uid: 1,
            target_uid: 10,
            amount: 10,
            config_effect: 0,
            effect_kind: DamageEffectKind::Genesis,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: 721,
                buff_uid: 82,
                hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Origindamage as i32,
                display_amount: None,
            },
            leech: None,
        }))
        .unwrap();

    assert_eq!(changes.shield_absorbed.unwrap().absorbed, 10);
    assert!(changes.hp.is_none());
    assert!(changes.events().is_empty());
}

#[test]
fn fixed_loss_heal_and_shield_share_the_command_path() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 50,
            max: 100,
            base_max: 100,
        },
    );
    let origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(1, "HpCommand"),
    };

    hp.execute_command(HpCommand::Lose(HpLoss {
        origin,
        source_uid: 1,
        target_uid: 10,
        amount: 20,
        config_effect: 0,
        hurt: None,
    }))
    .unwrap();
    let heal = hp
        .execute_command(HpCommand::Heal(HpHeal {
            origin,
            source_uid: 1,
            target_uid: 10,
            amount: 10,
            config_effect: 0,
            kind: HpHealKind::Critical,
        }))
        .unwrap();
    let shield = hp
        .execute_command(HpCommand::GrantShield(ShieldGrant {
            origin,
            source_uid: 1,
            target_uid: 10,
            amount: 30,
            max: 50,
            new_carrier_uid: None,
        }))
        .unwrap();

    assert_eq!(hp.current(10), 40);
    assert_eq!(
        heal.hp.unwrap().effect_type,
        sonettobuf::effect_type_enum::EffectType::Healcrit as i32
    );
    assert!(matches!(
        heal.events().as_slice(),
        [BattleEvent::HpHealed {
            source_uid: 1,
            target_uid: 10,
            amount: 10,
            ..
        }]
    ));
    assert_eq!(shield.shield_granted.unwrap().after, 30);
}

#[test]
fn max_hp_adjustment_mutates_current_and_max_without_hp_loss() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 50,
            max: 100,
            base_max: 100,
        },
    );
    let changes = hp
        .execute_command(HpCommand::AdjustMax(MaxHpAdjust {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(100, "Attr"),
            },
            source_uid: 10,
            target_uid: 10,
            delta: 20,
        }))
        .unwrap();

    assert_eq!(
        changes.max_hp,
        Some(MaxHpChange {
            target_uid: 10,
            before_current: 50,
            before_max: 100,
            delta: 20,
            after_current: 70,
            after_max: 120,
            replaced_removal: false,
            source_max_hp: None,
        })
    );
    assert!(changes.events().is_empty());
}

#[test]
fn borrowed_max_hp_reports_live_source_without_mutating_it() {
    for (current, expected_observation) in [(44, Some(140)), (0, None)] {
        let mut hp = HpManager::default();
        let source = HpState {
            current,
            max: 140,
            base_max: 100,
        };
        hp.states.insert(10, source);
        hp.states.insert(
            20,
            HpState {
                current: 50,
                max: 100,
                base_max: 100,
            },
        );
        let result = hp
            .execute_command(HpCommand::GrantBorrowedMax {
                adjustment: MaxHpAdjust {
                    origin: CommandOrigin {
                        domain: RuleDomain::BuffAct,
                        key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
                    },
                    source_uid: 10,
                    target_uid: 20,
                    delta: 8,
                },
                restore_current: false,
            })
            .unwrap();
        assert_eq!(hp.get(10), source);
        let max_hp = result.max_hp.unwrap();
        assert_eq!(max_hp.source_max_hp, expected_observation);
        assert_eq!((max_hp.after_current, max_hp.after_max), (58, 108));
    }
}

#[test]
fn max_hp_reduction_only_clamps_current_above_the_new_maximum() {
    for (current, expected_current) in [(50, 50), (90, 80)] {
        let mut hp = HpManager::default();
        hp.states.insert(
            10,
            HpState {
                current,
                max: 100,
                base_max: 100,
            },
        );

        let changes = hp
            .execute_command(HpCommand::AdjustMax(MaxHpAdjust {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(100, "Attr"),
                },
                source_uid: 10,
                target_uid: 10,
                delta: -20,
            }))
            .unwrap();

        assert_eq!(changes.max_hp.unwrap().after_current, expected_current);
        assert_eq!(hp.current(10), expected_current);
        assert_eq!(hp.max(10), 80);
    }
}

#[test]
fn shield_absorbs_damage_before_hp() {
    let mut hp = HpManager::default();
    hp.set_shield(10, 100);

    assert_eq!(hp.absorb_shield(10, 60).unwrap().after, 40);
    let change = hp.absorb_shield(10, 80).unwrap();
    assert_eq!(change.absorbed, 40);
    assert_eq!(change.after, 0);
}

#[test]
fn shield_gain_reports_the_added_value_and_keeps_the_total() {
    let mut hp = HpManager::default();
    hp.set_shield(10, 100);

    let change = hp.add_shield(10, 40, 200);

    assert_eq!(change.added, 40);
    assert_eq!(change.after, 140);

    let weaker = hp.add_shield(10, 80, 80);

    assert_eq!(weaker.before, 140);
    assert_eq!(weaker.added, 0);
    assert_eq!(weaker.after, 140);
    assert_eq!(hp.shield(10), 140);
}

#[test]
fn capped_shield_grant_has_no_state_change() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 100,
            max: 100,
            base_max: 100,
        },
    );
    hp.set_shield(10, 200);
    let changes = hp
        .execute_command(HpCommand::GrantShield(ShieldGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60183, "SupplyShield2"),
            },
            source_uid: 10,
            target_uid: 10,
            amount: 40,
            max: 200,
            new_carrier_uid: None,
        }))
        .unwrap();

    assert_eq!(hp.shield(10), 200);
    assert_eq!(changes.shield_granted, None);
}

#[test]
fn overkill_keeps_the_rolled_damage_for_the_packet() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 50,
            max: 100,
            base_max: 100,
        },
    );
    let change = hp
        .lose(
            10,
            80,
            0,
            Some(HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            }),
        )
        .unwrap();

    assert_eq!(change.delta, -50);
    assert_eq!(change.hurt.unwrap().display_amount, Some(80));
}

#[test]
fn set_current_reports_the_new_absolute_hp() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 80,
            max: 100,
            base_max: 100,
        },
    );
    let changes = hp
        .execute_command(HpCommand::SetCurrent(CurrentHpSet {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(20011, "AverageLife"),
            },
            source_uid: 1,
            target_uid: 10,
            value: 50,
            config_effect: 20011,
            effect_type: sonettobuf::effect_type_enum::EffectType::Averagelife as i32,
        }))
        .unwrap();

    let change = changes.hp.unwrap();
    assert_eq!((change.before, change.delta, change.after), (80, -30, 50));
    assert_eq!(change.display_amount, Some(50));
}

#[test]
fn a_lethal_hit_consumes_one_hp_segment_until_the_last_bar() {
    let mut hp = HpManager::default();
    let attr = sonettobuf::HeroAttribute {
        hp: Some(100),
        multi_hp_idx: Some(0),
        multi_hp_num: Some(3),
        ..Default::default()
    };
    let mut entity = FightEntityInfo {
        uid: Some(10),
        current_hp: Some(30),
        attr: Some(attr),
        base_attr: Some(attr),
        ..Default::default()
    };
    hp.register(&entity);
    let hit = HpDamage {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "Damage"),
        },
        source_uid: 1,
        target_uid: 10,
        amount: 175,
        config_effect: -1,
        effect_kind: DamageEffectKind::Normal,
        typed_attack: None,
        assassinate: false,
        ignore_riposte: false,
        hurt: HurtInfoData {
            from_uid: 1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 0,
            skill_id: 0,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        },
        leech: None,
    };
    let first = hp.execute_command(HpCommand::Damage(hit)).unwrap();
    assert_eq!(first.applied_damage(), 30);
    assert!(matches!(
        first.next_segment,
        Some(HpSegmentAdvance::Settled)
    ));
    assert!(!first.caused_death());
    assert!(first.death.is_none());
    hp.sync_entity(&mut entity);
    assert_eq!(entity.current_hp, Some(100));
    assert_eq!(entity.attr.unwrap().multi_hp_idx, Some(1));
    assert_eq!(entity.base_attr.unwrap().multi_hp_idx, Some(1));

    let second = hp
        .execute_command(HpCommand::OriginDamage(HpLoss {
            origin: hit.origin,
            source_uid: hit.source_uid,
            target_uid: hit.target_uid,
            amount: hit.amount,
            config_effect: hit.config_effect,
            hurt: Some(HurtInfoData {
                damage_from: HurtDamageFromType::SkillEffect,
                ..hit.hurt
            }),
        }))
        .unwrap();
    assert_eq!(second.applied_damage(), 100);
    assert!(second.next_segment.is_some());
    assert!(!second.caused_death());
    hp.sync_entity(&mut entity);
    assert_eq!(entity.current_hp, Some(100));
    assert_eq!(entity.attr.unwrap().multi_hp_idx, Some(2));

    let last = hp.execute_command(HpCommand::Damage(hit)).unwrap();
    assert_eq!(last.applied_damage(), 100);
    assert!(last.next_segment.is_none());
    assert!(last.caused_death());
    assert_eq!(last.death.unwrap().transition().target_uid, 10);
}

#[test]
fn kill_bypasses_shield_and_publishes_only_the_death_transition() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 80,
            max: 100,
            base_max: 100,
        },
    );
    hp.set_shield(10, 50);
    let mut changes = hp
        .execute_command(HpCommand::Kill(HpKill {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60019, "KillTargets"),
            },
            source_uid: 1,
            target_uid: 10,
            config_effect: 60019,
        }))
        .unwrap();

    assert_eq!(hp.current(10), 0);
    assert_eq!(hp.shield(10), 50);
    assert_eq!(changes.kill, Some(60019));
    assert!(changes.caused_death());
    assert!(matches!(
        changes.events().as_slice(),
        [BattleEvent::EntityDied(EntityDiedEvent {
            source_uid: 1,
            target_uid: 10,
        })]
    ));
    changes.death.take();
    assert!(changes.caused_death());
}

#[test]
fn revive_and_rekill_invalidates_the_prior_death_transition() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 1,
            max: 100,
            base_max: 100,
        },
    );
    let origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(1, "TestHpTransition"),
    };
    let outer = hp
        .execute_command(HpCommand::Kill(HpKill {
            origin,
            source_uid: 1,
            target_uid: 10,
            config_effect: 1,
        }))
        .unwrap()
        .death
        .unwrap();
    hp.execute_command(HpCommand::Heal(HpHeal {
        origin,
        source_uid: 2,
        target_uid: 10,
        amount: 1,
        config_effect: 1,
        kind: HpHealKind::Revive,
    }))
    .unwrap();
    let nested = hp
        .execute_command(HpCommand::Kill(HpKill {
            origin,
            source_uid: 2,
            target_uid: 10,
            config_effect: 1,
        }))
        .unwrap()
        .death
        .unwrap();

    assert!(!hp.is_current_death(outer));
    assert!(hp.is_current_death(nested));
    assert_eq!(nested.transition().source_uid, 2);

    hp.heal(10, 1, 1).unwrap();
    assert!(!hp.is_current_death(nested));

    let before_register = hp
        .execute_command(HpCommand::Kill(HpKill {
            origin,
            source_uid: 2,
            target_uid: 10,
            config_effect: 1,
        }))
        .unwrap()
        .death
        .unwrap();
    hp.register(&FightEntityInfo {
        uid: Some(10),
        current_hp: Some(1),
        ..Default::default()
    });
    let after_register = hp
        .execute_command(HpCommand::Kill(HpKill {
            origin,
            source_uid: 3,
            target_uid: 10,
            config_effect: 1,
        }))
        .unwrap()
        .death
        .unwrap();
    assert!(!hp.is_current_death(before_register));
    assert!(hp.is_current_death(after_register));
}

#[test]
fn merged_dot_lethal_terminates_current_merge_group_even_after_heal() {
    let mut hp = HpManager::default();
    hp.states.insert(
        10,
        HpState {
            current: 50,
            max: 100,
            base_max: 100,
        },
    );
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60083, "SettleDotAndCostDotDuration"),
    };
    let make_tick = |amount: i32, merge_group: u64| HpCommand::MergedDotDamage {
        damage: HpDamage {
            origin,
            source_uid: 1,
            target_uid: 10,
            amount,
            config_effect: 60083,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 60083,
                skill_id: 31424123,
                damage_from: HurtDamageFromType::SkillEffect,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 130,
                display_amount: None,
            },
            leech: None,
        },
        merge_group,
    };

    let group_1 = next_dot_merge_group();
    let lethal = hp.execute_command(make_tick(60, group_1)).unwrap();
    assert!(lethal.death.is_some());
    assert!(hp.is_merged_dot_group_terminated(group_1, 10));
    assert_eq!(hp.current(10), 0);

    // Simulate lethal survival heal (e.g., 512:Cure Moribund) restoring HP above 0.
    hp.execute_command(HpCommand::Heal(HpHeal {
        origin,
        source_uid: 10,
        target_uid: 10,
        amount: 40,
        config_effect: 0,
        kind: HpHealKind::Normal,
    }))
    .unwrap();
    assert_eq!(hp.current(10), 40);

    // Remaining ticks in the terminated merge_group are skipped.
    let skipped = hp.execute_command(make_tick(25, group_1)).unwrap();
    assert!(skipped.damage.is_none());
    assert!(skipped.hp.is_none());
    assert_eq!(hp.current(10), 40);

    // A fresh merge_group still applies normally.
    let group_2 = next_dot_merge_group();
    let fresh = hp.execute_command(make_tick(15, group_2)).unwrap();
    assert!(fresh.damage.is_some());
    assert_eq!(fresh.hp.unwrap().delta, -15);
    assert_eq!(hp.current(10), 25);
}

#[test]
fn execute_rule_hp_batch_skips_share_hurt_on_terminated_merged_dot_after_heal() {
    use crate::engine::manager::BattleManagers;
    use sonettobuf::{BuffInfo, Fight, FightTeam, HeroAttribute};

    crate::test_support::init_config();
    let mut managers = BattleManagers::seeded(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    position: Some(1),
                    team_type: Some(1),
                    current_hp: Some(50),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(50),
                        buff_id: Some(31090121),
                        from_uid: Some(11),
                        layer: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    position: Some(2),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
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
    });
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60083, "SettleDotAndCostDotDuration"),
    };
    let make_tick = |amount: i32, merge_group: u64| HpCommand::MergedDotDamage {
        damage: HpDamage {
            origin,
            source_uid: -1,
            target_uid: 10,
            amount,
            config_effect: 60083,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: -1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 60083,
                skill_id: 31424123,
                damage_from: HurtDamageFromType::SkillEffect,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 130,
                display_amount: None,
            },
            leech: None,
        },
        merge_group,
    };

    let group_1 = next_dot_merge_group();
    let lethal = managers
        .execute_rule_hp_batch(vec![make_tick(500, group_1)])
        .unwrap();
    assert_eq!(lethal.len(), 1);
    assert!(lethal[0].changes.death.is_some());
    assert!(managers.hp.is_merged_dot_group_terminated(group_1, 10));
    let ally_hp_after_lethal = managers.hp.current(11);
    let share_layers_after_lethal = managers.buff.buff_id_amount(10, 31090121);

    // Simulate lethal survival heal restoring target HP above 0.
    managers
        .execute_hp(HpCommand::Heal(HpHeal {
            origin,
            source_uid: 10,
            target_uid: 10,
            amount: 500,
            config_effect: 0,
            kind: HpHealKind::Normal,
        }))
        .unwrap();

    // Subsequent tick in the terminated merge_group must be a complete no-op:
    // no damage, no ShareHurt stack consumption, no ally HP loss.
    let skipped = managers
        .execute_rule_hp_batch(vec![make_tick(500, group_1)])
        .unwrap();
    assert_eq!(skipped.len(), 1);
    assert!(skipped[0].changes.damage.is_none());
    assert!(skipped[0].changes.hp.is_none());
    assert!(skipped[0].changes.shared_hurt.is_none());
    assert_eq!(managers.hp.current(10), 500);
    assert_eq!(managers.hp.current(11), ally_hp_after_lethal);
    assert_eq!(
        managers.buff.buff_id_amount(10, 31090121),
        share_layers_after_lethal
    );
}
